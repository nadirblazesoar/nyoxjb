// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Price check session: owns the parsed item, editable filters and the latest result,
//! and runs valuations on a worker thread (never on the UI thread).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use valtrix_poe_data::{ItemData, ParseError, ParseWarning, parse_item};

use crate::demo::DemoMarket;
use crate::filters::{FilterDefaults, SearchFilters};
use crate::market::{MarketError, MarketSource};
use crate::valuation::{Progress, StepKind, ValuationConfig, ValuationResult, ladder_len, load_more, run_valuation};

#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    Idle,
    Searching {
        step: usize,
        kind: StepKind,
    },
    Ready,
    /// Item class has no valuation logic yet (gems, currency, ...): no price is shown.
    Unsupported,
    Failed(String),
}

/// Items priced by the Currency Exchange rate first (currency, lineage gems): no
/// listings are searched for them, unless the exchange does not know the item
/// ([`PriceCheckSession::search_anyway`]). A skill gem is searched by its name, level
/// and sockets like any other item.
pub fn is_unsupported_for_valuation(item: &ItemData) -> bool {
    use valtrix_poe_data::Rarity;
    match item.rarity {
        Some(Rarity::Gem) => is_lineage_gem(item),
        Some(Rarity::Currency) | Some(Rarity::Other(_)) | None => true,
        _ => false,
    }
}

/// A lineage support gem (traded on the Currency Exchange): "Lineage" among the tags, the
/// first line under the gem's name.
fn is_lineage_gem(item: &ItemData) -> bool {
    item.properties
        .first()
        .is_some_and(|p| p.value.is_none() && p.name.split(',').any(|tag| tag.trim() == "Lineage"))
}

enum WorkerMsg {
    Progress(u64, Progress),
    Done(u64, Box<Result<ValuationResult, MarketError>>),
    /// Answer to [`PriceCheckSession::load_more`].
    More(u64, Box<Result<ValuationResult, MarketError>>),
}

/// Which market source new checks use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceMode {
    Demo,
    /// Official trade site; needs [`PriceCheckSession::trade`] to be set.
    Trade,
}

pub struct PriceCheckSession {
    pub item: Option<ItemData>,
    pub warnings: Vec<ParseWarning>,
    /// Filters exactly as generated from the item (for reset / "modified" detection).
    pub original_filters: Option<SearchFilters>,
    pub filters: Option<SearchFilters>,
    /// Filters used for the currently displayed result.
    pub result_filters: Option<SearchFilters>,
    pub result: Option<ValuationResult>,
    /// Listings found so far by the running check (no estimate yet): shown while the
    /// remaining ladder steps run.
    pub partial: Option<ValuationResult>,
    pub result_time: Option<SystemTime>,
    pub phase: Phase,
    /// The error behind `Phase::Failed`, for localized messages.
    pub last_error: Option<MarketError>,
    /// When the check failed: the countdown of a rate-limit wait starts here.
    failed_at: Option<Instant>,
    pub source_mode: SourceMode,
    pub defaults: FilterDefaults,
    pub config: ValuationConfig,
    /// Shared official-trade source (one instance: its rate limiter and cache must
    /// outlive single checks).
    pub trade: Option<Arc<dyn MarketSource>>,
    /// More listings of the displayed result are being fetched.
    pub more_loading: bool,
    /// Why the last "more listings" fetch failed.
    pub more_error: Option<MarketError>,
    /// Clipboard text of the current check (a repeat press on the same item while
    /// it is still being checked does not start a second one).
    checked_text: Option<String>,
    /// The user asked for the wider searches (relaxed tiers, whole item class) for
    /// this item; until then a check is a single search.
    pub widened: bool,
    source: Option<Arc<dyn MarketSource>>,
    generation: u64,
    cancel: Arc<AtomicBool>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for PriceCheckSession {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            item: None,
            warnings: Vec::new(),
            original_filters: None,
            filters: None,
            result_filters: None,
            result: None,
            partial: None,
            result_time: None,
            phase: Phase::Idle,
            last_error: None,
            failed_at: None,
            source_mode: SourceMode::Demo,
            defaults: FilterDefaults::default(),
            config: ValuationConfig::default(),
            trade: None,
            more_loading: false,
            more_error: None,
            checked_text: None,
            widened: false,
            source: None,
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            tx,
            rx,
            wake: None,
        }
    }
}

