// free signals: https://194-242-56-10.sslip.io/m/gh
//! State shared between the hub window and the overlay viewport.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use egui::{Pos2, Vec2};
use valtrix_core::config::AppConfig;
use valtrix_poe_data::Rarity;
use valtrix_pricecheck::session::PriceCheckSession;
use valtrix_pricecheck::valuation::Confidence;

pub type SharedRef = Arc<Mutex<Shared>>;

pub fn lock(s: &SharedRef) -> MutexGuard<'_, Shared> {
    // A panic while holding the lock must not take the whole UI down.
    s.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    pub name: String,
    pub base: Option<String>,
    pub rarity: Option<Rarity>,
    pub estimate_ex: Option<f64>,
    pub confidence: Option<Confidence>,
    pub time: SystemTime,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct OverlayState {
    pub open: bool,
    pub pinned: bool,
    /// Top-left in logical points.
    pub pos: Pos2,
    pub size: Vec2,
    /// Message shown when the last capture did not produce an item.
    pub error: Option<String>,
    /// When the overlay was last opened (drives the fade-in).
    pub shown_at: std::time::Instant,
    /// Work area (screen minus taskbar, logical points) of the monitor the overlay opened on.
    pub work: Option<egui::Rect>,
    /// The tallest card seen of each kind ([`Shared::card_kind`]): a new card opens where
    /// that height fits, so it grows downwards only and its top edge never moves.
    pub heights: Vec<((valtrix_core::config::OverlayStyle, u8), f32)>,
    /// Opened by a hotkey whose modifiers are still held: when it was pressed and its
    /// modifiers (Ctrl, Alt, Shift). The overlay closes when they are let go.
    pub peek: Option<(std::time::Instant, [bool; 3])>,
    /// Mouse button state seen on the previous overlay frame (click-outside detection).
    pub mouse_was_down: bool,
    /// A newly created overlay window is drawn off-screen first (`Some(frames drawn)`):
    /// until its first frame is painted Windows shows it as a blank white rectangle.
    pub staged: Option<u8>,
    /// Esc is taken from the game right now (set by the hub, see `sync_escape`).
    pub esc_taken: bool,
    /// Currency picked on the card for this item (`None`: as in the settings).
    pub currency: Option<valtrix_pricecheck::currency::Currency>,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            open: false,
            pinned: false,
            pos: Pos2::new(80.0, 80.0),
            size: Vec2::new(420.0, 360.0),
            error: None,
            shown_at: std::time::Instant::now(),
            work: None,
            heights: Vec::new(),
            peek: None,
            mouse_was_down: false,
            staged: None,
            esc_taken: false,
            currency: None,
        }
    }
}

pub struct Shared {
    pub session: PriceCheckSession,
    /// Official trade source shared by all checks (rate limiter + cache live here).
    trade: Arc<valtrix_pricecheck::trade::TradeMarket>,
    pub overlay: OverlayState,
    pub history: Vec<HistoryEntry>,
    pub config: AppConfig,
    pub hotkey_label: String,
    pub last_text: Option<String>,
    /// Global roll multiplier slider in the filter editor (1.0 = item's own rolls).
    pub roll_multiplier: f64,
    last_recorded: Option<SystemTime>,
    /// Path of Building engine: what the checked item changes in the saved build.
    pub engine: Arc<crate::engine::EngineService>,
    /// poe.ninja exchange rates: the price of currency and other exchange items.
    pub economy: Arc<valtrix_economy::EconomyService>,
    /// The saved build (Path of Building XML) at the time of the check.
    pub my_build: Option<Arc<str>>,
    /// Check whose search was opened in the browser after hitting the trade limit.
    limit_opened: Option<u64>,
    /// The crafting assistant's item: the overlay shows it instead of a price check.
    pub craft_peek: Option<valtrix_craft::CraftItem>,
    /// The checked item can be opened in the crafting assistant.
    pub craftable: bool,
    /// Item text the overlay asks the hub to open in the crafting assistant.
    pub craft_request: Option<String>,
    /// The overlay asks the hub to open the Price Checker settings.
    pub settings_request: bool,
    /// The overlay shows the settings' example: a demo item on demo data, never recorded,
    /// and open until it is closed on purpose.
    pub preview: bool,
}

impl Shared {
    pub fn new(
        config: AppConfig,
        trade: Arc<valtrix_pricecheck::trade::TradeMarket>,
        engine: Arc<crate::engine::EngineService>,
        economy: Arc<valtrix_economy::EconomyService>,
    ) -> Self {
        let mut session = PriceCheckSession::default();
        session.trade = Some(trade.clone());
        apply_config(&mut session, &trade, &config, false);
        Self {
            trade,
            hotkey_label: config.hotkeys.price_check.clone(),
            session,
            overlay: OverlayState::default(),
            history: Vec::new(),
            config,
            last_text: None,
            roll_multiplier: 1.0,
            last_recorded: None,
            engine,
            economy,
            my_build: None,
            limit_opened: None,
            craft_peek: None,
            craftable: false,
            craft_request: None,
            settings_request: false,
            preview: false,
        }
    }

    pub fn set_config(&mut self, config: AppConfig) {
        if self.config.overlay != config.overlay {
            // Another look, width or scale: the heights seen do not hold.
            self.overlay.heights.clear();
        }
        apply_config(&mut self.session, &self.trade, &config, self.preview);
        self.config = config;
    }

    /// Starts or ends the settings' example. While it is on every search runs on demo data.
    pub fn set_preview(&mut self, on: bool) {
        self.preview = on;
        apply_config(&mut self.session, &self.trade, &self.config, on);
    }

