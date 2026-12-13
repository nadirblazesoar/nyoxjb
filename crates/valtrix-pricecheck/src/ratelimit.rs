// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Client-side limiter for the official trade API.
//!
//! GGG announces its limits in response headers:
//!
//! ```text
//! X-Rate-Limit-Policy: trade-search-request-limit
//! X-Rate-Limit-Rules: Ip
//! X-Rate-Limit-Ip: 5:10:60,15:60:300,...        (max hits : window s : penalty s)
//! X-Rate-Limit-Ip-State: 1:10:0,2:60:0,...      (current hits : window s : restricted s)
//! ```
//!
//! The limiter keeps every window one request below the announced maximum and counts
//! it 2 s longer than announced (the server starts a window when a request arrives,
//! not when we send it). It trusts the server's own counters: requests from other tools
//! or a browser on the same IP count against our budget too. It never retries a 429
//! on its own: it waits out `Retry-After` and reports the wait instead.
//!
//! One block is not announced anywhere: a client the site does not take for a visitor
//! (it sends no session cookie back) is stopped for ten minutes at its 31st request,
//! search and fetch counted together, with a 429 that has no rate-limit headers (seen in
//! December 2026). The trade source sends the cookie back, so this should not come; if
//! such a 429 arrives anyway, [`RateLimiter::caution`] keeps all requests together well
//! below that count for the rest of the session.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::market::MarketError;

/// Which endpoint family a request belongs to; each has its own server policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endpoint {
    Search,
    Fetch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub max: u32,
    pub window: Duration,
}

#[derive(Debug, Default)]
struct Policy {
    rules: Vec<Rule>,
    sent: VecDeque<Instant>,
    blocked_until: Option<Instant>,
    /// Requests the server counted but we did not send (another tool or a browser on
    /// this IP): `(window, seen at)`, each counted only in its own window.
    foreign: Vec<(Duration, Instant)>,
    /// `rules` came from a response's headers.
    from_server: bool,
    /// Extra client-side spacing between requests (batch tools); not overwritten by
    /// server headers.
    min_interval: Duration,
}

/// One window of a [`LimitState`]: how full it is right now.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowState {
    /// The announced maximum.
    pub max: u32,
    /// What Valtrix allows itself (`max` minus the headroom).
    pub allowed: u32,
    pub window: Duration,
    /// Requests counted in the window (padded by 2 s), ours and foreign.
    pub used: u32,
    /// Of `used`: requests the server counted that Valtrix did not send.
    pub foreign: u32,
}

/// The limiter's view of one endpoint, for the "Trade limits" panel.
#[derive(Debug, Clone, PartialEq)]
pub struct LimitState {
    pub endpoint: Endpoint,
    /// Shortest window first; a window announced by the server and our own floor
    /// for the same length are shown once (the stricter one).
    pub windows: Vec<WindowState>,
    /// Paused (a 429, or the server's own counters full) for this long.
    pub blocked_for: Duration,
    /// Rules came from the server's headers (else the built-in ones).
    pub from_server: bool,
    /// After an unannounced block (see [`RateLimiter::caution`]): requests, search and
    /// fetch together, still allowed right now. The same number for every endpoint.
    pub shared_left: Option<u32>,
}

/// How many price checks (one search and one fetch each) fit into every window
/// right now without waiting; zero while an endpoint is paused.
pub fn checks_available(states: &[LimitState]) -> u32 {
    states
        .iter()
        .map(|s| {
            if !s.blocked_for.is_zero() {
                return 0;
            }
            let own = s
                .windows
                .iter()
                .map(|w| w.allowed.saturating_sub(w.used))
                .min()
                .unwrap_or(0);
            // A check is a search and a fetch out of the shared budget.
            s.shared_left.map_or(own, |left| own.min(left / 2))
        })
        .min()
        .unwrap_or(0)
}

fn rule(max: u32, secs: u64) -> Rule {
    Rule {
        max,
        window: Duration::from_secs(secs),
    }
}

/// Rules observed from the live API (December 2026); used until the first response
/// tells us the current ones.
fn initial_rules(e: Endpoint) -> Vec<Rule> {
    let mut rules = match e {
        Endpoint::Search => vec![rule(5, 10), rule(15, 60), rule(30, 300), rule(600, 21600)],
        Endpoint::Fetch => vec![rule(12, 4), rule(16, 12), rule(50, 300), rule(1000, 21600)],
    };
    rules.extend(floor_rules(e));
    rules
}

