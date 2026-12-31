use std::sync::{Arc, RwLock};

use ahash::{AHashMap, AHashSet};
use bytes::Bytes;
use crossbeam_channel::{Receiver, unbounded};
use platform::clock::{Duration, Instant};
use platform::http::Client;
pub use platform::http::RequestError;
use platform::task::{self, Portable};

use crate::cache::{ResponseCache, keep_for};
use crate::hab::HabArchive;

const RETRIES: u32 = 5;
const FIRST_PAUSE: Duration = Duration::from_millis(100);
const MOST_DOUBLED: u32 = 4;

fn pause(tries: u32) -> Duration {
    FIRST_PAUSE * (1 << tries.min(MOST_DOUBLED))
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{url}: {reason}")]
pub struct FetchError {
    pub url: String,
    pub reason: String,
    passing: bool,
}

impl FetchError {
    pub fn lasting(url: impl Into<String>, reason: impl ToString) -> Self {
        Self { url: url.into(), reason: reason.to_string(), passing: false }
    }

    fn request(url: &str, error: &RequestError) -> Self {
        Self { url: url.into(), reason: error.to_string(), passing: error.is_passing() }
    }
}

pub fn absolute(url: &str) -> String {
    if url.starts_with("//") { format!("https:{url}") } else { url.to_string() }
}

fn text(body: Vec<u8>) -> Result<String, RequestError> {
    String::from_utf8(body).map_err(|_| RequestError::Transport("not utf-8".into()))
}

type Mounts = AHashMap<String, (Arc<HabArchive>, usize)>;

#[derive(Clone)]
pub struct Http {
    client: Client,
    kept: Option<ResponseCache>,
    mounts: Arc<RwLock<Mounts>>,
}

impl Http {
    pub fn new(kept: Option<ResponseCache>) -> Self {
        Self { client: Client::new(), kept, mounts: Arc::default() }
    }

    pub fn mount(&self, prefix: &str, archive: Arc<HabArchive>) {
        let mut mounts = self.mounts.write().unwrap_or_else(|e| e.into_inner());
        for (index, entry) in archive.entries.iter().enumerate() {
            mounts.insert(format!("{prefix}/{}", entry.name), (archive.clone(), index));
        }
    }

    fn mounted(&self, url: &str) -> Option<Result<Bytes, FetchError>> {
        let mounts = self.mounts.read().unwrap_or_else(|e| e.into_inner());
        let (archive, index) = mounts.get(url)?;
        Some(archive.read(&archive.entries[*index]).map_err(|e| FetchError::lasting(url, e)))
    }

    pub async fn get(&self, url: &str) -> Result<Bytes, FetchError> {
        self.fetch(url, Freshness::Kept).await
    }

    pub async fn get_patiently(&self, url: &str) -> Result<Bytes, FetchError> {
        attempt(pause, async || self.get(url).await).await
    }

    pub async fn get_fresh(&self, url: &str) -> Result<Bytes, FetchError> {
        self.fetch(url, Freshness::Live).await
    }

    async fn fetch(&self, url: &str, freshness: Freshness) -> Result<Bytes, FetchError> {
        let url = absolute(url);
        if let Some(entry) = self.mounted(&url) {
            return entry;
        }
        if let Some(path) = url.strip_prefix("file://") {
            return platform::files::read(path).map(Bytes::from).map_err(|e| FetchError::lasting(&url, e));
        }
        let kept = match freshness {
            Freshness::Kept => self.kept.as_ref().zip(keep_for(&url)),
            Freshness::Live => None,
        };
        if let Some((cache, keep)) = kept
            && let Some(hit) = cache.get(&url, keep).await
        {
            return Ok(Bytes::from(hit));
        }
        let body = self.client.get(&url).await.map_err(|e| FetchError::request(&url, &e))?;
        if let Some((cache, _)) = kept {
            cache.put(&url, &body).await;
        }
        Ok(Bytes::from(body))
    }

    pub async fn read_text(&self, url: &str) -> Result<String, RequestError> {
        text(self.client.get(&absolute(url)).await?)
    }

    pub async fn post_json(&self, url: &str, body: &str) -> Result<String, RequestError> {
        text(self.client.post_json(&absolute(url), body).await?)
    }

    pub async fn get_text(&self, url: &str) -> Result<String, FetchError> {
        let bytes = self.get(url).await?;
        String::from_utf8(bytes.to_vec()).map_err(|_| FetchError::lasting(url, "not utf-8"))
    }
}

async fn attempt<T>(
    pause: impl Fn(u32) -> Duration,
    mut request: impl AsyncFnMut() -> Result<T, FetchError>,
) -> Result<T, FetchError> {
    let mut result = request().await;
    for tries in 0..RETRIES {
        if !result.as_ref().is_err_and(|error| error.passing) {
            break;
        }
        task::sleep(pause(tries)).await;
        result = request().await;
    }
    result
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Freshness {
    Kept,
    Live,
}

pub struct Done<T> {
    pub key: String,
    pub result: Result<T, FetchError>,
}

pub type Decode<T> = fn(Bytes) -> Result<T, String>;

struct Job<T> {
    key: String,
    url: String,
    decode: Decode<T>,
    tries: u32,
}

pub struct Fetcher<T> {
    jobs: async_channel::Sender<Job<T>>,
    done: Receiver<Done<T>>,
    inflight: AHashSet<String>,
}

impl<T: Portable + 'static> Fetcher<T> {
    pub fn new(http: Http, workers: usize) -> Self {
        let (jobs, waiting) = async_channel::unbounded::<Job<T>>();
        let (failed, resting) = async_channel::unbounded::<(Instant, Job<T>)>();
        let (sender, done) = unbounded();
        let again = jobs.downgrade();
        task::spawn("fetch-again", async move || {
            while let Ok((due, job)) = resting.recv().await {
                task::sleep(due.saturating_duration_since(Instant::now())).await;
                if again.upgrade().is_none_or(|jobs| jobs.try_send(job).is_err()) {
                    break;
                }
            }
        });
        for i in 0..workers.max(1) {
            let (waiting, failed, sender, http) = (waiting.clone(), failed.clone(), sender.clone(), http.clone());
            task::spawn(&format!("fetch-{i}"), async move || {
                while let Ok(Job { key, url, decode, tries }) = waiting.recv().await {
                    let fetched = http.get(&url).await;
                    if tries < RETRIES && fetched.as_ref().is_err_and(|error| error.passing) {
                        let _ = failed.try_send((Instant::now() + pause(tries), Job { key, url, decode, tries: tries + 1 }));
                        continue;
                    }
                    let result = fetched.and_then(|bytes| decode(bytes).map_err(|reason| FetchError::lasting(&url, reason)));
                    if sender.send(Done { key, result }).is_err() {
                        break;
                    }
                    task::breathe().await;
                }
            });
        }
        Self { jobs, done, inflight: AHashSet::new() }
    }

    pub fn request(&mut self, key: &str, url: &str, decode: Decode<T>) -> bool {
        if !self.inflight.insert(key.to_string()) {
            return false;
        }
        self.jobs.try_send(Job { key: key.to_string(), url: url.to_string(), decode, tries: 0 }).is_ok()
    }

    pub fn is_pending(&self, key: &str) -> bool {
        self.inflight.contains(key)
    }

    pub fn poll(&mut self) -> Option<Done<T>> {
        let done = self.done.try_recv().ok()?;
        self.inflight.remove(&done.key);
        Some(done)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    use super::*;

    fn attempts(fails: usize, error: RequestError) -> (bool, usize) {
        let mut calls = 0;
        let result = task::block_on(attempt(|_| Duration::ZERO, async || {
            calls += 1;
            if calls > fails { Ok(()) } else { Err(FetchError::request("https://site.test/a", &error)) }
        }));
        (result.is_ok(), calls)
    }

    #[test]
    fn a_passing_failure_is_repeated_five_times() {
        for error in [RequestError::Transport("timeout".into()), RequestError::Status(503)] {
            assert_eq!(attempts(0, error.clone()), (true, 1));
            assert_eq!(attempts(5, error.clone()), (true, 6));
            assert_eq!(attempts(9, error), (false, 6));
        }
        assert_eq!([0, 1, 4, 9].map(|tries| pause(tries).as_millis()), [100, 200, 1600, 1600]);
    }

    #[test]
    fn a_file_that_fails_rests_while_the_others_arrive() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let site = format!("http://{}", server.local_addr().expect("an address"));
        std::thread::spawn(move || {
            let mut failures = 0;
            for stream in server.incoming().flatten() {
                let mut line = String::new();
                let _ = BufReader::new(&stream).read_line(&mut line);
                let is_failing = line.contains("/late") && failures < 2;
                failures += usize::from(is_failing);
                let status = if is_failing { "503 Busy" } else { "200 OK" };
                let _ = write!(&stream, "HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            }
        });
        let mut fetcher = Fetcher::new(Http::new(None), 1);
        for name in ["late", "soon"] {
            fetcher.request(name, &format!("{site}/{name}"), |bytes| Ok(bytes.len()));
        }
        let arrived: Vec<_> = (0..2).map(|_| fetcher.done.recv_timeout(Duration::from_secs(20)).expect("both arrive")).collect();
        assert_eq!([&*arrived[0].key, &*arrived[1].key], ["soon", "late"]);
        assert!(arrived.iter().all(|done| done.result.as_ref().is_ok_and(|size| *size == 2)));
    }

    #[test]
    fn a_missing_file_is_asked_for_once() {
        assert_eq!(attempts(5, RequestError::Status(404)), (false, 1));
        assert_eq!(attempts(5, RequestError::Status(403)), (false, 1));
    }
}
