// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Background reader: finds `Client.txt` (via `valtrix-clientlog`), catches up on the
//! recent part of it once, then polls for new lines every [`POLL_EVERY`] on its own
//! thread. The UI only takes cheap snapshots ([`Watcher::snapshot`]).
//!
//! The statistics and the read position are cached in one small JSON file, so a
//! restart continues where reading stopped instead of re-reading the log.
//! Nothing runs while reading is disabled; disabling stops the thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use valtrix_clientlog::{LogTime, TailState, Tailer};

use crate::stats::Activity;

/// How often new lines are looked for.
pub const POLL_EVERY: Duration = Duration::from_millis(1500);
/// On first use only the end of a long log is read (≈ weeks of play).
const BACKLOG: u64 = 64 * 1024 * 1024;
/// Bytes read per step while catching up (keeps each step short).
const CATCH_UP_STEP: u64 = 4 * 1024 * 1024;
/// Day totals older than this are dropped.
const KEEP_DAYS: i64 = 400;
/// 2: other players' level-ups and deaths are no longer counted (statistics are read again).
/// 3: maps by name and per-session totals are counted (statistics are read again).
const CACHE_VERSION: u32 = 3;

pub type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    /// Reading is disabled.
    Off,
    /// Looking for `Client.txt`.
    Searching,
    /// No `Client.txt` in the usual places.
    NotFound,
    /// Catching up on the existing log (0..1).
    Reading(f32),
    /// Up to date; new lines are picked up as the game writes them.
    Live,
    /// The log could not be read (message for the UI).
    Error(String),
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub status: Status,
    pub activity: Arc<Activity>,
    pub path: Option<PathBuf>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            status: Status::Off,
            activity: Arc::new(Activity::default()),
            path: None,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Cache {
    version: u32,
    path: PathBuf,
    tail: TailState,
    activity: Activity,
}

