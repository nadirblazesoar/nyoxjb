// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Application shell: hub window, navigation, hotkey → capture → check pipeline.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use egui::{
    Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke, Ui, ViewportCommand,
    ViewportId, pos2, vec2,
};
use valtrix_core::config::{AppConfig, CopyMode, Language, OverlayAnchor};
use valtrix_core::feature::{FEATURES, FeatureId, FeatureStatus};
use valtrix_core::paths::AppPaths;
use valtrix_platform::capture::{CaptureError, CaptureOutcome, CopyKeys, capture_item_text};
use valtrix_platform::hotkey::HotkeyService;
use valtrix_poe_data::ParseError;

use crate::demo_items;
use crate::i18n::{Tr, fmt1, tr};
use crate::overlay::{self, overlay_id};
use crate::pages::settings::{HotkeySlot, SettingsTab};
use crate::shared::{Shared, SharedRef, lock};
use crate::theme::{self, *};
use crate::widgets::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    PriceCheck,
    Economy,
    Build,
    Craft,
    Mechanics,
    Planned(FeatureId),
    Settings,
    Logs,
    About,
}

pub struct Toast {
    pub text: String,
    pub color: Color32,
    pub until: Instant,
}

/// What a captured item is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureFor {
    PriceCheck,
    /// The crafting assistant over the game.
    Craft,
}

type CaptureMsg = (CaptureFor, Result<CaptureOutcome, CaptureError>, Option<(i32, i32)>);

pub struct ValtrixApp {
    pub(crate) shared: SharedRef,
    pub(crate) paths: AppPaths,
    pub(crate) page: Page,
    /// Working copy of the settings edited by the settings page.
    pub(crate) cfg: AppConfig,
    pub(crate) cfg_changed_at: Option<Instant>,
    pub(crate) hotkeys: Option<HotkeyService>,
    /// What `sync_escape` asked for last (kept when Windows refused it, not to ask again).
    esc_wanted: bool,
    /// The crafting assistant hotkey as it is registered now: on / off and the combination.
    craft_hotkey: Option<(bool, String)>,
    /// Whether the price check hotkey was last asked to be on ([`Self::sync_price_check`]).
    price_check_on: bool,
    pub(crate) hotkey_error: Option<String>,
    pub(crate) capturing_hotkey: bool,
    /// The league picker shows a free-text field.
    pub(crate) league_custom: bool,
    /// Price Checker page shows its settings sub-tab instead of the overview.
    pub(crate) pc_settings: bool,
    /// Open tab of the Settings page.
    pub(crate) settings_tab: SettingsTab,
    /// The hotkey being recorded on the Settings page's list.
    pub(crate) recording: Option<HotkeySlot>,
    pub(crate) demo_items: Vec<&'static str>,
    pub(crate) logs_text: Option<String>,
    pub(crate) toasts: Vec<Toast>,
    pub(crate) economy: crate::pages::economy::EconomyPage,
    pub(crate) build: crate::pages::build::BuildPage,
    pub(crate) craft: crate::pages::craft::CraftPage,
    pub(crate) dashboard: crate::pages::dashboard::DashboardPage,
    pub(crate) expedition: crate::pages::expedition::ExpeditionPage,
    /// Prices of the Expedition rewards over the game.
    pub(crate) runes: crate::rune_overlay::RuneOverlay,
    /// Self-update from GitHub Releases (Settings → Updates).
    pub(crate) updates: crate::pages::updates::UpdatesUi,
    applied_scale: f32,
    applied_palette: theme::Palette,
    hotkey_rx: Receiver<u32>,
    capture_tx: Sender<CaptureMsg>,
    capture_rx: Receiver<CaptureMsg>,
    capture_busy: bool,
    last_press: Option<Instant>,
    overlay_was_open: bool,
    devshot: Option<crate::devshot::DevShot>,
    #[cfg(windows)]
    tray: Option<crate::tray::Tray>,
    /// Language the tray menu was labelled in.
    #[cfg(windows)]
    tray_lang: Language,
    /// "Quit" was chosen: the next close request really exits.
    quitting: bool,
    /// Another launch asked this instance to show its window.
    show_requested: Arc<std::sync::atomic::AtomicBool>,
}

impl ValtrixApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: AppPaths, mut config: AppConfig) -> Self {
        repair_shortcuts(&mut config);
        let ctx = cc.egui_ctx.clone();
        let palette = theme::Palette::from_config(&config.appearance);
        theme::apply(&ctx, config.overlay.scale, palette);

        // poe.ninja service: Economy page data and the price checker's currency rates.
        let economy = crate::pages::economy::EconomyPage::new(&ctx, &paths, &config);
        // The embedded Path of Building engine (Build page, Price Checker, Crafting).
        let engine = crate::engine::EngineService::new(&ctx, config.build.keep_engine);
        // poe.ninja character profiles (Build page), only on user action.
        let build = crate::pages::build::BuildPage::new(&ctx, &paths, &config, engine.clone());
        if config.build.keep_engine {
            // The Price Checker compares items with the saved build.
            build.service().load_last();
        }
        // Crafting simulator (offline data; currency costs from the Economy prices).
        let mut craft = crate::pages::craft::CraftPage::new(&ctx, economy.service(), engine.clone(), build.service());
        // Start page: summaries of the other modules, play statistics from Client.txt (opt-in).
        let dashboard = crate::pages::dashboard::DashboardPage::new(&ctx, &paths, economy.service(), build.service());
        let expedition = crate::pages::expedition::ExpeditionPage::default();
        // Expedition reward prices: nothing happens until the hotkey is pressed or the
        // automatic prices are turned on.
        let runes = crate::rune_overlay::RuneOverlay::new(economy.service());
        // GitHub Releases: a daily check (if enabled), installs only on a click.
        let updates = crate::pages::updates::UpdatesUi::new(&ctx);
        let trade = {
            let svc = economy.service();
            let rates: valtrix_pricecheck::trade::RatesProvider = Arc::new(move |league: &str| {
                let cat = valtrix_economy::Category::Currency;
                svc.ensure(league, cat);
                let data = svc.state(league, cat).data?;
                valtrix_pricecheck::trade::rates_from_divine_values(data.ex_per_div, |id| {
                    data.items.iter().find(|i| i.id == id).map(|i| i.value_div)
                })
            });
            Arc::new(valtrix_pricecheck::trade::TradeMarket::new(&config.user_agent(), rates))
        };
        // The crafting assistant prices a finished item with the same source: one rate
        // limiter and one cache for every search the app makes.
        craft.set_market(trade.clone());
        let shared: SharedRef = Arc::new(Mutex::new(Shared::new(
            config.clone(),
            trade,
            engine.clone(),
            economy.service(),
        )));
        {
            let wake_ctx = ctx.clone();
            lock(&shared).session.set_waker(Arc::new(move || {
                wake_ctx.request_repaint_of(overlay_id());
                wake_ctx.request_repaint();
            }));
        }

