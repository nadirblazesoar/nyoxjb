// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Background fetching with a disk cache. The UI thread only reads snapshots and
//! queues requests; two worker threads do the network work (category data, icons).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

use crate::category::Category;
use crate::model::{Overview, parse_overview};
use crate::{FRESH_FOR, MIN_REFETCH, MIRROR, league_slug};

const API: &str = "https://poe.ninja/poe2/api/economy/exchange/current/overview";

/// What the UI knows about one category of one league.
#[derive(Debug, Clone, Default)]
pub struct CategoryState {
    pub data: Option<Arc<Overview>>,
    /// When `data` was downloaded (file time for disk-cached data).
    pub fetched_at: Option<SystemTime>,
    /// When the mirror took `data` from poe.ninja, when the mirror said so: the prices
    /// are at least this old, however recently they were downloaded.
    pub data_at: Option<SystemTime>,
    pub loading: bool,
    pub error: Option<String>,
    last_request: Option<Instant>,
}

impl CategoryState {
    /// How old the prices are: since the mirror took them, else since the download.
    pub fn data_time(&self) -> Option<SystemTime> {
        self.data_at.or(self.fetched_at)
    }

    pub fn is_fresh(&self) -> bool {
        self.fetched_at
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < FRESH_FOR)
    }

    /// Manual refresh allowed (not loading, last request older than [`MIN_REFETCH`]).
    pub fn can_refresh(&self) -> bool {
        !self.loading && self.last_request.is_none_or(|t| t.elapsed() >= MIN_REFETCH)
    }

    /// How long until [`EconomyService::ensure`] would ask for new data again. A page that
    /// stays open repaints itself then; after a failed request that is [`MIN_REFETCH`].
    pub fn refetch_in(&self) -> Duration {
        let left = |limit: Duration, age: Option<Duration>| age.map_or(Duration::ZERO, |a| limit.saturating_sub(a));
        left(FRESH_FOR, self.fetched_at.and_then(|t| t.elapsed().ok()))
            .max(left(MIN_REFETCH, self.last_request.map(|t| t.elapsed())))
    }
}

/// Decoded item icon (RGBA8, unpremultiplied).
#[derive(Debug, Clone)]
pub struct IconImage {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

type Key = (String, Category);

/// What a queued data request may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Disk cache, then the network when the cache is stale.
    Normal,
    /// Network now (manual refresh).
    Force,
}
type Waker = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Inner {
    categories: HashMap<Key, CategoryState>,
    icons_requested: HashSet<String>,
    icons_ready: HashMap<String, IconImage>,
}

