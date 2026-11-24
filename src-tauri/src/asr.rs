use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};

use crate::engine::EngineMsg;
use crate::models::ModelFiles;

/// Up to ~3 seconds of 100 ms chunks may wait for the recognizer. Anything
/// beyond that is dropped by the capture thread so memory stays bounded.
const QUEUE_CHUNKS: usize = 32;

/// When the source goes quiet (paused video, no packets at all), the pending
/// sentence is finalized after this delay so it gets a proper translation.
const SILENCE_FINALIZE: Duration = Duration::from_millis(900);

pub enum AsrInput {
    Audio { sample_rate: i32, samples: Vec<f32> },
    /// Finishes the current sentence and starts a clean one, used when the
    /// captured application changes.
    Reset,
}

/// Owns the speech recognizer thread.
///
/// The model is loaded when the handle is created and released when it is
/// dropped, so the ~100 MB the model needs is only held while the app is
/// actually listening.
pub struct Asr {
    tx: Option<SyncSender<AsrInput>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Asr {
    pub fn start(files: ModelFiles, events: Sender<EngineMsg>) -> Self {
        let (tx, rx) = mpsc::sync_channel(QUEUE_CHUNKS);
        let stop = Arc::new(AtomicBool::new(false));
        let stop_flag = Arc::clone(&stop);
        let thread = thread::Builder::new()
            .name("speech-recognizer".into())
            .spawn(move || run(files, rx, &stop_flag, events))
            .ok();
        Self {
            tx: Some(tx),
            stop,
            thread,
        }
    }

    pub fn sender(&self) -> Option<SyncSender<AsrInput>> {
        self.tx.clone()
    }

    pub fn reset(&self) {
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(AsrInput::Reset);
        }
    }
}

impl Drop for Asr {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.tx = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn build_config(files: &ModelFiles) -> OnlineRecognizerConfig {
    let path = |p: &std::path::Path| Some(p.to_string_lossy().into_owned());
    let mut config = OnlineRecognizerConfig::default();
    config.model_config.transducer.encoder = path(&files.encoder);
    config.model_config.transducer.decoder = path(&files.decoder);
    config.model_config.transducer.joiner = path(&files.joiner);
    config.model_config.tokens = path(&files.tokens);
    // A single thread is enough for real time streaming on any modern CPU and
    // keeps the app from competing with the video player for cores.
    config.model_config.num_threads = 1;
    config.decoding_method = Some("greedy_search".into());

    // Endpoint rules decide when a sentence is complete:
    // rule 1: nothing recognized and 2.4 s of silence,
    // rule 2: something recognized followed by 0.8 s of silence,
    // rule 3: an utterance longer than 15 s is cut so subtitles never lag far behind.
    config.enable_endpoint = true;
    config.rule1_min_trailing_silence = 2.4;
    config.rule2_min_trailing_silence = 0.8;
    config.rule3_min_utterance_length = 15.0;
    config
}

struct Session<'a> {
    recognizer: &'a OnlineRecognizer,
    stream: OnlineStream,
    events: Sender<EngineMsg>,
    segment: u64,
    text: String,
}

impl Session<'_> {
    fn emit(&self, text: String, is_final: bool) {
        let _ = self.events.send(EngineMsg::Speech {
            segment: self.segment,
            text,
            is_final,
        });
    }

    fn finish_sentence(&mut self) {
        if !self.text.is_empty() {
            let text = std::mem::take(&mut self.text);
            self.emit(text, true);
            self.segment += 1;
        }
        self.recognizer.reset(&self.stream);
    }

    fn feed(&mut self, sample_rate: i32, samples: &[f32]) {
        self.stream.accept_waveform(sample_rate, samples);
        while self.recognizer.is_ready(&self.stream) {
            self.recognizer.decode(&self.stream);
        }
        let text = self
            .recognizer
            .get_result(&self.stream)
            .map(|r| r.text.trim().to_owned())
            .unwrap_or_default();

        if self.recognizer.is_endpoint(&self.stream) {
            self.text = text;
            self.finish_sentence();
        } else if !text.is_empty() && text != self.text {
            self.text = text;
            self.emit(self.text.clone(), false);
        }
    }
}

fn run(files: ModelFiles, rx: Receiver<AsrInput>, stop: &AtomicBool, events: Sender<EngineMsg>) {
    let Some(recognizer) = OnlineRecognizer::create(&build_config(&files)) else {
        let _ = events.send(EngineMsg::AsrFailed);
        return;
    };
    let mut session = Session {
        stream: recognizer.create_stream(),
        recognizer: &recognizer,
        events,
        segment: 0,
        text: String::new(),
    };
    let mut last_audio = Instant::now();

    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(AsrInput::Audio {
                sample_rate,
                samples,
            }) => {
                session.feed(sample_rate, &samples);
                last_audio = Instant::now();
            }
            Ok(AsrInput::Reset) => session.finish_sentence(),
            Err(RecvTimeoutError::Timeout) => {
                if !session.text.is_empty() && last_audio.elapsed() >= SILENCE_FINALIZE {
                    session.finish_sentence();
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a downloaded model. Run with:
    /// `$env:LST_MODEL_DIR="<model folder>"; cargo test -- --ignored`
    /// The folder must contain a `test_wavs` folder with a .wav file, as
    /// shipped in the model archives.
    #[test]
    #[ignore]
    fn recognizes_sample_wav() {
        let dir = std::path::PathBuf::from(std::env::var("LST_MODEL_DIR").unwrap());
        let root = dir.parent().unwrap();
        let id = dir.file_name().unwrap().to_str().unwrap();
        let files = crate::models::locate(root, id).expect("model files");
        let sample = std::fs::read_dir(dir.join("test_wavs"))
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "wav"))
            .min()
            .expect("a wav file in test_wavs");
        let wave = sherpa_onnx::Wave::read(sample.to_str().unwrap()).unwrap();

        let (events_tx, events_rx) = mpsc::channel();
        let asr = Asr::start(files, events_tx);
        let audio = asr.sender().unwrap();
        for chunk in wave.samples().chunks(1600) {
            audio
                .send(AsrInput::Audio {
                    sample_rate: wave.sample_rate(),
                    samples: chunk.to_vec(),
                })
                .unwrap();
        }
        let mut finals = String::new();
        while let Ok(msg) = events_rx.recv_timeout(Duration::from_secs(3)) {
            if let EngineMsg::Speech { text, is_final: true, .. } = msg {
                finals.push_str(&text);
                finals.push(' ');
            }
        }
        println!("recognized: {finals}");
        assert!(!finals.trim().is_empty());
    }
}