impl PriceCheckSession {
    /// Callback used by the worker to wake the UI (e.g. `egui::Context::request_repaint`).
    pub fn set_waker(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        self.wake = Some(wake);
    }

    /// Parses clipboard text and immediately starts a valuation.
    pub fn check_text(&mut self, text: &str) -> Result<(), ParseError> {
        if self.checked_text.as_deref() == Some(text) && matches!(self.phase, Phase::Searching { .. }) {
            tracing::info!("price check: same item again while it is being checked, not searching twice");
            return Ok(());
        }
        let parsed = parse_item(text)?;
        self.checked_text = Some(text.to_owned());
        let filters = SearchFilters::from_item(&parsed.item, &self.defaults);
        self.source = Some(match (self.source_mode, &self.trade) {
            (SourceMode::Trade, Some(trade)) => trade.clone(),
            _ => Arc::new(DemoMarket::for_item(&parsed.item)),
        });
        self.item = Some(parsed.item);
        self.warnings = parsed.warnings;
        self.original_filters = Some(filters.clone());
        self.filters = Some(filters);
        self.result = None;
        self.result_filters = None;
        self.result_time = None;
        self.widened = false;
        if self.item.as_ref().is_some_and(is_unsupported_for_valuation) {
            self.phase = Phase::Unsupported;
        } else {
            self.search();
        }
        Ok(())
    }

    /// (Re)runs the valuation with the current filters, cancelling any running one.
    pub fn search(&mut self) {
        let (Some(filters), Some(source)) = (self.filters.clone(), self.source.clone()) else {
            return;
        };
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::new(AtomicBool::new(false));
        self.generation += 1;
        let generation = self.generation;
        let cancel = self.cancel.clone();
        let tx = self.tx.clone();
        let wake = self.wake.clone();
        let mut cfg = self.config;
        if self.widened {
            cfg.save_budget = false;
        } else {
            cfg.max_steps = 1;
        }
        self.phase = Phase::Searching {
            step: 0,
            kind: StepKind::Exact,
        };
        self.partial = None;
        self.more_loading = false;
        self.more_error = None;

        let spawned = std::thread::Builder::new().name("valuation".into()).spawn(move || {
            let notify = |msg: WorkerMsg| {
                let _ = tx.send(msg);
                if let Some(w) = &wake {
                    w();
                }
            };
            let result = run_valuation(source.as_ref(), &filters, &cfg, &cancel, |p| {
                notify(WorkerMsg::Progress(generation, p));
            });
            notify(WorkerMsg::Done(generation, Box::new(result)));
        });
        if let Err(e) = spawned {
            tracing::error!("failed to spawn valuation worker: {e}");
            self.phase = Phase::Failed(e.to_string());
        }
    }

    /// An item the Currency Exchange has no price for is searched on the trade site by
    /// its name (a trial key, a fragment not on the exchange). One search, as any check.
    pub fn search_anyway(&mut self) {
        if self.phase == Phase::Unsupported {
            self.search();
        }
    }

    /// How many searches the current check makes at most: one, or the whole ladder
    /// once the user asked for the wider searches.
    pub fn planned_steps(&self) -> usize {
        if !self.widened {
            return 1;
        }
        self.filters
            .as_ref()
            .map_or(1, |f| ladder_len(f, self.config.max_steps))
            .max(1)
    }

    /// A check stopped by the trade site's request limit: how long until another one
    /// may be sent (zero once the wait is over). `None` for every other state.
    pub fn limit_wait(&self) -> Option<Duration> {
        if !matches!(self.phase, Phase::Failed(_)) {
            return None;
        }
        match (&self.last_error, self.failed_at) {
            (Some(MarketError::RateLimited { retry_after_secs }), Some(at)) => {
                Some(Duration::from_secs(*retry_after_secs).saturating_sub(at.elapsed()))
            }
            _ => None,
        }
    }