        // Hotkeys must be created on the event-loop thread (here, inside the creator).
        let (hk_tx, hotkey_rx) = channel();
        let mut hotkey_error = None;
        let hotkeys = match HotkeyService::new() {
            Ok(mut svc) => {
                if config.price_check.enabled
                    && let Err(e) = svc.set_price_check(&config.hotkeys.price_check)
                {
                    tracing::warn!("hotkey registration failed: {e}");
                    hotkey_error = Some(e.to_string());
                }
                if config.expedition.reward_prices
                    && let Err(e) = svc.set_expedition(Some(&config.hotkeys.expedition))
                {
                    tracing::warn!("expedition hotkey registration failed: {e}");
                }
                let hk_ctx = ctx.clone();
                HotkeyService::set_handler(move |id| {
                    let _ = hk_tx.send(id);
                    hk_ctx.request_repaint();
                });
                Some(svc)
            }
            Err(e) => {
                tracing::error!("hotkey manager unavailable: {e}");
                hotkey_error = Some(e.to_string());
                None
            }
        };

        // Tray icon: the app keeps running there when the window is closed.
        #[cfg(windows)]
        let tray = {
            let t = crate::i18n::tr(config.general.language);
            let tray = crate::tray::Tray::new(&ctx, t.tray_open, t.tray_quit);
            if tray.is_none() && config.general.start_minimized && valtrix_platform::autostart::started_by_windows() {
                // Started hidden but there is no tray to come back from.
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
            }
            tray
        };

