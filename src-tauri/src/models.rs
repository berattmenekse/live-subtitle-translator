use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

/// A downloadable streaming speech recognition model.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub name: &'static str,
    /// Code of the spoken language the model understands, in the form the
    /// translation services expect it ("en", "zh-CN", ...).
    pub language: &'static str,
    pub download_mb: u32,
    #[serde(skip)]
    pub archive: &'static str,
}

const RELEASE_URL: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models";

pub const DEFAULT_MODEL_ID: &str = "en-kroko";

pub const CATALOG: &[ModelInfo] = &[
    ModelInfo {
        id: "en-kroko",
        name: "English - Kroko (recommended)",
        language: "en",
        download_mb: 55,
        archive: "sherpa-onnx-streaming-zipformer-en-kroko-2025-08-06",
    },
    ModelInfo {
        id: "en-small",
        name: "English - Zipformer 20M (lowest CPU)",
        language: "en",
        download_mb: 122,
        archive: "sherpa-onnx-streaming-zipformer-en-20M-2023-02-17",
    },
    ModelInfo {
        id: "en-large",
        name: "English - Zipformer (most accurate)",
        language: "en",
        download_mb: 296,
        archive: "sherpa-onnx-streaming-zipformer-en-2023-06-26",
    },
    // Other spoken languages. Only streaming models are listed, so every
    // language gets the same live, word by word recognition as English.
    ModelInfo {
        id: "zh",
        name: "Chinese",
        language: "zh-CN",
        download_mb: 126,
        archive: "sherpa-onnx-streaming-zipformer-zh-int8-2025-06-30",
    },
    ModelInfo {
        id: "es-kroko",
        name: "Spanish - Kroko",
        language: "es",
        download_mb: 118,
        archive: "sherpa-onnx-streaming-zipformer-es-kroko-2025-08-06",
    },
    ModelInfo {
        id: "fr-kroko",
        name: "French - Kroko",
        language: "fr",
        download_mb: 54,
        archive: "sherpa-onnx-streaming-zipformer-fr-kroko-2025-08-06",
    },
    ModelInfo {
        id: "ru-vosk",
        name: "Russian - Vosk",
        language: "ru",
        download_mb: 22,
        archive: "sherpa-onnx-streaming-zipformer-small-ru-vosk-int8-2025-08-16",
    },
    ModelInfo {
        id: "bn-vosk",
        name: "Bengali - Vosk",
        language: "bn",
        download_mb: 83,
        archive: "sherpa-onnx-streaming-zipformer-bn-vosk-2026-02-09",
    },
];

pub fn find(id: &str) -> Option<&'static ModelInfo> {
    CATALOG.iter().find(|m| m.id == id)
}

/// Resolved paths of the files a streaming transducer model consists of.
#[derive(Clone, Debug)]
pub struct ModelFiles {
    pub encoder: PathBuf,
    pub decoder: PathBuf,
    pub joiner: PathBuf,
    pub tokens: PathBuf,
}

pub fn model_dir(models_root: &Path, id: &str) -> PathBuf {
    models_root.join(id)
}

/// Looks up the model files inside an installed model folder.
///
/// File names differ between releases (`encoder.onnx`,
/// `encoder-epoch-99-avg-1-chunk-16-left-128.int8.onnx`, ...), so files are
/// matched by prefix. Quantized `int8` variants are preferred because they need
/// roughly a quarter of the memory with almost no accuracy loss.
pub fn locate(models_root: &Path, id: &str) -> Option<ModelFiles> {
    let dir = model_dir(models_root, id);
    let names: Vec<String> = fs::read_dir(&dir)
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();

    let pick = |role: &str| -> Option<PathBuf> {
        let mut candidates: Vec<&String> = names
            .iter()
            .filter(|n| n.starts_with(role) && n.ends_with(".onnx"))
            .collect();
        candidates.sort_by_key(|n| !n.contains("int8"));
        candidates.first().map(|n| dir.join(n))
    };

    let tokens = dir.join("tokens.txt");
    Some(ModelFiles {
        encoder: pick("encoder")?,
        decoder: pick("decoder")?,
        joiner: pick("joiner")?,
        tokens: tokens.is_file().then_some(tokens)?,
    })
}

pub fn is_installed(models_root: &Path, id: &str) -> bool {
    locate(models_root, id).is_some()
}