/// Our own ceiling, kept on top of whatever the server announces: the search rules
/// GGG announced in December 2026 (5 per 10 s, 15 per minute, 30 per 5 minutes), so
/// they hold even when a response (a 429, say) comes without rate-limit headers.
fn floor_rules(e: Endpoint) -> Vec<Rule> {
    match e {
        Endpoint::Search => vec![rule(5, 10), rule(15, 60), rule(30, 300)],
        Endpoint::Fetch => Vec::new(),
    }
}

/// Requests kept free in every window: headroom for clock skew and for a browser
/// tab the user may have open on the same IP.
const HEADROOM: u32 = 1;

/// The unannounced block struck at the request after this many, search and fetch
/// counted together.
const UNANNOUNCED_MAX: u32 = 30;

/// Windows of the shared limit kept after an unannounced block: the first such block
/// brings the first one, another block the second. The site's own window is not known;
/// what was seen puts it between 5 and 13 minutes.
const CAUTION_WINDOWS: [Duration; 2] = [Duration::from_secs(300), Duration::from_secs(900)];

/// What the shared limit allows: one check (a search and its fetch) below the count.
const SHARED_ALLOWED: u32 = UNANNOUNCED_MAX - 2;

/// Every window is counted this much longer than announced: the server's window
/// starts when a request arrives, ours when it leaves (Exiled Exchange 2 pads its
/// windows the same way, by 2 s by default).
const WINDOW_PAD: Duration = Duration::from_secs(2);

/// When the requests counted in `r`'s window were sent (ours and foreign ones),
/// oldest first.
fn in_window(p: &Policy, r: &Rule, now: Instant) -> Vec<Instant> {
    let window = r.window + WINDOW_PAD;
    let mut times: Vec<Instant> = p
        .sent
        .iter()
        .chain(p.foreign.iter().filter(|(w, _)| *w == r.window).map(|(_, t)| t))
        .filter(|t| now.duration_since(**t) < window)
        .copied()
        .collect();
    times.sort();
    times
}

#[derive(Debug, Default)]
pub struct RateLimiter {
    policies: Mutex<HashMap<Endpoint, Policy>>,
    spacing: Mutex<Spacing>,
    /// Unannounced blocks met in this session (see [`RateLimiter::caution`]).
    cautions: AtomicUsize,
}

/// Optional random gap between any two requests (all endpoints together), for batch
/// tools: an even, machine-like cadence is avoided and nothing goes out faster than `min`.
#[derive(Debug, Default)]
struct Spacing {
    min: Duration,
    max: Duration,
    next_at: Option<Instant>,
    rng: u64,
}

