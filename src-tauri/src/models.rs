use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use sha2::{Digest, Sha256};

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
    /// SHA-256 of the archive as published in the sherpa-onnx release. A
    /// download that does not match is discarded, so a corrupted or altered
    /// file is never installed.
    #[serde(skip)]
    pub sha256: &'static str,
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
        sha256: "c8676e5ff9ac2a85296e53ee0fd4d5fb1db6770e7a7647166eeafe349ade6834",
    },
    ModelInfo {
        id: "en-small",
        name: "English - Zipformer 20M (lowest CPU)",
        language: "en",
        download_mb: 122,
        archive: "sherpa-onnx-streaming-zipformer-en-20M-2023-02-17",
        sha256: "9c559283e8498d3fe95913c79ca1cb454bb26281ac2b102b41306c7d752765d9",
    },
    ModelInfo {
        id: "en-large",
        name: "English - Zipformer (most accurate)",
        language: "en",
        download_mb: 296,
        archive: "sherpa-onnx-streaming-zipformer-en-2023-06-26",
        sha256: "639e25b578e9e997131402199419c13a941f8e4e198e2da1ce57dbf5cf401282",
    },
    // Other spoken languages. Only streaming models are listed, so every
    // language gets the same live, word by word recognition as English.
    ModelInfo {
        id: "zh",
        name: "Chinese",
        language: "zh-CN",
        download_mb: 126,
        archive: "sherpa-onnx-streaming-zipformer-zh-int8-2025-06-30",
        sha256: "5a2832047ea1f97dd0dc595b816c230c4bafad65cfc0341fa57517cadc50afd0",
    },
    ModelInfo {
        id: "es-kroko",
        name: "Spanish - Kroko",
        language: "es",
        download_mb: 118,
        archive: "sherpa-onnx-streaming-zipformer-es-kroko-2025-08-06",
        sha256: "31b2230a95d23290b308b393da930015a4b2105cb3abb9367aed35f7fcf29cf1",
    },
    ModelInfo {
        id: "fr-kroko",
        name: "French - Kroko",
        language: "fr",
        download_mb: 54,
        archive: "sherpa-onnx-streaming-zipformer-fr-kroko-2025-08-06",
        sha256: "e6ffd3dc43725cd6c8137b05c739f15607d0df946b9b90eb141e10059efca024",
    },
    ModelInfo {
        id: "ru-vosk",
        name: "Russian - Vosk",
        language: "ru",
        download_mb: 22,
        archive: "sherpa-onnx-streaming-zipformer-small-ru-vosk-int8-2025-08-16",
        sha256: "6ba68a01ff3c5445aaf2d61e9b97b026f1149dcc9049d11af3f44f55176341d8",
    },
    ModelInfo {
        id: "bn-vosk",
        name: "Bengali - Vosk",
        language: "bn",
        download_mb: 83,
        archive: "sherpa-onnx-streaming-zipformer-bn-vosk-2026-02-09",
        sha256: "1bc89d81ee33ba7ddef8454736aeeb55e3cc1593274272485c6da342202b4b18",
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
            hasher: Sha256::new(),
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

        // The tar reader may stop before the end of the compressed stream;
        // read the rest so the checksum covers the whole archive.
        let mut raw = archive.into_inner().into_inner();
        io::copy(&mut raw, &mut io::sink()).map_err(|e| e.to_string())?;
        if hex(&raw.hasher.finalize()) != model.sha256 {
            return Err("error:model_checksum".into());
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
    /// Hashes the compressed bytes as they arrive, so verifying the download
    /// costs no extra pass over the data.
    hasher: Sha256,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl<R: Read, F: FnMut(u64, u64)> Read for ProgressReader<'_, R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            // `Interrupted` would be retried by std readers, so use `Other`.
            return Err(io::Error::other("cancelled"));
        }
        let n = self.inner.read(buf)?;
        self.hasher.update(&buf[..n]);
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

    #[test]
    fn every_model_has_a_checksum() {
        for model in CATALOG {
            assert_eq!(model.sha256.len(), 64, "{}", model.id);
            assert!(model.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        }
    }

    #[test]
    fn hex_matches_a_known_sha256() {
        let digest = Sha256::digest(b"abc");
        assert_eq!(hex(&digest), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// Downloads the default model (~55 MB): `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn downloads_and_extracts_default_model() {
        let root = std::env::temp_dir().join("lst-model-download-test");
        let _ = fs::remove_dir_all(&root);
        let model = find(DEFAULT_MODEL_ID).unwrap();
        let mut reports = 0;
        download(&root, model, Arc::new(AtomicBool::new(false)), |_, _| reports += 1).unwrap();
        let files = locate(&root, model.id).expect("model files present, checksum matched");
        println!("{files:?}, {reports} progress reports");
        assert!(reports > 10);
        assert!(!root.join(format!("{}.partial", model.id)).exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// Same download with a wrong checksum: nothing may be installed.
    #[test]
    #[ignore]
    fn rejects_a_download_with_the_wrong_checksum() {
        let root = std::env::temp_dir().join("lst-model-checksum-test");
        let _ = fs::remove_dir_all(&root);
        let mut model = *find(DEFAULT_MODEL_ID).unwrap();
        model.sha256 = "0000000000000000000000000000000000000000000000000000000000000000";
        let result = download(&root, &model, Arc::new(AtomicBool::new(false)), |_, _| {});
        assert_eq!(result, Err("error:model_checksum".into()));
        assert!(!is_installed(&root, model.id));
        assert!(!root.join(format!("{}.partial", model.id)).exists());
        let _ = fs::remove_dir_all(&root);
    }
}