pub struct Watcher {
    shared: Arc<Mutex<Snapshot>>,
    /// Bumped on every start / stop; a worker exits when it no longer matches.
    generation: Arc<AtomicU64>,
    /// `(enabled, configured path, league start)` the worker was started with.
    running: Mutex<(bool, String, Option<LogTime>)>,
    cache_file: PathBuf,
    waker: Waker,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Watcher {
    /// `cache_file`: where statistics and the read position are kept between runs.
    pub fn new(cache_file: PathBuf, waker: Waker) -> Self {
        Self {
            shared: Arc::new(Mutex::new(Snapshot::default())),
            generation: Arc::new(AtomicU64::new(0)),
            running: Mutex::new((false, String::new(), None)),
            cache_file,
            waker,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.shared).clone()
    }

    /// Starts or stops reading `path` (empty = auto-detect, as the config stores it).
    /// `since`: only what happened from then on counts (the current league's start);
    /// statistics kept from another start are read again. Cheap to call every frame:
    /// only a change restarts the worker.
    pub fn configure(&self, on: bool, path: &str, since: Option<LogTime>) {
        let mut running = lock(&self.running);
        let path = path.trim();
        if running.0 == on && (!on || (running.1 == path && running.2 == since)) {
            return;
        }
        *running = (on, path.to_owned(), since);
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if !on {
            *lock(&self.shared) = Snapshot::default();
            return;
        }
        lock(&self.shared).status = Status::Searching;
        let worker = Worker {
            configured: (!path.is_empty()).then(|| PathBuf::from(path)),
            since,
            shared: self.shared.clone(),
            generation: self.generation.clone(),
            mine: generation,
            cache_file: self.cache_file.clone(),
            waker: self.waker.clone(),
        };
        let spawned = std::thread::Builder::new()
            .name("client-log-activity".into())
            .spawn(move || worker.run());
        if let Err(e) = spawned {
            tracing::error!("activity reader thread: {e}");
            running.0 = false;
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        // Lets the worker save its cache and exit.
        self.generation.fetch_add(1, Ordering::SeqCst);
    }
}

struct Worker {
    /// Path chosen in the settings; `None` = auto-detect.
    configured: Option<PathBuf>,
    since: Option<LogTime>,
    shared: Arc<Mutex<Snapshot>>,
    generation: Arc<AtomicU64>,
    mine: u64,
    cache_file: PathBuf,
    waker: Waker,
}

impl Worker {
    fn alive(&self) -> bool {
        self.generation.load(Ordering::SeqCst) == self.mine
    }

    fn publish(&self, status: Status, activity: Option<&Activity>, path: Option<&Path>) {
        if !self.alive() {
            return;
        }
        {
            let mut s = lock(&self.shared);
            s.status = status;
            if let Some(a) = activity {
                s.activity = Arc::new(a.clone());
            }
            if let Some(p) = path {
                s.path = Some(p.to_owned());
            }
        }
        (self.waker)();
    }

    /// Sleeps `d` in short steps; `false` when the worker should stop.
    fn sleep(&self, d: Duration) -> bool {
        let until = Instant::now() + d;
        while Instant::now() < until {
            if !self.alive() {
                return false;
            }
            std::thread::sleep(Duration::from_millis(250).min(until - Instant::now()));
        }
        self.alive()
    }

    fn run(self) {
        while self.alive() {
            self.publish(Status::Searching, None, None);
            let found = match &self.configured {
                Some(p) => p.is_file().then(|| p.clone()),
                None => valtrix_clientlog::detect(),
            };
            let Some(path) = found else {
                self.publish(Status::NotFound, None, None);
                if !self.sleep(Duration::from_secs(10)) {
                    return;
                }
                continue;
            };
            tracing::info!("reading play activity from {}", path.display());
            if let Err(e) = self.follow(&path) {
                tracing::warn!("client log: {e}");
                self.publish(Status::Error(e.to_string()), None, None);
                if !self.sleep(Duration::from_secs(10)) {
                    return;
                }
            }
        }
    }

    /// Reads `path` until the worker is stopped (`Ok`) or the file fails (`Err`).
    fn follow(&self, path: &Path) -> std::io::Result<()> {
        let cached = load_cache(&self.cache_file, path).filter(|c| c.activity.since == self.since);
        let (mut activity, state) = match cached {
            Some(c) => (c.activity, c.tail),
            None => {
                let len = std::fs::metadata(path)?.len();
                let state = TailState {
                    offset: len.saturating_sub(BACKLOG),
                    created_ms: None,
                };
                let mut activity = Activity::default();
                activity.since = self.since;
                (activity, state)
            }
        };
        let mut tail = Tailer::new(path, state);
        let mut dirty = false;
        let mut saved_at = Instant::now();
        let mut published_at = Instant::now();
        let mut live = false;
        let first = tail.state().offset;
        self.publish(Status::Reading(0.0), Some(&activity), Some(path));
        while self.alive() {
            let mut events = false;
            let poll = tail.poll(CATCH_UP_STEP, |line| events |= activity.feed_line(line))?;
            dirty |= poll.lines > 0;
            if poll.at_end {
                if !live {
                    live = true;
                    activity.prune(LogTime::now_local().day(), KEEP_DAYS);
                    save_cache(&self.cache_file, path, tail.state(), &activity);
                    saved_at = Instant::now();
                    dirty = false;
                    self.publish(Status::Live, Some(&activity), None);
                    published_at = Instant::now();
                } else if events || (poll.lines > 0 && published_at.elapsed() > Duration::from_secs(30)) {
                    // New events show at once; plain play time ticks at most twice a minute.
                    self.publish(Status::Live, Some(&activity), None);
                    published_at = Instant::now();
                }
                if dirty && saved_at.elapsed() > Duration::from_secs(60) {
                    save_cache(&self.cache_file, path, tail.state(), &activity);
                    saved_at = Instant::now();
                    dirty = false;
                }
                if !self.sleep(POLL_EVERY) {
                    break;
                }
            } else {
                live = false;
                let first = first.min(poll.len) as f32;
                let progress = (tail.state().offset as f32 - first) / (poll.len as f32 - first).max(1.0);
                self.publish(Status::Reading(progress.clamp(0.0, 1.0)), Some(&activity), None);
            }
        }
        if dirty {
            save_cache(&self.cache_file, path, tail.state(), &activity);
        }
        Ok(())
    }
}

fn load_cache(file: &Path, path: &Path) -> Option<Cache> {
    let text = std::fs::read_to_string(file).ok()?;
    let cache: Cache = serde_json::from_str(&text)
        .map_err(|e| tracing::warn!("activity cache ignored: {e}"))
        .ok()?;
    (cache.version == CACHE_VERSION && cache.path == path).then_some(cache)
}

fn save_cache(file: &Path, path: &Path, tail: TailState, activity: &Activity) {
    let cache = Cache {
        version: CACHE_VERSION,
        path: path.to_owned(),
        tail,
        activity: activity.clone(),
    };
    let write = || -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(&cache).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, file)
    };
    if let Err(e) = write() {
        tracing::warn!("saving activity cache: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_round_trip_is_tied_to_the_log_path() {
        let dir = std::env::temp_dir().join(format!("valtrix-activity-cache-{}", std::process::id()));
        let file = dir.join("activity.json");
        let mut a = Activity::default();
        a.feed_line("2026/12/10 20:00:00 ***** LOG FILE OPENING *****");
        let log = PathBuf::from("C:\\Games\\Path of Exile 2\\logs\\Client.txt");
        let tail = TailState {
            offset: 1234,
            created_ms: Some(5),
        };
        save_cache(&file, &log, tail, &a);
        let back = load_cache(&file, &log).unwrap();
        assert_eq!((back.tail, back.activity), (tail, a));
        assert!(load_cache(&file, Path::new("D:\\other\\Client.txt")).is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn disabled_watcher_reports_off() {
        let w = Watcher::new(std::env::temp_dir().join("valtrix-unused.json"), Arc::new(|| {}));
        assert_eq!(w.snapshot().status, Status::Off);
        w.configure(false, "", None);
        assert_eq!(w.snapshot().status, Status::Off);
    }
}