        #[cfg(windows)]
        let config_lang = config.general.language;
        let show_requested = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if crate::devshot::DevShot::from_env().is_none() {
            let (flag, ctx) = (show_requested.clone(), ctx.clone());
            valtrix_platform::instance::listen(crate::INSTANCE_NAME, move || {
                flag.store(true, std::sync::atomic::Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
        if config.general.autostart && crate::devshot::DevShot::from_env().is_none() {
            // The program may have been moved since the entry was written.
            if let Err(e) = valtrix_platform::autostart::set(crate::AUTOSTART_NAME, true) {
                tracing::warn!("autostart entry: {e}");
            }
        }
        let (capture_tx, capture_rx) = channel();
        tracing::info!(
            "Valtrix {} started; config at {}",
            valtrix_core::APP_VERSION,
            paths.config_file().display()
        );
        Self {
            shared,
            paths,
            page: Page::Dashboard,
            applied_scale: config.overlay.scale,
            applied_palette: palette,
            price_check_on: config.price_check.enabled,
            cfg: config,
            cfg_changed_at: None,
            hotkeys,
            esc_wanted: false,
            craft_hotkey: None,
            hotkey_error,
            capturing_hotkey: false,
            league_custom: false,
            pc_settings: false,
            settings_tab: SettingsTab::default(),
            recording: None,
            demo_items: demo_items::load(),
            logs_text: None,
            toasts: Vec::new(),
            economy,
            build,
            craft,
            dashboard,
            expedition,
            runes,
            updates,
            hotkey_rx,
            capture_tx,
            capture_rx,
            capture_busy: false,
            last_press: None,
            overlay_was_open: false,
            devshot: crate::devshot::DevShot::from_env(),
            #[cfg(windows)]
            tray_lang: config_lang,
            #[cfg(windows)]
            tray,
            quitting: false,
            show_requested,
        }
    }

    pub(crate) fn t(&self) -> &'static Tr {
        tr(self.cfg.general.language)
    }

    pub(crate) fn toast(&mut self, text: impl Into<String>, color: Color32) {
        self.toasts.push(Toast {
            text: text.into(),
            color,
            until: Instant::now() + Duration::from_secs(5),
        });
    }

    /// Hotkey pressed: capture the item on a worker thread (never block the UI).
    fn on_capture_hotkey(&mut self, ctx: &egui::Context, target: CaptureFor) {
        let now = Instant::now();
        // Double-press protection: ignore presses while a capture runs or within 250 ms.
        if self.capture_busy || self.last_press.is_some_and(|t| now - t < Duration::from_millis(250)) {
            return;
        }
        self.last_press = Some(now);
        self.capture_busy = true;
        let keys = match self.cfg.price_check.copy_mode {
            CopyMode::CtrlAltC => CopyKeys::CtrlAltC,
            CopyMode::CtrlC => CopyKeys::CtrlC,
            CopyMode::ClipboardOnly => CopyKeys::None,
        };
        let restore = self.cfg.price_check.restore_clipboard;
        let tx = self.capture_tx.clone();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("capture".into()).spawn(move || {
            let cursor = valtrix_platform::window::cursor_pos();
            let started = Instant::now();
            let result = capture_item_text(keys, Duration::from_millis(600), restore);
            tracing::info!(
                "item text {} in {} ms",
                if result.is_ok() { "copied" } else { "not copied" },
                started.elapsed().as_millis()
            );
            let _ = tx.send((target, result, cursor));
            ctx.request_repaint();
        });
        if spawned.is_err() {
            self.capture_busy = false;
        }
    }

    /// Parses `text` and opens the overlay (at the cursor unless pinned / fixed).
    pub(crate) fn check_text(&mut self, ctx: &egui::Context, text: &str, cursor: Option<(i32, i32)>) {
        let t = self.t();
        // The saved build the item is compared with (Path of Building builds only).
        let my_build = self.build.service().state().mine.and_then(|m| m.data.pob_xml.clone());
        let mut sh = lock(&self.shared);
        sh.set_preview(false);
        sh.my_build = my_build;
        sh.last_text = Some(text.to_owned());
        sh.craft_peek = None;
        sh.craftable = valtrix_craft::import::import_text(text).is_ok();
        sh.overlay.error = None;
        sh.overlay.currency = None;
        sh.roll_multiplier = 1.0;
        match sh.session.check_text(text) {
            Ok(()) => {}
            Err(e) => {
                sh.session.clear();
                sh.overlay.error = Some(match e {
                    ParseError::Empty => t.toast_clipboard_empty.to_owned(),
                    ParseError::NotAnItem => t.toast_not_item.to_owned(),
                });
            }
        }
        let height = sh.expected_height();
        drop(sh);
        let (pos, work) = self.overlay_position(ctx, cursor, height);
        let mut sh = lock(&self.shared);
        present(&mut sh, pos, work);
        drop(sh);
        ctx.request_repaint_of(overlay_id());
        ctx.request_repaint();
    }

    /// The example of the Price Checker settings: a bundled item priced on demo data, so
    /// no request is sent and nothing is recorded. Opens at the right edge, clear of the
    /// settings, or at the remembered place.
    pub(crate) fn show_preview(&mut self, ctx: &egui::Context) {
        let Some(&text) = self.demo_items.first() else {
            return;
        };
        let mut sh = lock(&self.shared);
        sh.set_preview(true);
        sh.my_build = None;
        sh.last_text = None;
        sh.craft_peek = None;
        sh.craftable = false;
        sh.overlay.error = None;
        sh.overlay.currency = None;
        sh.roll_multiplier = 1.0;
        if let Err(e) = sh.session.check_text(text) {
            tracing::warn!("the example item failed to parse: {e}");
            return;
        }
        let height = sh.expected_height();
        drop(sh);
        let (mut pos, work) = self.overlay_position(ctx, None, height);
        if self.cfg.overlay.anchor != OverlayAnchor::Fixed {
            // Room for the widest card: the width may be changed while it is open.
            pos.x = (work.right() - 584.0).max(work.left());
        }
        let mut sh = lock(&self.shared);
        present(&mut sh, pos, work);
        drop(sh);
        ctx.request_repaint_of(overlay_id());
        ctx.request_repaint();
    }

    /// The example goes away with its settings page, and its item is forgotten.
    fn end_preview(&mut self, ctx: &egui::Context) {
        let on_page = match self.page {
            Page::PriceCheck => self.pc_settings,
            Page::Settings => self.settings_tab == SettingsTab::PriceCheck,
            _ => false,
        };
        let (preview, open) = {
            let sh = lock(&self.shared);
            (sh.preview, sh.overlay.open)
        };
        if !preview || (open && on_page) {
            return;
        }
        if open {
            self.close_overlay(ctx);
        }
        let mut sh = lock(&self.shared);
        sh.session.clear();
        sh.set_preview(false);
    }

    /// Shows the crafting assistant's card for copied item text in the overlay.
    pub(crate) fn peek_text(&mut self, ctx: &egui::Context, text: &str, cursor: Option<(i32, i32)>) {
        let s = crate::pages::craft::strings::ct(self.cfg.general.language);
        let mut sh = lock(&self.shared);
        sh.set_preview(false);
        sh.session.clear();
        sh.last_text = Some(text.to_owned());
        sh.overlay.currency = None;
        sh.craftable = false;
        match valtrix_craft::import::import_text(text) {
            Ok(imp) => {
                sh.overlay.error = None;
                sh.craft_peek = Some(imp.item);
            }
            Err(e) => {
                sh.craft_peek = None;
                sh.overlay.error = Some(crate::pages::craft::import_error_text(s, &e));
            }
        }
        let height = sh.expected_height();
        drop(sh);
        let (pos, work) = self.overlay_position(ctx, cursor, height);
        let mut sh = lock(&self.shared);
        present(&mut sh, pos, work);
        drop(sh);
        ctx.request_repaint_of(overlay_id());
        ctx.request_repaint();
    }

    /// Where the overlay opens, inside the work area of the monitor under the cursor:
    /// centred (default — clear of the stash on the left and the inventory on the right),
    /// beside the cursor, or at a fixed spot. Returns the top-left and the work area.
    /// `height`: how tall the card is expected to get. It is placed so that this fits
    /// below its top edge: the card then grows downwards and never moves.
    fn overlay_position(
        &self,
        ctx: &egui::Context,
        cursor: Option<(i32, i32)>,
        height: f32,
    ) -> (egui::Pos2, egui::Rect) {
        let ppp = ctx.native_pixels_per_point().unwrap_or(1.0).max(0.5);
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
        let cursor_px = cursor.or_else(valtrix_platform::window::cursor_pos);
        let work = cursor_px
            .and_then(|(x, y)| valtrix_platform::window::work_area_at(x, y))
            .map(|(l, t, r, b)| {
                egui::Rect::from_min_max(
                    pos2(l as f32 / ppp, t as f32 / ppp),
                    pos2(r as f32 / ppp, b as f32 / ppp),
                )
            })
            .unwrap_or_else(|| egui::Rect::from_min_size(egui::Pos2::ZERO, monitor));
        let inset = work.shrink(8.0);
        if self.cfg.overlay.anchor == OverlayAnchor::Fixed {
            let [x, y] = self.cfg.overlay.fixed_pos;
            return (pos2(x, y), work);
        }
        let w = self.cfg.overlay.width;
        if self.cfg.overlay.anchor == OverlayAnchor::Center {
            let est_h = height.clamp(120.0, inset.height());
            let x = (work.center().x - w / 2.0).clamp(inset.left(), (inset.right() - w).max(inset.left()));
            let y = (work.center().y - est_h / 2.0).clamp(inset.top(), (inset.bottom() - est_h).max(inset.top()));
            return (pos2(x, y), work);
        }
        let (cx, cy) = cursor_px
            .map(|(x, y)| (x as f32 / ppp, y as f32 / ppp))
            .unwrap_or((work.center().x, work.top() + work.height() / 3.0));
        let gap = 28.0;
        let x = if cx > work.center().x { cx - gap - w } else { cx + gap };
        let x = x.clamp(inset.left(), (inset.right() - w).max(inset.left()));
        // A little above the cursor, higher when the card would not fit below.
        let room = height.clamp(120.0, inset.height());
        let y = (cy - 80.0).clamp(inset.top(), (inset.bottom() - room).max(inset.top()));
        (pos2(x, y), work)
    }

    /// A hotkey opened the overlay and its modifier is still held: the overlay stays
    /// while it is, and closes when it is let go (overlay.rs). A short press, a hotkey
    /// without Ctrl, Alt or Shift, or a pinned overlay: it stays open as before.
    fn arm_peek(&mut self, target: CaptureFor) {
        if !self.cfg.overlay.hold_to_peek {
            return;
        }
        let spec = match target {
            CaptureFor::PriceCheck => &self.cfg.hotkeys.price_check,
            CaptureFor::Craft => &self.cfg.hotkeys.craft_assist,
        };
        let (Some((m, _)), Some(pressed)) = (crate::keys::parse(spec), self.last_press) else {
            return;
        };
        let mods = [m.ctrl || m.command, m.alt, m.shift];
        if mods == [false; 3] || !valtrix_platform::window::modifiers_held(mods[0], mods[1], mods[2]) {
            return;
        }
        let mut sh = lock(&self.shared);
        if sh.overlay.open && !sh.overlay.pinned {
            sh.overlay.peek = Some((pressed, mods));
        }
    }

    pub(crate) fn close_overlay(&mut self, ctx: &egui::Context) {
        lock(&self.shared).overlay.open = false;
        ctx.send_viewport_cmd_to(overlay_id(), ViewportCommand::Visible(false));
        ctx.request_repaint();
    }

    pub(crate) fn mark_config_changed(&mut self) {
        self.cfg_changed_at = Some(Instant::now());
        lock(&self.shared).set_config(self.cfg.clone());
    }

    fn save_config_if_idle(&mut self) {
        if let Some(at) = self.cfg_changed_at
            && at.elapsed() > Duration::from_millis(600)
        {
            self.cfg_changed_at = None;
            if let Err(e) = self.cfg.save(&self.paths.config_file()) {
                tracing::error!("saving config failed: {e}");
                self.toast(e.to_string(), DANGER);
            }
        }
    }

    pub(crate) fn apply_hotkey(&mut self, spec: &str) {
        let Some(svc) = self.hotkeys.as_mut() else {
            return;
        };
        // Switched off: the combination is only remembered, the game keeps it.
        let set = if self.cfg.price_check.enabled {
            svc.set_price_check(spec).map(|_| ())
        } else {
            valtrix_platform::hotkey::parse_hotkey(spec).map(|_| ())
        };
        match set {
            Ok(()) => {
                self.cfg.hotkeys.price_check = spec.to_owned();
                self.hotkey_error = None;
                lock(&self.shared).hotkey_label = spec.to_owned();
                self.mark_config_changed();
            }
            Err(e) => {
                let msg = fmt1(self.t().toast_hotkey_failed_fmt, &e);
                self.toast(msg, DANGER);
                // Restore the previous working hotkey.
                let old = self.cfg.hotkeys.price_check.clone();
                if let Some(svc) = self.hotkeys.as_mut().filter(|_| self.cfg.price_check.enabled) {
                    let _ = svc.set_price_check(&old);
                }
            }
        }
    }
}

impl ValtrixApp {
    /// Esc closes an overlay without reaching the game: taken while one is open over it,
    /// given back after.
    fn sync_escape(&mut self, ctx: &egui::Context) {
        let want = overlay::wants_escape(&lock(&self.shared)) || self.runes.takes_escape();
        let Some(svc) = self.hotkeys.as_mut() else {
            return;
        };
        if want == self.esc_wanted {
            return;
        }
        if !want && valtrix_platform::window::escape_down() {
            // Still held after closing the overlay: its repeats would reach the game.
            ctx.request_repaint_after(Duration::from_millis(15));
            return;
        }
        self.esc_wanted = want;
        lock(&self.shared).overlay.esc_taken = want;
        if let Err(e) = svc.set_escape(want) {
            tracing::info!("Esc stays with the game: {e}");
        }
    }

    /// Follows the Price Checker's switch: registers its hotkey while it is on and gives
    /// the combination back when it is off.
    fn sync_price_check(&mut self) {
        let on = self.cfg.price_check.enabled;
        if std::mem::replace(&mut self.price_check_on, on) == on {
            return;
        }
        let Some(svc) = self.hotkeys.as_mut() else {
            return;
        };
        self.hotkey_error = None;
        if !on {
            svc.clear_price_check();
        } else if let Err(e) = svc.set_price_check(&self.cfg.hotkeys.price_check) {
            tracing::warn!("hotkey registration failed: {e}");
            self.hotkey_error = Some(e.to_string());
            let msg = fmt1(self.t().toast_hotkey_failed_fmt, &e);
            self.toast(msg, DANGER);
        }
    }

    /// Follows the crafting assistant's hotkey setting: registers the combination while
    /// the feature is on and gives it back when it is off.
    fn sync_craft_hotkey(&mut self) {
        let want = (self.cfg.craft.assist_hotkey, self.cfg.hotkeys.craft_assist.clone());
        if self.craft_hotkey.as_ref() == Some(&want) {
            return;
        }
        let Some(svc) = self.hotkeys.as_mut() else {
            return;
        };
        let spec = want.0.then_some(want.1.as_str());
        if let Err(e) = svc.set_craft(spec) {
            // Taken by another program or by another Valtrix hotkey: the feature goes off.
            tracing::warn!("crafting assistant hotkey registration failed: {e}");
            let _ = svc.set_craft(None);
            self.cfg.craft.assist_hotkey = false;
            self.craft_hotkey = Some((false, want.1));
            self.mark_config_changed();
            let msg = fmt1(self.t().toast_hotkey_failed_fmt, &e);
            self.toast(msg, DANGER);
            return;
        }
        self.craft_hotkey = Some(want);
    }

    /// Turns the Expedition reward prices on or off, or changes their hotkey.
    pub(crate) fn apply_expedition_hotkey(&mut self, on: bool, spec: &str) {
        let Some(svc) = self.hotkeys.as_mut() else {
            return;
        };
        match svc.set_expedition(on.then_some(spec)) {
            Ok(()) => {
                self.cfg.expedition.reward_prices = on;
                self.cfg.hotkeys.expedition = spec.to_owned();
                self.mark_config_changed();
            }
            Err(e) => {
                if self.cfg.expedition.reward_prices {
                    let _ = svc.set_expedition(Some(&self.cfg.hotkeys.expedition));
                }
                let msg = fmt1(self.t().toast_hotkey_failed_fmt, &e);
                self.toast(msg, DANGER);
            }
        }
    }
}

/// A new card replaces the old one: unless pinned, the overlay re-opens (fade) next to
/// the new item.
fn present(sh: &mut Shared, pos: egui::Pos2, work: egui::Rect) {
    if !sh.overlay.open {
        sh.overlay.staged = Some(0);
    }
    if !(sh.overlay.open && sh.overlay.pinned) {
        sh.overlay.pos = pos;
        sh.overlay.work = Some(work);
        sh.overlay.shown_at = Instant::now();
    } else if !sh.overlay.open {
        sh.overlay.shown_at = Instant::now();
    }
    // Only a hotkey press holds the overlay open (see `arm_peek`).
    sh.overlay.peek = None;
    sh.overlay.open = true;
}

/// Versions up to 0.2.0 could save a bare modifier ("Ctrl+ControlLeft") as a crafting
/// shortcut; such a shortcut never fires, so it goes back to the default.
fn repair_shortcuts(config: &mut AppConfig) {
    let default = valtrix_core::config::HotkeyConfig::default();
    let keys = &mut config.hotkeys;
    for (slot, default) in [
        (&mut keys.craft_undo, default.craft_undo),
        (&mut keys.craft_redo, default.craft_redo),
    ] {
        if crate::keys::parse(slot).is_none() {
            *slot = default;
        }
    }
}

impl ValtrixApp {
    /// Tray clicks and menu, plus "close hides to the tray" for the main window.
    fn tray_and_close(&mut self, ctx: &egui::Context) {
        if self.show_requested.swap(false, std::sync::atomic::Ordering::Relaxed) {
            show_main_window(ctx);
        }
        #[cfg(windows)]
        let has_tray = {
            let actions: Vec<crate::tray::TrayAction> = self
                .tray
                .as_ref()
                .map(|t| t.rx.try_iter().collect())
                .unwrap_or_default();
            for action in actions {
                match action {
                    crate::tray::TrayAction::Show => show_main_window(ctx),
                    crate::tray::TrayAction::Quit => {
                        self.quitting = true;
                        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
                    }
                }
            }
            if let Some(tray) = &self.tray
                && self.tray_lang != self.cfg.general.language
            {
                self.tray_lang = self.cfg.general.language;
                let t = self.t();
                tray.set_labels(t.tray_open, t.tray_quit);
            }
            self.tray.is_some()
        };
        #[cfg(not(windows))]
        let has_tray = false;

        let close = ctx.input(|i| i.viewport().close_requested());
        if close && !self.quitting && has_tray && self.cfg.general.close_to_tray && self.devshot.is_none() {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::CancelClose);
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(false));
            tracing::debug!("main window hidden to the tray");
        }
    }
}

