use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;

use crate::engine::EngineMsg;
use crate::settings::ProviderKind;

/// A text translation backend.
///
/// To add a new service, implement this trait, add a variant to
/// [`ProviderKind`] and map it in [`provider_for`]. Implementations run on the
/// translator worker thread, so blocking network calls are fine.
pub trait TranslationProvider: Sync {
    fn translate(&self, agent: &Agent, text: &str, source: &str, target: &str)
    -> Result<String, String>;
}

pub fn provider_for(kind: ProviderKind) -> &'static dyn TranslationProvider {
    match kind {
        ProviderKind::Google => &GoogleFree,
        ProviderKind::MyMemory => &MyMemory,
    }
}

/// The public endpoint used by Google's own browser widgets. Free and fast,
/// but unofficial: if it ever stops working, switch to another provider.
struct GoogleFree;

impl TranslationProvider for GoogleFree {
    fn translate(&self, agent: &Agent, text: &str, source: &str, target: &str) -> Result<String, String> {
        let body: Value = agent
            .get("https://translate.googleapis.com/translate_a/single")
            .query("client", "gtx")
            .query("sl", source)
            .query("tl", target)
            .query("dt", "t")
            .query("q", text)
            .call()
            .map_err(|e| e.to_string())?
            .body_mut()
            .read_json()
            .map_err(|e| e.to_string())?;

        // Response shape: [[["translated part", "original part", ...], ...], ...]
        let parts = body.get(0).and_then(Value::as_array).ok_or("unexpected response")?;
        let translated: String = parts
            .iter()
            .filter_map(|part| part.get(0)?.as_str())
            .collect();
        Ok(translated)
    }
}

/// MyMemory: free without an API key, limited to a few thousand words per day.
struct MyMemory;

impl TranslationProvider for MyMemory {
    fn translate(&self, agent: &Agent, text: &str, source: &str, target: &str) -> Result<String, String> {
        let body: Value = agent
            .get("https://api.mymemory.translated.net/get")
            .query("q", text)
            .query("langpair", format!("{source}|{target}"))
            .call()
            .map_err(|e| e.to_string())?
            .body_mut()
            .read_json()
            .map_err(|e| e.to_string())?;

        if body["responseStatus"].as_i64().unwrap_or(200) != 200 {
            return Err(body["responseDetails"].as_str().unwrap_or("request failed").to_owned());
        }
        body["responseData"]["translatedText"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "unexpected response".into())
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub segment: u64,
    pub text: String,
    pub is_final: bool,
    pub source: String,
    pub target: String,
    pub provider: ProviderKind,
}

#[derive(Default)]
struct Queue {
    jobs: VecDeque<Job>,
    stop: bool,
}

struct Shared {
    queue: Mutex<Queue>,
    wake: Condvar,
}

/// Background worker that sends text to the translation provider.
///
/// Requests for unfinished sentences are "latest wins": while one request is
/// in flight, newer partial text replaces older pending partial text instead of
/// queueing up. This keeps the subtitles current on slow connections and keeps
/// the queue tiny. Finished sentences are never dropped.
pub struct Translator {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

const MAX_QUEUE: usize = 8;
const CACHE_LIMIT: usize = 256;

impl Translator {
    pub fn start(events: Sender<EngineMsg>) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            wake: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("translator".into())
            .spawn(move || run(&worker_shared, events))
            .ok();
        Self { shared, thread }
    }

    pub fn submit(&self, job: Job) {
        let Ok(mut queue) = self.shared.queue.lock() else {
            return;
        };
        if job.is_final {
            queue.jobs.retain(|j| j.is_final || j.segment != job.segment);
        } else {
            queue.jobs.retain(|j| j.is_final);
        }
        queue.jobs.push_back(job);
        while queue.jobs.len() > MAX_QUEUE {
            queue.jobs.pop_front();
        }
        drop(queue);
        self.shared.wake.notify_one();
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        if let Ok(mut queue) = self.shared.queue.lock() {
            queue.stop = true;
            queue.jobs.clear();
        }
        self.shared.wake.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(shared: &Shared, events: Sender<EngineMsg>) {
    // One agent for the whole session keeps the HTTPS connection alive, which
    // saves a TLS handshake (often 100+ ms) on every subtitle line.
    let agent: Agent = Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .into();
    // Keyed by everything that changes the result, so switching the service
    // or the spoken language never shows a translation made for the old one.
    let mut cache: HashMap<(ProviderKind, String, String, String), String> = HashMap::new();

    loop {
        let job = {
            let Ok(mut queue) = shared.queue.lock() else {
                return;
            };
            loop {
                if queue.stop {
                    return;
                }
                if let Some(job) = queue.jobs.pop_front() {
                    break job;
                }
                queue = match shared.wake.wait(queue) {
                    Ok(guard) => guard,
                    Err(_) => return,
                };
            }
        };

        let key = (job.provider, job.source.clone(), job.target.clone(), job.text.clone());
        let result = match cache.get(&key) {
            Some(hit) => Ok(hit.clone()),
            None => provider_for(job.provider).translate(&agent, &job.text, &job.source, &job.target),
        };

        match result {
            Ok(text) => {
                if job.is_final {
                    if cache.len() >= CACHE_LIMIT {
                        cache.clear();
                    }
                    cache.insert(key, text.clone());
                }
                let _ = events.send(EngineMsg::Translated {
                    segment: job.segment,
                    text,
                    is_final: job.is_final,
                });
            }
            Err(error) => {
                let _ = events.send(EngineMsg::TranslateFailed(error));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Talks to the real services, so it is opt-in: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn providers_translate_english_to_turkish() {
        let agent: Agent = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .build()
            .into();
        for kind in [ProviderKind::Google, ProviderKind::MyMemory] {
            let text = provider_for(kind)
                .translate(&agent, "Good morning, today we will learn about variables.", "en", "tr")
                .unwrap();
            println!("{kind:?}: {text}");
            assert!(!text.is_empty());
        }
        // Speech models report Chinese as "zh-CN", the code both services use.
        let text = provider_for(ProviderKind::Google)
            .translate(&agent, "大家如果对我的研究感兴趣", "zh-CN", "tr")
            .unwrap();
        println!("Google zh-CN: {text}");
        assert!(!text.is_empty());
    }
}