impl Spacing {
    /// xorshift64*: plenty for jitter, no extra dependency.
    fn next_gap(&mut self) -> Duration {
        if self.rng == 0 {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0x9e37_79b9, |d| d.as_nanos() as u64);
            self.rng = nanos | 1;
        }
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        let unit = (self.rng.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 11) as f64 / (1u64 << 53) as f64;
        let span = self.max.saturating_sub(self.min);
        self.min + span.mul_f64(unit)
    }
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    fn with<R>(&self, e: Endpoint, f: impl FnOnce(&mut Policy) -> R) -> R {
        let mut g = self.policies.lock().unwrap_or_else(|p| p.into_inner());
        let p = g.entry(e).or_insert_with(|| Policy {
            rules: initial_rules(e),
            ..Policy::default()
        });
        f(p)
    }

    /// Keeps at least `interval` between two requests to `e`, on top of GGG's rules.
    pub fn set_min_interval(&self, e: Endpoint, interval: Duration) {
        self.with(e, |p| p.min_interval = interval);
    }

    /// Spaces every request (search and fetch alike) by a random gap in `min..=max`.
    pub fn set_random_spacing(&self, min: Duration, max: Duration) {
        let mut sp = self.spacing.lock().unwrap_or_else(|p| p.into_inner());
        sp.min = min;
        sp.max = max.max(min);
    }

    /// The next request continues the one just made: no random gap before it. The trade
    /// site's own rules still apply.
    pub fn skip_gap(&self) {
        self.spacing.lock().unwrap_or_else(|p| p.into_inner()).next_at = None;
    }

    fn spacing_wait(&self, now: Instant) -> Duration {
        let sp = self.spacing.lock().unwrap_or_else(|p| p.into_inner());
        sp.next_at.map_or(Duration::ZERO, |t| t.saturating_duration_since(now))
    }

    fn schedule_next(&self, now: Instant) {
        let mut sp = self.spacing.lock().unwrap_or_else(|p| p.into_inner());
        if !sp.max.is_zero() {
            let gap = sp.next_gap();
            sp.next_at = Some(now + gap);
        }
    }

    /// How long a request to `e` has to wait right now.
    pub fn wait_time(&self, e: Endpoint, now: Instant) -> Duration {
        let shared = self.shared_wait(now);
        self.with(e, |p| wait_for(p, now)).max(shared)
    }

    /// The site blocked a request outside its announced limits. From now on all requests
    /// together stay below the count that block struck at: [`UNANNOUNCED_MAX`] minus one
    /// check, per five minutes, and per fifteen after a second block. Returns that limit.
    /// It lasts until the app closes.
    pub fn caution(&self) -> (u32, Duration) {
        let met = self.cautions.fetch_add(1, Ordering::Relaxed) + 1;
        (SHARED_ALLOWED, CAUTION_WINDOWS[met.min(CAUTION_WINDOWS.len()) - 1])
    }

    /// The shared limit's window, once [`caution`](Self::caution) was called.
    fn shared_window(&self) -> Option<Duration> {
        let met = self.cautions.load(Ordering::Relaxed);
        (met > 0).then(|| CAUTION_WINDOWS[met.min(CAUTION_WINDOWS.len()) - 1])
    }

    /// When the requests of every endpoint that count for the shared limit were sent,
    /// oldest first; `None` without that limit.
    fn shared_sent(&self, now: Instant) -> Option<(Duration, Vec<Instant>)> {
        let window = self.shared_window()? + WINDOW_PAD;
        let g = self.policies.lock().unwrap_or_else(|p| p.into_inner());
        let mut times: Vec<Instant> = g
            .values()
            .flat_map(|p| p.sent.iter())
            .filter(|t| now.duration_since(**t) < window)
            .copied()
            .collect();
        times.sort();
        Some((window, times))
    }

    /// How long any request has to wait for the shared limit.
    fn shared_wait(&self, now: Instant) -> Duration {
        let Some((window, times)) = self.shared_sent(now) else {
            return Duration::ZERO;
        };
        let allowed = SHARED_ALLOWED as usize;
        if times.len() < allowed {
            return Duration::ZERO;
        }
        // The request that has to leave the window before another one fits.
        (times[times.len() - allowed] + window).saturating_duration_since(now)
    }

    /// Blocks until a request to `e` is allowed, then records it.
    /// Fails instead of waiting longer than `max_wait` (the UI shows the wait).
    pub fn acquire(&self, e: Endpoint, cancel: &AtomicBool, max_wait: Duration) -> Result<(), MarketError> {
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(MarketError::Cancelled);
            }
            let now = Instant::now();
            let gap = self.spacing_wait(now).max(self.shared_wait(now));
            let wait = self.with(e, |p| {
                let w = wait_for(p, now).max(gap);
                if w.is_zero() {
                    p.sent.push_back(now);
                }
                w
            });
            if wait.is_zero() {
                self.schedule_next(now);
                return Ok(());
            }
            if wait > max_wait {
                tracing::warn!("{e:?} request held back: limiter wait {wait:?} exceeds {max_wait:?}");
                return Err(MarketError::RateLimited {
                    retry_after_secs: wait.as_secs().max(1),
                });
            }
            std::thread::sleep(wait.min(Duration::from_millis(100)));
        }
    }

    /// Learns the current rules and counters from a response's headers.
    pub fn update(&self, e: Endpoint, header: impl Fn(&str) -> Option<String>) {
        let now = Instant::now();
        let Some(names) = header("x-rate-limit-rules") else {
            return;
        };
        let mut rules = Vec::new();
        let mut block = Duration::ZERO;
        // (window, requests the server counts in it)
        let mut counted: Vec<(Duration, u32)> = Vec::new();
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            let limits = header(&format!("x-rate-limit-{name}")).map(|v| parse_triples(&v));
            let state = header(&format!("x-rate-limit-{name}-state")).map(|v| parse_triples(&v));
            if let Some(limits) = &limits {
                rules.extend(limits.iter().map(|&(max, window, _)| Rule {
                    max,
                    window: Duration::from_secs(u64::from(window)),
                }));
            }
            // Trust the server's counters: if a window is (nearly) full — possibly because
            // of requests we did not make — wait the whole window out.
            for &(current, window, restricted) in state.iter().flatten() {
                counted.push((Duration::from_secs(u64::from(window)), current));
                if restricted > 0 {
                    block = block.max(Duration::from_secs(u64::from(restricted)));
                }
                let max = limits
                    .iter()
                    .flatten()
                    .find(|l| l.1 == window)
                    .map_or(u32::MAX, |l| l.0);
                if current.saturating_add(HEADROOM) >= max {
                    block = block.max(Duration::from_secs(u64::from(window)));
                }
            }
        }
        self.with(e, |p| {
            if !rules.is_empty() {
                rules.extend(floor_rules(e));
                if rules != p.rules {
                    tracing::info!(
                        "trade API {e:?} rules: {}",
                        rules
                            .iter()
                            .map(|r| format!("{}/{}s", r.max, r.window.as_secs()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                }
                p.rules = rules;
                p.from_server = true;
            }
            if !block.is_zero() {
                p.blocked_until = Some(p.blocked_until.map_or(now + block, |b| b.max(now + block)));
            }
            // The server counts more than we sent: someone else uses this IP's budget.
            // Count the difference as sent now (it leaves the window last, the safe side).
            for (window, current) in counted {
                let own = p
                    .sent
                    .iter()
                    .filter(|t| now.duration_since(**t) < window + WINDOW_PAD)
                    .count() as u32;
                p.foreign.retain(|(w, _)| *w != window);
                let extra = current.saturating_sub(own);
                if extra > 0 {
                    tracing::info!(
                        "trade API {e:?}: {extra} requests from elsewhere in the {}s window",
                        window.as_secs()
                    );
                }
                p.foreign.extend((0..extra).map(|_| (window, now)));
            }
        });
    }

    /// How full every window of `e` is right now (read only).
    pub fn snapshot(&self, e: Endpoint, now: Instant) -> LimitState {
        let shared_left = self
            .shared_sent(now)
            .map(|(_, times)| SHARED_ALLOWED.saturating_sub(times.len() as u32));
        self.with(e, |p| {
            let mut windows: Vec<WindowState> = Vec::new();
            for r in &p.rules {
                let times = in_window(p, r, now);
                let foreign = p
                    .foreign
                    .iter()
                    .filter(|(w, t)| *w == r.window && now.duration_since(*t) < r.window + WINDOW_PAD)
                    .count() as u32;
                let state = WindowState {
                    max: r.max,
                    allowed: r.max.saturating_sub(HEADROOM).max(1),
                    window: r.window,
                    used: times.len() as u32,
                    foreign,
                };
                match windows.iter_mut().find(|w| w.window == r.window) {
                    Some(w) if state.max < w.max => *w = state,
                    Some(_) => {}
                    None => windows.push(state),
                }
            }
            windows.sort_by_key(|w| w.window);
            LimitState {
                endpoint: e,
                windows,
                blocked_for: p
                    .blocked_until
                    .map_or(Duration::ZERO, |b| b.saturating_duration_since(now)),
                from_server: p.from_server,
                shared_left,
            }
        })
    }

    /// Whether one more request to `e` now still leaves at least half of every window
    /// free (a wider ladder step is worth it only then).
    pub fn spare(&self, e: Endpoint, now: Instant) -> bool {
        // After an unannounced block nothing is spent on wider searches.
        if self.shared_window().is_some() {
            return false;
        }
        self.with(e, |p| {
            if p.blocked_until.is_some_and(|b| b > now) {
                return false;
            }
            p.rules.iter().all(|r| {
                let used = in_window(p, r, now).len() as u32;
                (used + 1) * 2 <= r.max
            })
        })
    }

    /// A 429 answer: honour `Retry-After` (seconds), at least the shortest window.
    pub fn penalise(&self, e: Endpoint, retry_after_secs: Option<u64>) -> u64 {
        let now = Instant::now();
        self.with(e, |p| {
            let min_window = p.rules.iter().map(|r| r.window.as_secs()).min().unwrap_or(60);
            let secs = retry_after_secs.unwrap_or(min_window).max(1);
            p.blocked_until = Some(now + Duration::from_secs(secs));
            secs
        })
    }
}

fn wait_for(p: &mut Policy, now: Instant) -> Duration {
    let longest = p.rules.iter().map(|r| r.window).max().unwrap_or_default() + WINDOW_PAD;
    while p.sent.front().is_some_and(|t| now.duration_since(*t) > longest) {
        p.sent.pop_front();
    }
    p.foreign.retain(|(w, t)| now.duration_since(*t) < *w + WINDOW_PAD);
    let mut wait = p
        .blocked_until
        .map_or(Duration::ZERO, |b| b.saturating_duration_since(now));
    if let Some(last) = p.sent.back() {
        wait = wait.max((*last + p.min_interval).saturating_duration_since(now));
    }
    for r in &p.rules {
        let allowed = r.max.saturating_sub(HEADROOM).max(1) as usize;
        let times = in_window(p, r, now);
        if times.len() >= allowed {
            // The request that has to leave the window before another one fits.
            let oldest = times[times.len() - allowed];
            wait = wait.max((oldest + r.window + WINDOW_PAD).saturating_duration_since(now));
        }
    }
    wait
}

/// `"5:10:60,15:60:300"` → `[(5, 10, 60), (15, 60, 300)]`.
fn parse_triples(v: &str) -> Vec<(u32, u32, u32)> {
    v.split(',')
        .filter_map(|part| {
            let mut it = part.trim().split(':').map(|n| n.trim().parse::<u32>().ok());
            Some((it.next()??, it.next()??, it.next()??))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn an_unannounced_block_brings_a_shared_limit() {
        let l = RateLimiter::new();
        let both = |l: &RateLimiter, now| vec![l.snapshot(Endpoint::Search, now), l.snapshot(Endpoint::Fetch, now)];
        let t0 = Instant::now();
        // 14 checks, one every ten seconds: no announced rule is near.
        let start = t0 - Duration::from_secs(130);
        for i in 0..14 {
            let at = start + Duration::from_secs(10 * i);
            l.with(Endpoint::Search, |p| p.sent.push_back(at));
            l.with(Endpoint::Fetch, |p| p.sent.push_back(at));
        }
        assert!(l.wait_time(Endpoint::Search, t0).is_zero());
        assert_eq!(l.snapshot(Endpoint::Search, t0).shared_left, None);
        assert!(checks_available(&both(&l, t0)) > 0);

        // The site blocked us outside its rules: 28 requests per five minutes, all together.
        assert_eq!(l.caution(), (28, Duration::from_secs(300)));
        assert_eq!(l.snapshot(Endpoint::Fetch, t0).shared_left, Some(0));
        assert_eq!(checks_available(&both(&l, t0)), 0);
        assert!(!l.spare(Endpoint::Search, t0));
        // Until the first check leaves the window (counted 2 s longer).
        let wait = Duration::from_secs(300 + 2 - 130);
        assert_eq!(l.wait_time(Endpoint::Search, t0), wait);
        assert_eq!(l.wait_time(Endpoint::Fetch, t0), wait);
        let later = t0 + wait;
        assert!(l.wait_time(Endpoint::Search, later).is_zero());
        assert_eq!(l.snapshot(Endpoint::Search, later).shared_left, Some(2));
        assert_eq!(checks_available(&both(&l, later)), 1);

        // Blocked again all the same: the window grows, and stays there.
        assert_eq!(l.caution(), (28, Duration::from_secs(900)));
        assert_eq!(l.caution(), (28, Duration::from_secs(900)));
        assert_eq!(l.wait_time(Endpoint::Search, later), Duration::from_secs(600));
    }

    #[test]
    fn the_shared_limit_holds_a_request_back() {
        let l = RateLimiter::new();
        l.caution();
        let now = Instant::now();
        for i in 0..14 {
            let at = now - Duration::from_secs(10 * i + 20);
            l.with(Endpoint::Search, |p| p.sent.push_back(at));
            l.with(Endpoint::Fetch, |p| p.sent.push_back(at));
        }
        let err = l
            .acquire(Endpoint::Fetch, &AtomicBool::new(false), Duration::from_secs(20))
            .unwrap_err();
        assert!(matches!(err, MarketError::RateLimited { retry_after_secs } if retry_after_secs > 100));
    }

    #[test]
    fn parses_rule_triples() {
        assert_eq!(parse_triples("5:10:60, 15:60:300"), vec![(5, 10, 60), (15, 60, 300)]);
        assert_eq!(parse_triples("bad,1:2:3"), vec![(1, 2, 3)]);
    }

    #[test]
    fn keeps_one_request_of_headroom() {
        let l = RateLimiter::new();
        let t0 = Instant::now();
        // Search: our own 5 per 10 s → at most 4 back to back.
        for _ in 0..4 {
            assert!(l.wait_time(Endpoint::Search, t0).is_zero());
            l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        }
        let w = l.wait_time(Endpoint::Search, t0);
        // The 10 s window counted as 12 s.
        assert!(w > Duration::from_secs(11) && w <= Duration::from_secs(12), "{w:?}");
        // Fetch has its own budget.
        assert!(l.wait_time(Endpoint::Fetch, t0).is_zero());
    }

    #[test]
    fn floor_holds_when_the_server_allows_more() {
        let l = RateLimiter::new();
        l.update(
            Endpoint::Search,
            headers(&[("X-Rate-Limit-Rules", "Ip"), ("X-Rate-Limit-Ip", "30:60:600")]),
        );
        let t0 = Instant::now();
        // 4 per 10 s, 14 per minute, whatever the server announced.
        let mut sent = 0;
        for k in 0..60 {
            let t = t0 + Duration::from_secs(k);
            if l.wait_time(Endpoint::Search, t).is_zero() {
                l.with(Endpoint::Search, |p| p.sent.push_back(t));
                sent += 1;
            }
        }
        assert_eq!(sent, 14);
    }

    #[test]
    fn spare_search_only_with_half_the_budget_left() {
        let l = RateLimiter::new();
        let t0 = Instant::now();
        // One check: its first search, then a wider step still fits (2 of our 5 per 10 s).
        l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        assert!(l.spare(Endpoint::Search, t0));
        // The next item right away: 3 of 5 would be used, so it stays a single search.
        l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        assert!(!l.spare(Endpoint::Search, t0));
        assert!(l.spare(Endpoint::Search, t0 + Duration::from_secs(13)));
        l.penalise(Endpoint::Search, Some(60));
        assert!(!l.spare(Endpoint::Search, Instant::now()));
    }

    #[test]
    fn server_counters_and_restrictions_block() {
        let l = RateLimiter::new();
        // Someone else on this IP already used 4 of 5 searches in the 10 s window.
        l.update(
            Endpoint::Search,
            headers(&[
                ("X-Rate-Limit-Rules", "Ip"),
                ("X-Rate-Limit-Ip", "5:10:60,15:60:300"),
                ("X-Rate-Limit-Ip-State", "4:10:0,4:60:0"),
            ]),
        );
        let w = l.wait_time(Endpoint::Search, Instant::now());
        assert!(w > Duration::from_secs(8), "{w:?}");

        let l = RateLimiter::new();
        l.update(
            Endpoint::Fetch,
            headers(&[
                ("X-Rate-Limit-Rules", "Ip"),
                ("X-Rate-Limit-Ip", "12:4:10"),
                ("X-Rate-Limit-Ip-State", "13:4:10"),
            ]),
        );
        let w = l.wait_time(Endpoint::Fetch, Instant::now());
        assert!(w > Duration::from_secs(8), "{w:?}");
    }

    #[test]
    fn requests_from_elsewhere_count_against_the_budget() {
        let l = RateLimiter::new();
        let t0 = Instant::now();
        // We sent one search; the server counts three (a browser tab sent two).
        l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        l.update(
            Endpoint::Search,
            headers(&[
                ("X-Rate-Limit-Rules", "Ip"),
                ("X-Rate-Limit-Ip", "5:10:60,15:60:300"),
                ("X-Rate-Limit-Ip-State", "3:10:0,3:60:0"),
            ]),
        );
        let now = Instant::now();
        // 5 per 10 s minus one of headroom = 4; 3 used, so one more fits, not three.
        assert!(l.wait_time(Endpoint::Search, now).is_zero());
        l.with(Endpoint::Search, |p| p.sent.push_back(now));
        let w = l.wait_time(Endpoint::Search, now);
        assert!(w > Duration::from_secs(10), "{w:?}");
        // The next answer shows the browser stopped: nothing foreign any more.
        l.update(
            Endpoint::Search,
            headers(&[
                ("X-Rate-Limit-Rules", "Ip"),
                ("X-Rate-Limit-Ip", "5:10:60,15:60:300"),
                ("X-Rate-Limit-Ip-State", "2:10:0,2:60:0"),
            ]),
        );
        assert!(l.with(Endpoint::Search, |p| p.foreign.is_empty()));
    }

    #[test]
    fn snapshot_shows_each_window_once() {
        let l = RateLimiter::new();
        let t0 = Instant::now();
        l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        let s = l.snapshot(Endpoint::Search, t0);
        assert!(!s.from_server);
        let secs: Vec<u64> = s.windows.iter().map(|w| w.window.as_secs()).collect();
        assert_eq!(secs, vec![10, 60, 300, 21600]);
        assert_eq!((s.windows[0].used, s.windows[0].allowed, s.windows[0].max), (1, 4, 5));
        assert!(s.blocked_for.is_zero());
        l.penalise(Endpoint::Search, Some(60));
        assert!(l.snapshot(Endpoint::Search, Instant::now()).blocked_for > Duration::from_secs(50));
    }

    #[test]
    fn checks_available_follow_the_tightest_window() {
        let l = RateLimiter::new();
        let both = |l: &RateLimiter| {
            let now = Instant::now();
            [l.snapshot(Endpoint::Search, now), l.snapshot(Endpoint::Fetch, now)]
        };
        // Search allows 4 in 10 s (5 minus the spare one): the tightest window.
        assert_eq!(checks_available(&both(&l)), 4);
        let t0 = Instant::now();
        l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        l.with(Endpoint::Fetch, |p| p.sent.push_back(t0));
        assert_eq!(checks_available(&both(&l)), 3);
        l.penalise(Endpoint::Fetch, Some(60));
        assert_eq!(checks_available(&both(&l)), 0);
    }

    #[test]
    fn min_interval_spaces_requests() {
        let l = RateLimiter::new();
        l.set_min_interval(Endpoint::Search, Duration::from_secs(20));
        let t0 = Instant::now();
        l.with(Endpoint::Search, |p| p.sent.push_back(t0));
        let w = l.wait_time(Endpoint::Search, t0);
        assert!(w > Duration::from_secs(19), "{w:?}");
    }

    #[test]
    fn too_long_wait_is_reported_not_slept() {
        let l = RateLimiter::new();
        let secs = l.penalise(Endpoint::Search, Some(120));
        assert_eq!(secs, 120);
        let err = l
            .acquire(Endpoint::Search, &AtomicBool::new(false), Duration::from_secs(5))
            .unwrap_err();
        assert!(matches!(err, MarketError::RateLimited { retry_after_secs } if retry_after_secs >= 100));
    }

    #[test]
    fn random_spacing_applies_across_endpoints() {
        let l = RateLimiter::new();
        l.set_random_spacing(Duration::from_secs(10), Duration::from_secs(30));
        let cancel = AtomicBool::new(false);
        l.acquire(Endpoint::Search, &cancel, Duration::from_secs(1)).unwrap();
        // The next request, even to the other endpoint, has to wait 10..=30 s.
        let err = l.acquire(Endpoint::Fetch, &cancel, Duration::from_secs(1)).unwrap_err();
        let MarketError::RateLimited { retry_after_secs } = err else {
            panic!("{err:?}");
        };
        assert!((9..=30).contains(&retry_after_secs), "{retry_after_secs}");
        l.skip_gap();
        l.acquire(Endpoint::Fetch, &cancel, Duration::from_secs(1)).unwrap();
        assert!(l.acquire(Endpoint::Fetch, &cancel, Duration::from_secs(1)).is_err());
        let mut sp = Spacing {
            min: Duration::from_secs(10),
            max: Duration::from_secs(30),
            ..Spacing::default()
        };
        let gaps: Vec<Duration> = (0..200).map(|_| sp.next_gap()).collect();
        assert!(gaps.iter().all(|g| (10.0..=30.0).contains(&g.as_secs_f64())));
        assert!(gaps.iter().any(|g| g.as_secs_f64() < 15.0) && gaps.iter().any(|g| g.as_secs_f64() > 25.0));
    }
}