/// Brings the main window back from the tray (or from the taskbar if minimized).
fn show_main_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
    ctx.request_repaint();
}

impl eframe::App for ValtrixApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Transparent so the overlay's rounded corners show the game behind.
        [0.0; 4]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(mut shot) = self.devshot.take() {
            // Screenshots stay offline and deterministic.
            if !self.cfg.price_check.demo_mode {
                self.cfg.price_check.demo_mode = true;
                lock(&self.shared).set_config(self.cfg.clone());
            }
            if let Some(page) = shot.page.as_deref() {
                self.page = match page {
                    "settings" => Page::Settings,
                    "about" => Page::About,
                    "logs" => Page::Logs,
                    "planned" => Page::Planned(FeatureId::Crafting),
                    "economy" => Page::Economy,
                    "build" => Page::Build,
                    "craft" => Page::Craft,
                    "dashboard" => Page::Dashboard,
                    "mechanics" => Page::Mechanics,
                    _ => Page::PriceCheck,
                };
                self.pc_settings = page == "pc-settings";
                // `VALTRIX_DEV_TAB` with `settings`: which of its tabs.
                if let Ok(tab) = std::env::var("VALTRIX_DEV_TAB") {
                    self.settings_tab = SettingsTab::from_code(&tab);
                }
                if page == "build" {
                    // Offline: the bundled synthetic character (or `VALTRIX_DEV_BUILD=refused|notfound|empty`).
                    self.build
                        .dev_fixture(std::env::var("VALTRIX_DEV_BUILD").ok().as_deref());
                }
                if page == "dashboard" {
                    // Offline: synthetic play statistics, fixture prices (`VALTRIX_DEV_LOG=off`).
                    self.dashboard.dev_fixture();
                }
                if page == "craft" {
                    // Offline: a seeded session, fixture prices (`VALTRIX_DEV_TAB=db|paste|empty`),
                    // and the bundled build for the "For your build" card.
                    self.craft.dev_fixture();
                    self.build.dev_fixture(None);
                }
            }
            if let Some(lang) = shot.lang.take() {
                self.cfg.general.language = Language::from_code(&lang).unwrap_or_default();
                lock(&self.shared).set_config(self.cfg.clone());
            }
            if let Some(style) = shot.style.take() {
                self.cfg.overlay.style = valtrix_core::config::OverlayStyle::ALL
                    .into_iter()
                    .find(|s| s.code() == style)
                    .unwrap_or_default();
                lock(&self.shared).set_config(self.cfg.clone());
            }
            // `VALTRIX_DEV_PINS=Currency/divine,Ritual/…`: pinned Economy items for this run.
            if let Ok(pins) = std::env::var("VALTRIX_DEV_PINS")
                && self.cfg.economy.pinned.is_empty()
            {
                self.cfg.economy.pinned = pins.split(',').map(str::to_owned).collect();
            }
            if let Some(name) = shot.theme.take()
                && let Some(th) = valtrix_core::config::ThemeId::ALL
                    .into_iter()
                    .find(|th| format!("{th:?}").eq_ignore_ascii_case(&name))
            {
                self.cfg.appearance.set_theme(th);
            }
            if let Some(font) = crate::devshot::font() {
                self.cfg.appearance.font = font;
            }
            if let Some(glow) = shot.glow.take() {
                let preset = valtrix_core::config::GlowPreset::ALL
                    .into_iter()
                    .find(|p| format!("{p:?}").eq_ignore_ascii_case(&glow));
                if let Some(p) = preset {
                    self.cfg.appearance.glow_preset = p;
                }
            }
            // `VALTRIX_DEV_RUNES=<picture>`: the reward prices over a picture of the game.
            let runes = std::env::var("VALTRIX_DEV_RUNES").ok();
            let small = if runes.is_some() {
                crate::rune_overlay::id()
            } else {
                overlay_id()
            };
            if shot.tick(ctx, small) {
                if let Some(path) = &runes {
                    self.runes.dev_fixture(ctx, path);
                } else if let Some(&text) = self.demo_items.get(shot.item) {
                    // `VALTRIX_DEV_TAB=peek`: the crafting assistant's card instead of the price check.
                    if std::env::var("VALTRIX_DEV_TAB").is_ok_and(|v| v == "peek") {
                        self.peek_text(ctx, text, Some((140, 120)));
                    } else if std::env::var("VALTRIX_DEV_PREVIEW").is_ok_and(|v| v == "1") {
                        // The example of the Price Checker settings (with `VALTRIX_DEV_PAGE=pc-settings`).
                        self.show_preview(ctx);
                    } else {
                        self.check_text(ctx, text, Some((140, 120)));
                    }
                }
            }
            self.devshot = Some(shot);
        }
        self.tray_and_close(ctx);
        self.sync_price_check();
        self.sync_craft_hotkey();
        // "Open in Valtrix" on the overlay: the item goes to the crafting assistant.
        let request = lock(&self.shared).craft_request.take();
        if let Some(text) = request {
            self.craft.open_in_assistant(&text);
            self.page = Page::Craft;
            show_main_window(ctx);
        }
        // The gear on the overlay.
        if std::mem::take(&mut lock(&self.shared).settings_request) {
            self.page = Page::PriceCheck;
            self.pc_settings = true;
            show_main_window(ctx);
        }
        self.end_preview(ctx);
        self.dashboard.tick(&self.cfg, &lock(&self.shared).history);
        match self.updates.tick(ctx, &self.cfg) {
            Some(crate::pages::updates::Event::Toast(text)) => self.toast(text, OK),
            Some(crate::pages::updates::Event::Quit) => {
                // The new version is already started and waits for the instance lock.
                self.quitting = true;
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
            }
            None => {}
        }
        let pc_id = self.hotkeys.as_ref().and_then(|h| h.price_check_id());
        let runes_id = self.hotkeys.as_ref().and_then(|h| h.expedition_id());
        let craft_id = self.hotkeys.as_ref().and_then(|h| h.craft_id());
        let esc_id = self.hotkeys.as_ref().and_then(|h| h.escape_id());
        while let Ok(id) = self.hotkey_rx.try_recv() {
            if Some(id) == esc_id {
                if lock(&self.shared).overlay.open {
                    self.close_overlay(ctx);
                }
                self.runes.dismiss(ctx);
                continue;
            }
            // Pressed while a new combination is being recorded in this window: the user
            // chose the current one again. Elsewhere (in game) it works as always.
            let recording = (std::mem::take(&mut self.capturing_hotkey) | self.recording.take().is_some())
                && ctx.input(|i| i.raw.viewports.get(&ViewportId::ROOT).and_then(|v| v.focused)) == Some(true);
            if Some(id) == pc_id && !recording && self.cfg.price_check.enabled {
                self.on_capture_hotkey(ctx, CaptureFor::PriceCheck);
            }
            if Some(id) == craft_id && !recording && !self.craft.recording_hotkey() {
                self.on_capture_hotkey(ctx, CaptureFor::Craft);
            }
            if Some(id) == runes_id && !recording && !self.expedition.recording() {
                self.runes.press(ctx);
            }
        }
        if let Some(area) = self.runes.take_area(ctx) {
            self.cfg.expedition.region = Some(area);
            self.mark_config_changed();
        }
        self.runes.poll(ctx, &self.cfg);
        while let Ok((target, result, cursor)) = self.capture_rx.try_recv() {
            self.capture_busy = false;
            // The hotkey toggles: pressed again while the overlay is open, it closes the
            // overlay — on the same item, on empty space or on something that is not an
            // item. On a different item the card switches to that item.
            let (open, same_item) = {
                let sh = lock(&self.shared);
                // The same item in the other card (price check ↔ assistant) switches the card.
                let same_card = sh.craft_peek.is_some() == (target == CaptureFor::Craft) || sh.overlay.error.is_some();
                let same =
                    same_card && matches!((&result, sh.last_text.as_deref()), (Ok(o), Some(last)) if o.text == last);
                (sh.overlay.open, same)
            };
            let not_item = match &result {
                Ok(o) => valtrix_poe_data::parse_item(&o.text).is_err(),
                Err(_) => true,
            };
            if open && (same_item || not_item) {
                self.close_overlay(ctx);
                continue;
            }
            match result {
                Ok(outcome) if target == CaptureFor::Craft => {
                    self.peek_text(ctx, &outcome.text, cursor);
                    self.arm_peek(target);
                }
                Ok(outcome) => {
                    self.check_text(ctx, &outcome.text, cursor);
                    self.arm_peek(target);
                }
                Err(e) => {
                    tracing::info!("capture failed: {e}");
                    let t = self.t();
                    let msg = match e {
                        CaptureError::NoText => t.toast_clipboard_empty.to_owned(),
                        CaptureError::Timeout => t.capture_timeout.to_owned(),
                        CaptureError::InputBlocked => t.capture_blocked.to_owned(),
                        other => fmt1(t.toast_capture_failed_fmt, other),
                    };
                    let mut sh = lock(&self.shared);
                    sh.set_preview(false);
                    sh.session.clear();
                    sh.craft_peek = None;
                    sh.overlay.error = Some(msg);
                    let height = sh.expected_height();
                    drop(sh);
                    let (pos, work) = self.overlay_position(ctx, cursor, height);
                    let mut sh = lock(&self.shared);
                    sh.overlay.pos = pos;
                    sh.overlay.work = Some(work);
                    sh.overlay.peek = None;
                    if !sh.overlay.open {
                        sh.overlay.shown_at = Instant::now();
                        sh.overlay.staged = Some(0);
                    }
                    sh.overlay.open = true;
                }
            }
        }

        let open = {
            let mut sh = lock(&self.shared);
            sh.poll();
            sh.overlay.open
        };
        self.sync_escape(ctx);
        // The hub may be minimized: make sure a root pass runs to open/close the overlay.
        if open != self.overlay_was_open {
            self.overlay_was_open = open;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }

        if (self.cfg.overlay.scale - self.applied_scale).abs() > f32::EPSILON {
            self.applied_scale = self.cfg.overlay.scale;
            theme::apply(ctx, self.applied_scale, self.applied_palette);
        }
        let palette = theme::Palette::from_config(&self.cfg.appearance);
        if palette != self.applied_palette {
            self.applied_palette = palette;
            theme::set_palette(ctx, palette);
            ctx.request_repaint_of(overlay_id());
        }
        self.save_config_if_idle();
        if self.cfg_changed_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(700));
        }
        self.toasts.retain(|t| t.until > Instant::now());
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        crate::game_text::set_lang(self.cfg.general.language);
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let rad = if maximized { 0 } else { R_LG };
        let full = ui.max_rect();

        // Backgrounds, painted once with the window's rounded corners: content colour
        // everywhere, darker navigation column on the left.
        {
            let p = ui.painter();
            p.rect_filled(full, CornerRadius::same(rad), skin().bg1);
            let nav = egui::Rect::from_min_max(full.min, pos2(full.left() + NAV_W, full.bottom()));
            p.rect_filled(
                nav,
                CornerRadius {
                    nw: rad,
                    sw: rad,
                    ne: 0,
                    se: 0,
                },
                skin().bg0,
            );
        }
        // Title strip: drag to move, double-click to maximise (registered first, so
        // anything placed on top of it keeps its own clicks).
        let bar = egui::Rect::from_min_max(full.min, pos2(full.right(), full.top() + TITLE_H));
        let drag = ui.interact(bar, ui.scope_id().with("titlebar"), Sense::click_and_drag());
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }

        egui::Panel::left("nav")
            .exact_size(NAV_W)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().inner_margin(Margin::symmetric(12, 16)))
            .show(ui, |ui| self.nav(ui));
        egui::CentralPanel::no_frame()
            .frame(Frame::new().inner_margin(Margin {
                left: 28,
                right: 20,
                top: TITLE_H as i8,
                bottom: 18,
            }))
            .show(ui, |ui| {
                // Ambient neon light in the top-right corner of the content area.
                let r = ui.max_rect();
                let spot = egui::Rect::from_center_size(pos2(r.right() - 120.0, r.top() - 60.0), vec2(360.0, 160.0));
                if !flat() {
                    ui.painter().add(
                        egui::epaint::Shadow {
                            offset: [0, 0],
                            blur: 200,
                            spread: 0,
                            color: accent2().gamma_multiply(0.10 * glow_k()),
                        }
                        .as_shape(spot, CornerRadius::same(80)),
                    );
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let w = ui.available_width().min(1000.0);
                    ui.set_max_width(w);
                    match self.page {
                        Page::Dashboard => {
                            use crate::pages::dashboard::{Action, Shell};
                            let shell = Shell {
                                hotkey: &self.cfg.hotkeys.price_check,
                                hotkey_ok: self.hotkey_error.is_none() && self.hotkeys.is_some(),
                            };
                            match self.dashboard.show(ui, &self.cfg, &shell) {
                                Some(Action::Open(page)) => {
                                    // The dashboard sends to the settings for the game log only.
                                    if page == Page::Settings {
                                        self.settings_tab = SettingsTab::Data;
                                    }
                                    self.page = page;
                                }
                                Some(Action::EnableLog) => {
                                    self.cfg.general.client_log.enabled = true;
                                    self.mark_config_changed();
                                }
                                None => {}
                            }
                        }
                        Page::PriceCheck => self.page_price_check(ui),
                        Page::Economy => {
                            if self.economy.show(ui, &mut self.cfg) {
                                self.mark_config_changed();
                            }
                        }
                        Page::Build => {
                            if self.build.show(ui, &mut self.cfg) {
                                self.mark_config_changed();
                            }
                            if self.build.take_go_settings() {
                                self.settings_tab = SettingsTab::General;
                                self.page = Page::Settings;
                            }
                        }
                        Page::Craft => {
                            if self.craft.show(ui, &mut self.cfg) {
                                self.mark_config_changed();
                            }
                        }
                        Page::Mechanics => self.page_mechanics(ui),
                        Page::Planned(id) => self.page_planned(ui, id),
                        Page::Settings => self.page_settings(ui),
                        Page::Logs => self.page_logs(ui),
                        Page::About => self.page_about(ui),
                    }
                });
            });

        // Separator between navigation and content, fading out at both ends.
        let sep_x = full.left() + NAV_W;
        ui.painter().line_segment(
            [pos2(sep_x, full.top() + 14.0), pos2(sep_x, full.bottom() - 14.0)],
            Stroke::new(1.0, skin().border_soft),
        );

        window_buttons(ui, bar, maximized, rad);
        if let Some(version) = self.updates.new_version()
            && update_button(ui, bar, &crate::i18n::fmt1(self.t().upd_available_fmt, version))
        {
            self.open_updates();
        }
        if !maximized {
            ui.painter().rect_stroke(
                full,
                CornerRadius::same(rad),
                Stroke::new(1.0, skin().border),
                egui::StrokeKind::Inside,
            );
            resize_handles(ui, full);
        }
        self.show_toasts(&ctx);
        overlay::show(&ctx, &self.shared);
        self.runes.show(&ctx);
    }
}