/// Download progress reported to the UI.
#[derive(Clone, Debug, Serialize)]
pub struct DownloadProgress {
    pub id: String,
    pub received_mb: f32,
    pub total_mb: f32,
    pub done: bool,
    pub error: Option<String>,
}

/// Downloads and extracts a model while streaming: the archive is never fully
/// held in memory or written to disk, only the needed files are extracted.
///
/// Extraction goes into a temporary folder that is renamed at the end, so a
/// cancelled or failed download never leaves a broken model behind.
pub fn download(
    models_root: &Path,
    model: &ModelInfo,
    cancel: Arc<AtomicBool>,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    let url = format!("{RELEASE_URL}/{}.tar.bz2", model.archive);
    let final_dir = model_dir(models_root, model.id);
    let temp_dir = models_root.join(format!("{}.partial", model.id));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;

    let result = (|| -> Result<(), String> {
        let response = ureq::get(&url).call().map_err(|e| e.to_string())?;
        let total = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
            .unwrap_or(0);
        let body = response.into_body().into_with_config().reader();
        let counting = ProgressReader {
            inner: body,
            read: 0,
            last_reported: 0,
            total,
            cancel: &cancel,
            on_progress: &mut on_progress,
        };
        let mut archive = tar::Archive::new(bzip2::read::BzDecoder::new(counting));

        for entry in archive.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path().map_err(|e| e.to_string())?.into_owned();
            let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let wanted = file_name == "tokens.txt"
                || (file_name.ends_with(".onnx") && !path.to_string_lossy().contains("test"));
            if wanted {
                // Only the bare file name is used, which also protects against
                // archive entries that try to escape the target folder.
                entry
                    .unpack(temp_dir.join(file_name))
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })();

    if let Err(err) = result {
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(if cancel.load(Ordering::Relaxed) {
            "cancelled".into()
        } else {
            err
        });
    }

    remove_unquantized_duplicates(&temp_dir);
    let _ = fs::remove_dir_all(&final_dir);
    if let Err(error) = fs::rename(&temp_dir, &final_dir) {
        // Do not leave the extracted files behind when they cannot be moved
        // into place (for example while another program holds the folder).
        let _ = fs::remove_dir_all(&temp_dir);
        return Err(error.to_string());
    }
    Ok(())
}

/// Some archives ship both `x.onnx` and `x.int8.onnx`. Only the int8 file is
/// loaded, so the larger float file is deleted to save disk space.
fn remove_unquantized_duplicates(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    for role in ["encoder", "decoder", "joiner"] {
        let has_int8 = names
            .iter()
            .any(|n| n.starts_with(role) && n.ends_with(".int8.onnx"));
        if has_int8 {
            for name in names
                .iter()
                .filter(|n| n.starts_with(role) && n.ends_with(".onnx") && !n.contains("int8"))
            {
                let _ = fs::remove_file(dir.join(name));
            }
        }
    }
}

pub fn delete(models_root: &Path, id: &str) -> io::Result<()> {
    fs::remove_dir_all(model_dir(models_root, id))
}

struct ProgressReader<'a, R, F: FnMut(u64, u64)> {
    inner: R,
    read: u64,
    last_reported: u64,
    total: u64,
    cancel: &'a AtomicBool,
    on_progress: &'a mut F,
}

impl<R: Read, F: FnMut(u64, u64)> Read for ProgressReader<'_, R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            // `Interrupted` would be retried by std readers, so use `Other`.
            return Err(io::Error::other("cancelled"));
        }
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        // Report roughly every 512 KB to avoid flooding the UI with events.
        if self.read - self.last_reported >= 512 * 1024 || n == 0 {
            self.last_reported = self.read;
            (self.on_progress)(self.read, self.total);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Downloads the default model (~55 MB): `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn downloads_and_extracts_default_model() {
        let root = std::env::temp_dir().join("lst-model-download-test");
        let _ = fs::remove_dir_all(&root);
        let model = find(DEFAULT_MODEL_ID).unwrap();
        let mut reports = 0;
        download(&root, model, Arc::new(AtomicBool::new(false)), |_, _| reports += 1).unwrap();
        let files = locate(&root, model.id).expect("model files present");
        println!("{files:?}, {reports} progress reports");
        assert!(reports > 10);
        assert!(!root.join(format!("{}.partial", model.id)).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