    /// How many more searches [`widen`](Self::widen) would make (0 = nothing to
    /// widen: still checking, already wide, or no wider steps for these filters).
    pub fn wider_searches(&self) -> usize {
        if self.widened || self.phase != Phase::Ready {
            return 0;
        }
        self.filters
            .as_ref()
            .map_or(0, |f| ladder_len(f, self.config.max_steps).saturating_sub(1))
    }

    /// Re-runs the check with the wider searches (the first one comes from the
    /// source's cache).
    pub fn widen(&mut self) {
        self.widened = true;
        self.search();
    }

    /// Fetches the next listings of the displayed result (one request, no new search)
    /// and re-scores it. Does nothing while a check or another fetch runs.
    pub fn load_more(&mut self) {
        if self.more_loading || self.phase != Phase::Ready {
            return;
        }
        let (Some(prev), Some(filters), Some(source)) =
            (self.result.clone(), self.result_filters.clone(), self.source.clone())
        else {
            return;
        };
        if prev.more.is_empty() {
            return;
        }
        let generation = self.generation;
        let cancel = self.cancel.clone();
        let tx = self.tx.clone();
        let wake = self.wake.clone();
        let cfg = self.config;
        self.more_loading = true;
        self.more_error = None;
        let spawned = std::thread::Builder::new().name("more-listings".into()).spawn(move || {
            let result = load_more(source.as_ref(), &filters, &cfg, &prev, &cancel);
            let _ = tx.send(WorkerMsg::More(generation, Box::new(result)));
            if let Some(w) = &wake {
                w();
            }
        });
        if let Err(e) = spawned {
            tracing::error!("failed to spawn listings worker: {e}");
            self.more_loading = false;
        }
    }

    pub fn reset_filters(&mut self) {
        self.filters = self.original_filters.clone();
    }

    /// The bounds of the item's first search, lowered to `factor` (1.0: as they were).
    pub fn scale_bounds(&mut self, factor: f64) {
        if let (Some(f), Some(original)) = (self.filters.as_mut(), self.original_filters.as_ref()) {
            f.scale_bounds(original, factor);
        }
    }

    /// True when filters differ from the ones used for the displayed result.
    pub fn filters_dirty(&self) -> bool {
        self.result_filters.is_some() && self.filters != self.result_filters
    }

    pub fn filters_modified(&self) -> bool {
        self.filters != self.original_filters
    }

    /// Changes with every check started (new item or re-search).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The listings to show: the running check's partial ones while it searches,
    /// otherwise the last result's.
    pub fn listings_view(&self) -> Option<&ValuationResult> {
        match (&self.phase, &self.partial) {
            (Phase::Searching { .. }, Some(p)) => Some(p),
            _ => self.result.as_ref(),
        }
    }

    pub fn is_demo(&self) -> bool {
        self.source.as_ref().is_some_and(|s| s.is_demo())
    }

    pub fn clear(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.generation += 1;
        *self = Self {
            wake: self.wake.take(),
            source_mode: self.source_mode,
            trade: self.trade.take(),
            defaults: self.defaults,
            config: self.config,
            ..Self::default()
        };
    }