const NAV_W: f32 = 224.0;
const TITLE_H: f32 = 40.0;

/// Size of one title bar button.
const WINBTN: egui::Vec2 = vec2(46.0, 34.0);

/// "A new version is out", left of the window buttons. True when clicked.
fn update_button(ui: &mut Ui, bar: egui::Rect, tip: &str) -> bool {
    let rect = egui::Rect::from_min_size(pos2(bar.right() - WINBTN.x * 4.0, bar.top()), WINBTN);
    let resp = ui.interact(rect, ui.scope_id().with("winbtn-update"), Sense::click());
    let hov = anim(ui.ctx(), resp.id, resp.hovered(), 0.1);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, skin().bg4.gamma_multiply(hov * 0.8));
    let (c, color) = (rect.center(), lerp_color(accent(), accent_hi(), hov));
    let s = Stroke::new(1.5, color);
    p.circle_filled(c, 9.0, accent().gamma_multiply(0.16));
    p.circle_stroke(c, 9.0, Stroke::new(1.1, color));
    p.line_segment([c + vec2(0.0, -4.5), c + vec2(0.0, 4.0)], s);
    p.line_segment([c + vec2(-3.5, 0.5), c + vec2(0.0, 4.0)], s);
    p.line_segment([c + vec2(3.5, 0.5), c + vec2(0.0, 4.0)], s);
    resp.on_hover_text(tip).clicked()
}

