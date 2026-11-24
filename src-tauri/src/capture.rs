use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};

use wasapi::{AudioClient, Direction, SampleType, StreamMode, WaveFormat};

use crate::asr::AsrInput;
use crate::engine::EngineMsg;

/// Formats tried in order. 16 kHz mono is what the speech model consumes, so
/// letting Windows convert to it avoids resampling and downmixing in our code.
/// The 48 kHz stereo fallback is what nearly every audio engine supports.
const FORMATS: [(usize, usize); 2] = [(16_000, 1), (48_000, 2)];

/// Audio is forwarded to the recognizer in ~100 ms chunks: small enough for
/// low latency, large enough to keep per-chunk overhead negligible.
const CHUNK_MS: usize = 100;

/// Captures the audio that a single process (and its child processes) plays.
///
/// Uses the WASAPI process loopback API (Windows 10 2004 / build 19041 and
/// newer). Audio of every other application is never touched. Dropping the
/// handle stops the stream and waits for the capture thread to exit, which
/// guarantees that all OS resources are released.
pub struct Capture {
    pub pid: u32,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Capture {
    pub fn start(pid: u32, audio_out: SyncSender<AsrInput>, events: Sender<EngineMsg>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name(format!("capture-{pid}"))
            .spawn(move || {
                if let Err(err) = run(pid, &stop_flag, &audio_out) {
                    let _ = events.send(EngineMsg::CaptureFailed {
                        pid,
                        error: err.to_string(),
                    });
                }
            })
            .ok();
        Self { pid, stop, thread }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(
    pid: u32,
    stop: &AtomicBool,
    audio_out: &SyncSender<AsrInput>,
) -> Result<(), Box<dyn std::error::Error>> {
    // COM must be initialized on every thread that talks to WASAPI. The guard
    // is declared first so it is dropped last, after every COM object.
    let _com = wasapi::initialize_mta().is_ok().then_some(ComGuard);

    let (client, rate, channels) = open_client(pid)?;
    let event = client.set_get_eventhandle()?;
    let capture = client.get_audiocaptureclient()?;
    let frame_bytes = channels * 4;
    let chunk_frames = rate * CHUNK_MS / 1000;

    // Both buffers are reused for the whole session, so steady state capture
    // does not allocate except for the chunk that is handed to the recognizer.
    let mut raw: Vec<u8> = Vec::new();
    let mut pending: Vec<f32> = Vec::with_capacity(chunk_frames * 2);

    client.start_stream()?;
    while !stop.load(Ordering::Relaxed) {
        // The event fires when a packet is ready. The timeout only exists so
        // the stop flag is noticed while the target application is silent.
        if event.wait_for_event(200).is_err() {
            continue;
        }
        while let Some(frames) = capture.get_next_packet_size()?.filter(|&f| f > 0) {
            let needed = frames as usize * frame_bytes;
            if raw.len() < needed {
                raw.resize(needed, 0);
            }
            let (read, _) = capture.read_from_device(&mut raw)?;
            let bytes = &raw[..read as usize * frame_bytes];
            append_mono(bytes, channels, &mut pending);

            if pending.len() >= chunk_frames {
                let chunk = std::mem::replace(&mut pending, Vec::with_capacity(chunk_frames * 2));
                match audio_out.try_send(AsrInput::Audio {
                    sample_rate: rate as i32,
                    samples: chunk,
                }) {
                    // When the recognizer falls behind, audio is dropped
                    // instead of queued. This keeps memory bounded and the
                    // subtitles in sync with what is heard right now.
                    Ok(()) | Err(TrySendError::Full(_)) => {}
                    Err(TrySendError::Disconnected(_)) => return Ok(()),
                }
            }
        }
    }
    let _ = client.stop_stream();
    Ok(())
}

fn open_client(pid: u32) -> Result<(AudioClient, usize, usize), Box<dyn std::error::Error>> {
    let mut last_error: Option<Box<dyn std::error::Error>> = None;
    for (rate, channels) in FORMATS {
        // `include_tree = true` also captures child processes. Browsers play
        // audio from a separate utility process, so this is required for them.
        let mut client = AudioClient::new_application_loopback_client(pid, true)?;
        let format = WaveFormat::new(32, 32, SampleType::Float, rate, channels, None);
        let mode = StreamMode::EventsShared {
            autoconvert: true,
            buffer_duration_hns: 0,
        };
        match client.initialize_client(&format, Direction::Capture, mode, None) {
            Ok(()) => return Ok((client, rate, channels)),
            Err(err) => last_error = Some(err.into()),
        }
    }
    Err(last_error.unwrap_or_else(|| "no supported capture format".into()))
}

/// Converts interleaved little-endian f32 frames to mono by averaging channels.
fn append_mono(bytes: &[u8], channels: usize, out: &mut Vec<f32>) {
    let frame_bytes = channels * 4;
    out.reserve(bytes.len() / frame_bytes);
    for frame in bytes.chunks_exact(frame_bytes) {
        let sum: f32 = frame
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .sum();
        out.push(sum / channels as f32);
    }
}

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        wasapi::deinitialize();
    }
}