    /// Drains worker messages; call once per UI frame.
    pub fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                WorkerMsg::Progress(g, Progress::StepStarted { index, kind }) if g == self.generation => {
                    self.phase = Phase::Searching { step: index, kind };
                }
                WorkerMsg::Progress(g, Progress::Partial(mut r)) if g == self.generation => {
                    // The price comes with the final result; the partial one only lists.
                    r.estimate = None;
                    self.partial = Some(*r);
                }
                WorkerMsg::Done(g, res) if g == self.generation => match *res {
                    Ok(r) => {
                        self.partial = None;
                        self.result = Some(r);
                        self.result_filters = self.filters.clone();
                        self.result_time = Some(SystemTime::now());
                        self.phase = Phase::Ready;
                    }
                    Err(MarketError::Cancelled) => {}
                    Err(e) => {
                        self.partial = None;
                        tracing::warn!("price check failed: {e}");
                        self.phase = Phase::Failed(e.to_string());
                        self.last_error = Some(e);
                        self.failed_at = Some(Instant::now());
                    }
                },
                // Not a new check: `result_time` stays, so history records it once.
                WorkerMsg::More(g, res) if g == self.generation => {
                    self.more_loading = false;
                    match *res {
                        Ok(r) => self.result = Some(r),
                        Err(MarketError::Cancelled) => {}
                        Err(e) => {
                            tracing::warn!("more listings failed: {e}");
                            self.more_error = Some(e);
                        }
                    }
                }
                _ => {} // stale message from a cancelled run
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::currency::{Currency, Price, Rates};
    use crate::market::{Listing, MoreListings, SearchQuery, SearchResponse};

    fn text(name: &str) -> String {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(path).unwrap()
    }

    fn listing(id: &str) -> Listing {
        Listing {
            id: id.into(),
            seller: format!("seller {id}"),
            price: Price {
                amount: 10.0,
                currency: Currency::Exalted,
            },
            indexed_hours_ago: 1.0,
            online: true,
            base_type: String::new(),
            item_level: None,
            quality: 0,
            frame_type: None,
            stats: Vec::new(),
        }
    }

    /// A source whose searches wait until `open` (or until cancelled); counts calls.
    #[derive(Default)]
    struct Gate {
        open: AtomicBool,
        searches: AtomicUsize,
        cancelled: AtomicUsize,
        fetches: AtomicUsize,
    }