/// Minimise / maximise / close, Windows-style hit areas with our own drawing.
fn window_buttons(ui: &mut Ui, bar: egui::Rect, maximized: bool, rad: u8) {
    #[derive(Clone, Copy, PartialEq)]
    enum B {
        Min,
        Max,
        Close,
    }
    let (w, h) = (WINBTN.x, WINBTN.y);
    for (i, b) in [B::Close, B::Max, B::Min].into_iter().enumerate() {
        let rect = egui::Rect::from_min_size(pos2(bar.right() - w * (i as f32 + 1.0), bar.top()), vec2(w, h));
        let resp = ui.interact(rect, ui.scope_id().with(("winbtn", i)), Sense::click());
        let hov = anim(ui.ctx(), resp.id, resp.hovered(), 0.1);
        let p = ui.painter();
        if hov > 0.0 {
            let (fill, corner) = match b {
                B::Close => (
                    Color32::from_rgb(0xd9, 0x34, 0x3f).gamma_multiply(hov),
                    CornerRadius {
                        ne: rad,
                        ..Default::default()
                    },
                ),
                _ => (skin().bg4.gamma_multiply(hov * 0.8), CornerRadius::ZERO),
            };
            p.rect_filled(rect, corner, fill);
        }
        let fg = lerp_color(skin().text_dim, Color32::WHITE, hov);
        let c = rect.center();
        let s = Stroke::new(1.1, fg);
        match b {
            B::Min => {
                p.line_segment([pos2(c.x - 5.0, c.y), pos2(c.x + 5.0, c.y)], s);
            }
            B::Max if maximized => {
                p.rect_stroke(
                    egui::Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(8.0, 8.0)),
                    1.5,
                    s,
                    egui::StrokeKind::Middle,
                );
                p.line_segment([pos2(c.x - 2.5, c.y - 4.5), pos2(c.x + 4.5, c.y - 4.5)], s);
                p.line_segment([pos2(c.x + 4.5, c.y - 4.5), pos2(c.x + 4.5, c.y + 2.5)], s);
            }
            B::Max => {
                p.rect_stroke(
                    egui::Rect::from_center_size(c, vec2(10.0, 10.0)),
                    2.0,
                    s,
                    egui::StrokeKind::Middle,
                );
            }
            B::Close => {
                p.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], s);
                p.line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], s);
            }
        }
        if resp.clicked() {
            let cmd = match b {
                B::Min => ViewportCommand::Minimized(true),
                B::Max => ViewportCommand::Maximized(!maximized),
                B::Close => ViewportCommand::Close,
            };
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
}