    /// What the overlay shows, for the height it is expected to have: the look and the
    /// card (0 a checked item, 1 the crafting assistant's, 2 an exchange item, 3 a message).
    pub fn card_kind(&self) -> (valtrix_core::config::OverlayStyle, u8) {
        use valtrix_pricecheck::session::Phase;
        let kind = if self.overlay.error.is_some() {
            3
        } else if self.craft_peek.is_some() {
            1
        } else if self.session.phase == Phase::Unsupported {
            2
        } else {
            0
        };
        (self.config.overlay.style, kind)
    }

    /// How tall the card about to open gets: the tallest one of its kind so far, or a
    /// guess before the first.
    pub fn expected_height(&self) -> f32 {
        use valtrix_core::config::OverlayStyle;
        let key = self.card_kind();
        if let Some((_, h)) = self.overlay.heights.iter().find(|(k, _)| *k == key) {
            return *h;
        }
        match key {
            (_, 3) => 160.0,
            (_, 1) => 620.0,
            (_, 2) => 460.0,
            (OverlayStyle::Detailed, _) => 4000.0, // taller than most screens
            (OverlayStyle::Compact, _) => 700.0,
            (OverlayStyle::Minimal, _) => 900.0,
            (OverlayStyle::Game, _) => 1000.0,
        }
    }

    /// Remembers the height of the card shown now.
    pub fn record_height(&mut self, h: f32) {
        let key = self.card_kind();
        match self.overlay.heights.iter_mut().find(|(k, _)| *k == key) {
            Some((_, seen)) => *seen = seen.max(h),
            None => self.overlay.heights.push((key, h)),
        }
    }

    /// Drains worker results and records finished checks in the history.
    pub fn poll(&mut self) {
        self.session.poll();
        // Not an exchange item after all: the trade site's listings then.
        if self.session.phase == valtrix_pricecheck::session::Phase::Unsupported
            && matches!(crate::card::exchange::quote(self), crate::card::exchange::Quote::None)
        {
            self.session.search_anyway();
        }
        self.open_when_limited();
        let Some(time) = self.session.result_time else {
            return;
        };
        if self.last_recorded == Some(time) {
            return;
        }
        self.last_recorded = Some(time);
        if self.preview {
            return;
        }
        let (Some(item), Some(text)) = (&self.session.item, &self.last_text) else {
            return;
        };
        let result = self.session.result.as_ref();
        let entry = HistoryEntry {
            name: item.display_name().to_owned(),
            base: item.base_type.clone().filter(|b| Some(b) != item.name.as_ref()),
            rarity: item.rarity.clone(),
            estimate_ex: result.and_then(|r| r.estimate.map(|e| e.mid_ex)),
            confidence: result.map(|r| r.confidence),
            time,
            text: text.clone(),
        };
        self.history.retain(|h| h.text != entry.text);
        self.history.insert(0, entry);
        self.history.truncate(30);
    }
}

impl Shared {
    /// How full the trade API's search and fetch limits are right now.
    pub fn trade_limits(&self) -> [valtrix_pricecheck::ratelimit::LimitState; 2] {
        self.trade.limits()
    }

    /// With "open the trade site when limited" on: a check stopped by the trade API's
    /// limit opens its search in the browser once (no request from the app).
    fn open_when_limited(&mut self) {
        use valtrix_pricecheck::market::MarketError;
        use valtrix_pricecheck::session::Phase;
        let generation = self.session.generation();
        if !self.config.price_check.open_trade_when_limited
            || self.limit_opened == Some(generation)
            || !matches!(self.session.phase, Phase::Failed(_))
            || !matches!(self.session.last_error, Some(MarketError::RateLimited { .. }))
        {
            return;
        }
        self.limit_opened = Some(generation);
        let (Some(item), Some(filters)) = (&self.session.item, &self.session.filters) else {
            return;
        };
        let lang = crate::i18n::data_lang(self.config.general.language);
        let link = valtrix_pricecheck::trade_url::build(filters, item, lang, &self.config.price_check.league);
        tracing::info!("trade limit reached: opening the search on the trade site");
        if let Err(e) = open::that(&link.url) {
            tracing::warn!("opening trade link failed: {e}");
        }
    }
}

fn apply_config(
    session: &mut PriceCheckSession,
    trade: &valtrix_pricecheck::trade::TradeMarket,
    c: &AppConfig,
    preview: bool,
) {
    session.source_mode = if c.price_check.demo_mode || preview {
        valtrix_pricecheck::session::SourceMode::Demo
    } else {
        valtrix_pricecheck::session::SourceMode::Trade
    };
    trade.set_league(&c.price_check.league);
    session.defaults.damage_defence_pct = c.price_check.damage_defence_pct;
    session.defaults.core_stat_pct = c.price_check.core_stat_pct;
    session.defaults.max_age_days = c.price_check.max_listing_age_days;
    session.defaults.ticks = match c.price_check.default_ticks {
        valtrix_core::config::DefaultTicks::KeyMods => valtrix_pricecheck::filters::DefaultTicks::KeyMods,
        valtrix_core::config::DefaultTicks::Totals => valtrix_pricecheck::filters::DefaultTicks::Totals,
        valtrix_core::config::DefaultTicks::All => valtrix_pricecheck::filters::DefaultTicks::All,
    };
    session.config.max_steps = match c.network.mode {
        valtrix_core::config::NetworkMode::Economy => 2,
        valtrix_core::config::NetworkMode::Standard => 3,
    };
    session.config.listings_per_step = match c.network.mode {
        valtrix_core::config::NetworkMode::Economy => 10,
        valtrix_core::config::NetworkMode::Standard => 20,
    };
}