pub struct EconomyService {
    inner: Arc<Mutex<Inner>>,
    data_tx: Sender<(Key, Mode)>,
    icon_tx: Sender<String>,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl EconomyService {
    /// `cache_dir`: where JSON and icons are cached; `user_agent`: sent with every request.
    pub fn new(cache_dir: PathBuf, user_agent: String, waker: Waker) -> Self {
        let inner = Arc::new(Mutex::new(Inner::default()));
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(user_agent)
            .build()
            .into();

        let (data_tx, data_rx) = channel();
        {
            let (inner, agent, dir, waker) = (inner.clone(), agent.clone(), cache_dir.clone(), waker.clone());
            let _ = std::thread::Builder::new()
                .name("economy-data".into())
                .spawn(move || data_worker(data_rx, &inner, &agent, &dir, &waker));
        }
        let (icon_tx, icon_rx) = channel();
        {
            let (inner, dir) = (inner.clone(), cache_dir.join("ninja-icons"));
            let _ = std::thread::Builder::new()
                .name("economy-icons".into())
                .spawn(move || icon_worker(icon_rx, &inner, &agent, &dir, &waker));
        }
        Self {
            inner,
            data_tx,
            icon_tx,
        }
    }

    pub fn state(&self, league: &str, cat: Category) -> CategoryState {
        lock(&self.inner)
            .categories
            .get(&(league.to_owned(), cat))
            .cloned()
            .unwrap_or_default()
    }

    /// Loads the category if there is no fresh data (disk cache first, then network).
    pub fn ensure(&self, league: &str, cat: Category) {
        self.request(league, cat, false);
    }

    /// Re-downloads now, if [`CategoryState::can_refresh`].
    pub fn refresh(&self, league: &str, cat: Category) {
        self.request(league, cat, true);
    }

    fn request(&self, league: &str, cat: Category, force: bool) {
        let key = (league.to_owned(), cat);
        let mut inner = lock(&self.inner);
        let st = inner.categories.entry(key.clone()).or_default();
        let wanted = if force {
            st.can_refresh()
        } else {
            !st.loading && !st.is_fresh() && st.last_request.is_none_or(|t| t.elapsed() >= MIN_REFETCH)
        };
        if wanted {
            st.loading = true;
            st.last_request = Some(Instant::now());
            let _ = self.data_tx.send((key, if force { Mode::Force } else { Mode::Normal }));
        }
    }

    /// Decoded icon for `url` once downloaded (returned once; the UI keeps the texture).
    /// The first call queues the download.
    pub fn take_icon(&self, url: &str) -> Option<IconImage> {
        let mut inner = lock(&self.inner);
        if let Some(img) = inner.icons_ready.remove(url) {
            return Some(img);
        }
        if inner.icons_requested.insert(url.to_owned()) {
            let _ = self.icon_tx.send(url.to_owned());
        }
        None
    }
}

fn cache_file(dir: &Path, league: &str, cat: Category) -> PathBuf {
    let league: String = league
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    dir.join("ninja").join(league).join(format!("{}.json", cat.api_type()))
}

fn data_worker(rx: Receiver<(Key, Mode)>, inner: &Mutex<Inner>, agent: &ureq::Agent, dir: &Path, waker: &Waker) {
    for ((league, cat), mode) in rx {
        let force = mode == Mode::Force;
        let key = (league.clone(), cat);
        let file = cache_file(dir, &league, cat);

        // Disk cache: show it right away; skip the network while it is fresh.
        let mut fresh_on_disk = false;
        if let Ok(text) = std::fs::read_to_string(&file)
            && let Ok(data) = parse_overview(&text)
        {
            let at = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            fresh_on_disk = at.and_then(|t| t.elapsed().ok()).is_some_and(|a| a < FRESH_FOR);
            let mut g = lock(inner);
            let st = g.categories.entry(key.clone()).or_default();
            if st.data.is_none() || force {
                st.data = Some(Arc::new(data));
                st.fetched_at = at;
                st.data_at = read_data_time(&file);
            }
            if fresh_on_disk && !force {
                st.loading = false;
            }
            drop(g);
            waker();
        }
        if fresh_on_disk && !force {
            continue;
        }

        let result = fetch(agent, &league, cat);
        let mut g = lock(inner);
        let st = g.categories.entry(key).or_default();
        st.loading = false;
        match result {
            Ok((data, text, data_at)) => {
                tracing::info!("poe.ninja {} / {}: {} items", league, cat.api_type(), data.items.len());
                st.data = Some(Arc::new(data));
                st.fetched_at = Some(SystemTime::now());
                st.data_at = data_at;
                st.error = None;
                drop(g);
                if let Some(parent) = file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(&file, text) {
                    tracing::warn!("economy cache write failed: {e}");
                }
                write_data_time(&file, data_at);
            }
            Err(e) => {
                tracing::warn!("poe.ninja {} / {} failed: {e}", league, cat.api_type());
                st.error = Some(e);
                drop(g);
            }
        }
        waker();
    }
}

/// Next to a cached file: when the mirror took its data from poe.ninja (Unix seconds).
fn data_time_file(file: &Path) -> PathBuf {
    file.with_extension("at")
}

fn read_data_time(file: &Path) -> Option<SystemTime> {
    let secs: u64 = std::fs::read_to_string(data_time_file(file))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
}

fn write_data_time(file: &Path, at: Option<SystemTime>) {
    let path = data_time_file(file);
    match at.and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()) {
        Some(d) => {
            let _ = std::fs::write(path, d.as_secs().to_string());
        }
        None => {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// `Sun, 20 Dec 2026 12:31:04 GMT` (an HTTP date) as a time.
fn http_date(text: &str) -> Option<SystemTime> {
    let mut parts = text.split_whitespace().skip(1);
    let day: i64 = parts.next()?.parse().ok()?;
    let month = match parts.next()? {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i64 = parts.next()?.parse().ok()?;
    let mut clock = parts.next()?.split(':').map(|v| v.parse::<i64>().ok());
    let (h, m, s) = (clock.next()??, clock.next()??, clock.next()??);
    // Days since 1970-01-01 (Howard Hinnant's `days_from_civil`).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + h * 3600 + m * 60 + s;
    u64::try_from(secs)
        .ok()
        .map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s))
}

/// The project's mirror first; poe.ninja itself only while the mirror is unavailable.
/// With the data comes the time the mirror took it from poe.ninja: the mirror's files are
/// published together right after the crawl, so that is their `Last-Modified`.
fn fetch(agent: &ureq::Agent, league: &str, cat: Category) -> Result<(Overview, String, Option<SystemTime>), String> {
    let get_text = |req: ureq::RequestBuilder<ureq::typestate::WithoutBody>| {
        req.call()
            .map_err(|e| e.to_string())
            .and_then(|mut r| {
                let modified = r
                    .headers()
                    .get("last-modified")
                    .and_then(|v| v.to_str().ok())
                    .and_then(http_date);
                let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
                Ok((text, modified))
            })
            .and_then(|(text, modified)| {
                parse_overview(&text)
                    .map(|o| (o, text, modified))
                    .map_err(|e| e.to_string())
            })
    };
    let mirror = std::env::var("VALTRIX_NINJA_MIRROR").unwrap_or_else(|_| MIRROR.to_owned());
    if mirror != "off" {
        let url = format!(
            "{}/{}/{}.json",
            mirror.trim_end_matches('/'),
            league_slug(league),
            cat.api_type()
        );
        match get_text(agent.get(&url)) {
            Ok(r) => return Ok(r),
            Err(e) => tracing::warn!("economy mirror unavailable ({url}): {e}; asking poe.ninja directly"),
        }
    }
    // poe.ninja itself does not say when it counted the prices.
    get_text(agent.get(API).query("league", league).query("type", cat.api_type())).map(|(o, text, _)| (o, text, None))
}

fn icon_file(dir: &Path, url: &str) -> PathBuf {
    let tail = url.split("://").nth(1).unwrap_or(url);
    let name: String = tail
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' })
        .collect();
    dir.join(name)
}

fn icon_worker(rx: Receiver<String>, inner: &Mutex<Inner>, agent: &ureq::Agent, dir: &Path, waker: &Waker) {
    for url in rx {
        let file = icon_file(dir, &url);
        let bytes = match std::fs::read(&file) {
            Ok(b) => Some(b),
            Err(_) => {
                let fetched = agent
                    .get(&url)
                    .call()
                    .and_then(|mut r| r.body_mut().with_config().limit(2 << 20).read_to_vec());
                match fetched {
                    Ok(b) => {
                        let _ = std::fs::create_dir_all(dir);
                        let _ = std::fs::write(&file, &b);
                        Some(b)
                    }
                    Err(e) => {
                        tracing::debug!("icon {url}: {e}");
                        None
                    }
                }
            }
        };
        let Some(img) = bytes.and_then(|b| image::load_from_memory(&b).ok()) else {
            continue;
        };
        let img = img.to_rgba8();
        let icon = IconImage {
            size: [img.width() as usize, img.height() as usize],
            rgba: img.into_raw(),
        };
        lock(inner).icons_ready.insert(url, icon);
        waker();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_dates() {
        let at = |s: u64| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(s));
        assert_eq!(http_date("Sun, 20 Dec 2026 12:31:04 GMT"), at(1_797_769_864));
        assert_eq!(http_date("Thu, 01 Jan 1970 00:00:00 GMT"), at(0));
        assert_eq!(http_date("Tue, 29 Feb 2000 23:59:59 GMT"), at(951_868_799));
        assert_eq!(http_date("yesterday"), None);
    }

    #[test]
    fn the_data_time_is_kept_next_to_the_cache() {
        let dir = std::env::temp_dir().join(format!("valtrix-econ-at-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Currency.json");
        assert_eq!(read_data_time(&file), None);
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_769_864);
        write_data_time(&file, Some(at));
        assert_eq!(read_data_time(&file), Some(at));
        write_data_time(&file, None);
        assert_eq!(read_data_time(&file), None);
        let state = CategoryState {
            fetched_at: Some(SystemTime::now()),
            data_at: Some(at),
            ..Default::default()
        };
        assert_eq!(state.data_time(), Some(at));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn refetch_waits_for_the_data_to_age_or_for_the_retry_limit() {
        let near = |a: Duration, b: Duration| a <= b && b - a < Duration::from_secs(5);
        assert_eq!(CategoryState::default().refetch_in(), Duration::ZERO);

        let fresh = CategoryState {
            fetched_at: Some(SystemTime::now()),
            last_request: Some(Instant::now()),
            ..Default::default()
        };
        assert!(near(fresh.refetch_in(), FRESH_FOR));

        // Old data, the request just failed: not before the retry limit.
        let failed = CategoryState {
            fetched_at: Some(SystemTime::now() - FRESH_FOR * 2),
            last_request: Some(Instant::now()),
            ..Default::default()
        };
        assert!(near(failed.refetch_in(), MIN_REFETCH));
    }
}