/// Invisible resize borders for the frameless window (registered last = on top).
fn resize_handles(ui: &mut Ui, full: egui::Rect) {
    use egui::CursorIcon as C;
    use egui::ResizeDirection as D;
    let (e, k) = (5.0, 12.0); // edge thickness, corner size
    let (l, r, t, b) = (full.left(), full.right(), full.top(), full.bottom());
    let zones = [
        (
            egui::Rect::from_min_max(pos2(l + k, t), pos2(r - k, t + e)),
            D::North,
            C::ResizeVertical,
        ),
        (
            egui::Rect::from_min_max(pos2(l + k, b - e), pos2(r - k, b)),
            D::South,
            C::ResizeVertical,
        ),
        (
            egui::Rect::from_min_max(pos2(l, t + k), pos2(l + e, b - k)),
            D::West,
            C::ResizeHorizontal,
        ),
        (
            egui::Rect::from_min_max(pos2(r - e, t + k), pos2(r, b - k)),
            D::East,
            C::ResizeHorizontal,
        ),
        (
            egui::Rect::from_min_max(pos2(l, t), pos2(l + k, t + k)),
            D::NorthWest,
            C::ResizeNwSe,
        ),
        (
            egui::Rect::from_min_max(pos2(r - k, b - k), pos2(r, b)),
            D::SouthEast,
            C::ResizeNwSe,
        ),
        (
            egui::Rect::from_min_max(pos2(r - k, t), pos2(r, t + k)),
            D::NorthEast,
            C::ResizeNeSw,
        ),
        (
            egui::Rect::from_min_max(pos2(l, b - k), pos2(l + k, b)),
            D::SouthWest,
            C::ResizeNeSw,
        ),
    ];
    for (i, (rect, dir, cursor)) in zones.into_iter().enumerate() {
        let resp = ui.interact(rect, ui.scope_id().with(("resize", i)), Sense::drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(cursor);
        }
        if resp.drag_started() {
            ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

impl ValtrixApp {
    fn nav(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            let p = ui.painter();
            let c = r.center();
            let d = 12.0;
            glow(p, r.shrink(6.0), 8, accent(), 0.6);
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x, c.y - d),
                    pos2(c.x + d, c.y),
                    pos2(c.x, c.y + d),
                    pos2(c.x - d, c.y),
                ],
                skin().bg1,
                Stroke::new(1.5, accent()),
            ));
            p.add(egui::Shape::convex_polygon(
                vec![
                    pos2(c.x, c.y - 5.0),
                    pos2(c.x + 5.0, c.y),
                    pos2(c.x, c.y + 5.0),
                    pos2(c.x - 5.0, c.y),
                ],
                accent2(),
                Stroke::NONE,
            ));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(sb("VALTRIX", 16.0).color(skin().text).extra_letter_spacing(3.0));
                ui.label(RichText::new(t.app_subtitle).size(11.0).color(skin().text_faint));
            });
        });
        ui.add_space(22.0);
        caption(ui, t.nav_modules);
        ui.add_space(2.0);
        for f in FEATURES {
            let name = match f.id {
                FeatureId::Dashboard => crate::pages::dashboard::strings::dt(self.cfg.general.language).title,
                FeatureId::PriceCheck => t.feat_price_check,
                FeatureId::Economy => t.feat_economy,
                FeatureId::BuildTracker => t.feat_build_tracker,
                FeatureId::Crafting => t.feat_crafting,
                FeatureId::Mechanics => crate::pages::expedition::strings::et(self.cfg.general.language).mechanics,
            };
            let page = match f.id {
                FeatureId::Dashboard => Page::Dashboard,
                FeatureId::PriceCheck => Page::PriceCheck,
                FeatureId::Economy => Page::Economy,
                FeatureId::BuildTracker => Page::Build,
                FeatureId::Crafting => Page::Craft,
                FeatureId::Mechanics => Page::Mechanics,
                #[allow(unreachable_patterns)]
                other => Page::Planned(other),
            };
            let badge = (f.status == FeatureStatus::Planned).then_some(t.soon);
            if nav_item(ui, feature_icon(f.id), name, self.page == page, badge).clicked() {
                self.page = page;
            }
        }

        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            self.nav_status(ui);
            ui.add_space(10.0);
            for (icon, name, page) in [
                (Icon::Info, t.nav_about, Page::About),
                (Icon::Doc, t.nav_logs, Page::Logs),
                (Icon::Gear, t.nav_settings, Page::Settings),
            ] {
                let resp = nav_item(ui, icon, name, self.page == page, None);
                if page == Page::Settings && self.updates.new_version().is_some() {
                    crate::pages::updates::nav_badge(ui, &resp, t.upd_badge);
                }
                if resp.clicked() {
                    if page == Page::Logs {
                        self.reload_logs();
                    }
                    self.page = page;
                }
            }
        });
    }

    fn nav_status(&self, ui: &mut Ui) {
        let t = self.t();
        let active = self.hotkey_error.is_none() && self.hotkeys.is_some();
        let demo = |ui: &mut Ui| {
            if self.cfg.price_check.demo_mode {
                chip(ui, t.demo_chip, skin().bg0, WARN).on_hover_text(t.demo_banner_text);
            }
        };
        // Called inside a bottom-up layout: what is added first ends up lowest.
        if !self.cfg.price_check.enabled {
            let off = crate::pages::dashboard::strings::dt(self.cfg.general.language).hotkey_disabled;
            status_pill(ui, off, NEUTRAL);
        } else if active {
            ui.horizontal(|ui| {
                status_pill(ui, &fmt1(t.hotkey_active_fmt, &self.cfg.hotkeys.price_check), OK);
                demo(ui);
            });
        } else {
            // The "not registered" pill is too long to share its row with the chip.
            demo(ui);
            status_pill(ui, t.hotkey_inactive, DANGER).on_hover_text(self.hotkey_error.clone().unwrap_or_default());
        }
    }

    fn show_toasts(&mut self, ctx: &egui::Context) {
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(egui::Id::unique("valtrix-toasts"))
            .anchor(Align2::RIGHT_BOTTOM, vec2(-18.0, -18.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for toast in &self.toasts {
                    Frame::new()
                        .fill(skin().bg2)
                        .stroke(Stroke::new(1.0, toast.color.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(R_MD))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(360.0);
                            ui.label(RichText::new(&toast.text).color(toast.color));
                        });
                    ui.add_space(6.0);
                }
            });
    }
}