    impl MarketSource for Gate {
        fn name(&self) -> &str {
            "gate"
        }
        fn is_demo(&self) -> bool {
            false
        }
        fn rates(&self) -> Result<Rates, MarketError> {
            Ok(Rates::DEMO)
        }
        fn spare_search(&self) -> bool {
            false // one search per check
        }
        fn search(&self, _: &SearchQuery, cancel: &AtomicBool) -> Result<SearchResponse, MarketError> {
            self.searches.fetch_add(1, Ordering::SeqCst);
            while !self.open.load(Ordering::SeqCst) {
                if cancel.load(Ordering::SeqCst) {
                    self.cancelled.fetch_add(1, Ordering::SeqCst);
                    return Err(MarketError::Cancelled);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Ok(SearchResponse {
                total: 15,
                listings: (0..10).map(|i| listing(&format!("a{i}"))).collect(),
                web_url: None,
                more: Some(MoreListings {
                    query_id: "q".into(),
                    ids: (0..5).map(|i| format!("b{i}")).collect(),
                }),
            })
        }
        fn fetch_more(
            &self,
            _: &SearchQuery,
            more: &MoreListings,
            _: &AtomicBool,
        ) -> Result<(Vec<Listing>, Option<MoreListings>), MarketError> {
            self.fetches.fetch_add(1, Ordering::SeqCst);
            Ok((more.ids.iter().map(|id| listing(id)).collect(), None))
        }
    }

    fn session(gate: &Arc<Gate>) -> PriceCheckSession {
        let mut s = PriceCheckSession {
            source_mode: SourceMode::Trade,
            ..PriceCheckSession::default()
        };
        s.trade = Some(gate.clone());
        s
    }

    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn gems_are_searched_and_currency_waits_for_the_exchange() {
        let gate = Arc::new(Gate::default());
        gate.open.store(true, Ordering::SeqCst);
        let mut s = session(&gate);
        s.check_text(&text("MetaSkillGem")).unwrap();
        assert!(matches!(s.phase, Phase::Searching { .. }));
        let lineage = "Item Class: Support Gems\nRarity: Gem\nAtziri's Allure\n--------\nSupport, Lineage\n";
        s.check_text(lineage).unwrap();
        assert_eq!(s.phase, Phase::Unsupported);
        s.check_text(&text("UncutSkillGem")).unwrap();
        assert_eq!(s.phase, Phase::Unsupported);
        // The exchange does not know it: listings then.
        s.search_anyway();
        wait("the result", || {
            s.poll();
            s.phase == Phase::Ready
        });
    }

    #[test]
    fn same_item_while_checking_is_not_searched_twice() {
        let gate = Arc::new(Gate::default());
        let mut s = session(&gate);
        let t = text("RareItem");
        s.check_text(&t).unwrap();
        wait("the search", || gate.searches.load(Ordering::SeqCst) == 1);
        s.check_text(&t).unwrap();
        gate.open.store(true, Ordering::SeqCst);
        wait("the result", || {
            s.poll();
            s.phase == Phase::Ready
        });
        assert_eq!(gate.searches.load(Ordering::SeqCst), 1);
        assert_eq!(gate.cancelled.load(Ordering::SeqCst), 0);
        // Once finished, the same item can be checked again.
        s.check_text(&t).unwrap();
        wait("the second search", || gate.searches.load(Ordering::SeqCst) == 2);
    }

    #[test]
    fn a_new_item_cancels_the_stale_check() {
        let gate = Arc::new(Gate::default());
        let mut s = session(&gate);
        s.check_text(&text("RareItem")).unwrap();
        wait("the first search", || gate.searches.load(Ordering::SeqCst) == 1);
        s.check_text(&text("WandRareItem")).unwrap();
        wait("the stale search to stop", || {
            gate.cancelled.load(Ordering::SeqCst) == 1
        });
        wait("the second search", || gate.searches.load(Ordering::SeqCst) == 2);
        gate.open.store(true, Ordering::SeqCst);
        wait("the result", || {
            s.poll();
            s.phase == Phase::Ready
        });
        assert!(s.item.as_ref().unwrap().display_name() != "", "item kept");
        assert_eq!(s.result_filters, s.filters);
        assert_eq!(gate.cancelled.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn more_listings_extend_the_result_without_a_new_check() {
        let gate = Arc::new(Gate::default());
        gate.open.store(true, Ordering::SeqCst);
        let mut s = session(&gate);
        s.check_text(&text("RareItem")).unwrap();
        wait("the result", || {
            s.poll();
            s.phase == Phase::Ready
        });
        let first = s.result.clone().unwrap();
        assert_eq!(first.listings.len(), 10);
        assert_eq!(first.more_count(), 5);
        let time = s.result_time;
        s.load_more();
        assert!(s.more_loading);
        s.load_more(); // ignored while loading
        wait("more listings", || {
            s.poll();
            !s.more_loading
        });
        let r = s.result.as_ref().unwrap();
        assert_eq!(r.listings.len(), 15);
        assert_eq!(r.more_count(), 0);
        assert_eq!(r.steps[0].fetched, 15);
        assert_eq!(gate.fetches.load(Ordering::SeqCst), 1);
        assert_eq!(gate.searches.load(Ordering::SeqCst), 1);
        assert_eq!(s.result_time, time, "not recorded as a new check");
    }

    #[test]
    fn one_search_until_widened() {
        let gate = Arc::new(Gate::default());
        gate.open.store(true, Ordering::SeqCst);
        let mut s = session(&gate);
        s.check_text(&text("RareItem")).unwrap();
        wait("the result", || {
            s.poll();
            s.phase == Phase::Ready
        });
        assert_eq!(gate.searches.load(Ordering::SeqCst), 1);
        let wider = s.wider_searches();
        assert!(wider > 0);
        s.widen();
        wait("the wider result", || {
            s.poll();
            s.phase == Phase::Ready
        });
        // The source says its budget is busy, but the user asked: every step runs.
        assert_eq!(gate.searches.load(Ordering::SeqCst), 1 + 1 + wider);
        assert_eq!(s.wider_searches(), 0);
        // A new item starts narrow again.
        s.check_text(&text("WandRareItem")).unwrap();
        assert!(!s.widened);
    }
}