fn nav_item(ui: &mut Ui, icon: Icon, text: &str, selected: bool, badge: Option<&str>) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let p = ui.painter();
    let planned = badge.is_some();
    let sel = anim(ui.ctx(), resp.id.with("sel"), selected, 0.18);
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.14);
    if sel > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_MD), skin().bg2.gamma_multiply(sel));
        let bar = egui::Rect::from_min_size(pos2(rect.left(), rect.top() + 9.0), vec2(3.0, rect.height() - 18.0));
        glow(p, bar, 2, accent(), sel);
        gradient_rect(p, bar, 2, sel);
    } else if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_MD), skin().bg2.gamma_multiply(h * 0.6));
    }
    let fg = if selected {
        accent()
    } else if planned {
        skin().text_faint
    } else if resp.hovered() {
        skin().text
    } else {
        skin().text_dim
    };
    paint_icon(
        p,
        egui::Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(14.0, 14.0)),
        icon,
        fg,
    );
    p.text(
        pos2(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        if selected {
            semibold(13.5)
        } else {
            egui::FontId::proportional(13.5)
        },
        if selected { skin().text } else { fg },
    );
    if let Some(b) = badge {
        let galley = p.layout_no_wrap(b.to_owned(), egui::FontId::proportional(11.0), skin().text_dim);
        let br = egui::Rect::from_min_size(
            pos2(rect.right() - galley.size().x - 18.0, rect.center().y - 9.0),
            vec2(galley.size().x + 10.0, 18.0),
        );
        p.rect_filled(br, CornerRadius::same(R_SM), skin().bg3);
        p.galley(
            pos2(br.left() + 5.0, br.center().y - galley.size().y / 2.0),
            galley,
            skin().text_dim,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn feature_icon(id: FeatureId) -> Icon {
    match id {
        FeatureId::Dashboard => Icon::Grid,
        FeatureId::PriceCheck => Icon::Coin,
        FeatureId::Economy => Icon::Chart,
        FeatureId::BuildTracker => Icon::Shield,
        FeatureId::Crafting => Icon::Hammer,
        FeatureId::Mechanics => Icon::Compass,
    }
}
