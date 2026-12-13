// free signals: https://194-242-56-10.sslip.io/m/gh
//! Shop module: trade history — what was sold and bought, with whom, for how much
//! and when — built from the game's text log `Client.txt`.
//!
//! Reading the log is opt-in (`config.general.client_log`, off by default) and
//! read-only; the log access itself is `valtrix-clientlog`, the trade parsing and
//! storage `valtrix-shop`. Values in exalted / divine orbs use the poe.ninja rates the
//! Economy module already caches, i.e. today's rate, and are labelled as such.
//!
//! The page has a sub-tab bar; trade history is the first tab.

mod history;
mod settings;
mod strings;
mod value;

use std::sync::Arc;

use egui::{Align, Layout, RichText, Ui, vec2};
use valtrix_clientlog::LogTime;
use valtrix_core::config::AppConfig;
use valtrix_core::paths::AppPaths;
use valtrix_economy::{Category, EconomyService};
use valtrix_poe_data::trade_data::resolve_league;
use valtrix_shop::{Backfill, ShopService, SourceStatus, TradeEntry};

use crate::i18n::{fmt1, tr};
use crate::theme::*;
use crate::widgets::*;
use strings::{St, st};
use value::{Art, Rates};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    History,
}

pub struct ShopPage {
    svc: Arc<ShopService>,
    econ: Arc<EconomyService>,
    art: Art,
    rates: Rates,
    /// Newest first.
    entries: Vec<TradeEntry>,
    revision: u64,
    /// The league `entries` were filtered for.
    entries_league: String,
    tab: Tab,
    view: history::View,
    active: Option<bool>,
    go_settings: bool,
    /// Developer screenshots: fixed demo history, fixture prices, no file access.
    demo: bool,
}

impl ShopPage {
    pub fn new(ctx: &egui::Context, paths: &AppPaths, econ: Arc<EconomyService>) -> Self {
        let waker_ctx = ctx.clone();
        let svc = ShopService::new(
            paths.data_dir.join("shop").join("history.json"),
            Arc::new(move || waker_ctx.request_repaint()),
        );
        Self {
            svc: Arc::new(svc),
            econ,
            art: Art::new(ctx),
            rates: Rates::default(),
            entries: Vec::new(),
            revision: 0,
            entries_league: String::new(),
            tab: Tab::History,
            view: history::View::default(),
            active: None,
            go_settings: false,
            demo: false,
        }
    }

    /// Applies the shared log setting and tells the reader whether the page is visible
    /// (it polls faster then). Cheap: only changes reach the worker.
    pub fn sync(&mut self, cfg: &AppConfig, visible: bool) {
        if self.demo {
            return;
        }
        let log = &cfg.general.client_log;
        self.svc.configure(log.enabled, &log.path);
        if self.active != Some(visible) {
            self.active = Some(visible);
            self.svc.set_active(visible);
        }
    }

    /// "Settings" was clicked on the page.
    pub fn take_go_settings(&mut self) -> bool {
        std::mem::take(&mut self.go_settings)
    }

    pub(crate) fn service(&self) -> &ShopService {
        &self.svc
    }

    /// Developer screenshots (offline): a synthetic demo history and fixture prices.
    /// `VALTRIX_DEV_TAB=off|ask|import|notfound|empty` shows the other states.
    pub fn dev_fixture(&mut self, cfg: &mut AppConfig) {
        if self.demo {
            return;
        }
        self.demo = true;
        let json = include_str!("../../../valtrix-economy/tests/fixtures/currency.json");
        if let Ok(o) = valtrix_economy::parse_overview(json) {
            self.rates = Rates::from_overview(Arc::new(o));
        }
        let league = resolve_league(&cfg.price_check.league).to_owned();
        let tab = std::env::var("VALTRIX_DEV_TAB").unwrap_or_default();
        let path =
            std::path::PathBuf::from("C:\\Program Files (x86)\\Grinding Gear Games\\Path of Exile 2\\logs\\Client.txt");
        let mut status = SourceStatus {
            enabled: true,
            path: Some(path),
            detected: true,
            backfill: Backfill::Imported,
            file_len: Some(186 << 20),
            ..SourceStatus::default()
        };
        let mut entries = valtrix_shop::demo::entries(LogTime::now_local(), &league);
        match tab.as_str() {
            "off" => {
                status.enabled = false;
                entries.clear();
            }
            "ask" => {
                status.backfill = Backfill::Ask;
                entries.clear();
            }
            "import" => status.import = Some((71 << 20, 186 << 20)),
            "notfound" => {
                status.path = None;
                status.error = Some("not found".into());
                entries.clear();
            }
            "empty" => entries.clear(),
            _ => {}
        }
        cfg.general.client_log.enabled = status.enabled;
        self.svc = Arc::new(ShopService::fixed(entries, status));
        self.revision = 0;
        if tab == "edit" {
            self.view.open = valtrix_shop::demo::entries(LogTime::now_local(), &league)
                .get(1)
                .map(|e| e.id.clone());
        }
    }

    /// Returns `true` when the page changed the config (the "Enable" button).
    pub fn show(&mut self, ui: &mut Ui, cfg: &mut AppConfig) -> bool {
        let lang = cfg.general.language;
        let t = tr(lang);
        let s = st(lang);
        let status = self.svc.status();
        let rev = self.svc.revision();
        if rev != self.revision || self.entries_league != cfg.price_check.league {
            self.revision = rev;
            self.entries_league = cfg.price_check.league.clone();
            self.entries = self.svc.entries();
            if !self.demo {
                // The current league's trades only.
                let since = crate::league::since(cfg);
                self.entries.retain(|e| crate::league::has_trade(cfg, since, e));
            }
            self.entries.reverse();
        }
        let league = resolve_league(&cfg.price_check.league).to_owned();
        self.refresh_rates(&league);

        ui.horizontal(|ui| {
            ui.label(sb(t.feat_shop, 26.0));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.source_pill(ui, s, &status);
            });
        });
        ui.label(RichText::new(s.page_subtitle).color(skin().text_dim));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            segmented(ui, &mut self.tab, &[(Tab::History, s.tab_history)]);
        });
        ui.add_space(14.0);

        let mut changed = false;
        if !status.enabled {
            if self.off_state(ui, s) {
                cfg.general.client_log.enabled = true;
                changed = true;
            }
            return changed;
        }
        if status.path.is_none() || (status.error.is_some() && self.entries.is_empty()) {
            self.not_found(ui, s);
            return false;
        }
        if status.backfill == Backfill::Ask {
            self.backfill_prompt(ui, s, &status);
            return false;
        }
        if let Some((done, total)) = status.import {
            import_progress(ui, s, done, total);
            ui.add_space(12.0);
        }
        match self.tab {
            Tab::History => history::show(ui, self, s, &league),
        }
        changed
    }

    fn refresh_rates(&mut self, league: &str) {
        if self.demo || !self.entries.iter().any(|e| e.price.is_some()) {
            return;
        }
        self.econ.ensure(league, Category::Currency);
        if let Some(data) = self.econ.state(league, Category::Currency).data
            && !self.rates.same(&data)
        {
            self.rates = Rates::from_overview(data);
        }
    }

    fn source_pill(&self, ui: &mut Ui, s: &St, status: &SourceStatus) {
        if self.demo && status.enabled {
            chip(ui, s.demo_chip, skin().bg0, WARN);
            ui.add_space(6.0);
        }
        if !status.enabled {
            status_pill(ui, s.off, NEUTRAL);
        } else if let Some(p) = status.path.as_ref().filter(|_| status.error.is_none()) {
            let r = status_pill(ui, s.live, OK);
            let tip = fmt1(s.live_tip_fmt, p.display());
            smooth_tooltip(ui, &r, 360.0, |ui| {
                ui.label(RichText::new(tip).size(12.0).color(skin().text_dim));
            });
        } else {
            status_pill(ui, s.not_found, WARN);
        }
    }

    /// Reading is off: what the tab does and a button to turn it on. Returns `true`
    /// when the button was clicked.
    fn off_state(&mut self, ui: &mut Ui, s: &St) -> bool {
        let mut enable = false;
        ui.add_space(18.0);
        ui.vertical_centered(|ui| {
            ui.set_max_width(560.0);
            hero_card(ui, accent(), |ui| {
                ui.set_width(ui.available_width());
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), egui::Sense::hover());
                    let p = ui.painter();
                    p.circle_filled(r.center(), 30.0, accent().gamma_multiply(0.10));
                    p.circle_stroke(r.center(), 30.0, egui::Stroke::new(1.0, accent().gamma_multiply(0.35)));
                    if !flat() {
                        glow(p, r.shrink(18.0), 14, accent(), 0.45);
                    }
                    paint_icon(p, r.shrink(19.0), Icon::Bag, accent_hi());
                    ui.add_space(10.0);
                    ui.label(sb(s.off_title, 20.0).color(skin().text));
                    ui.add_space(6.0);
                    ui.label(RichText::new(s.off_text).size(13.5).color(skin().text_dim));
                });
                ui.add_space(12.0);
                for point in [s.off_point_1, s.off_point_2, s.off_point_3] {
                    ui.horizontal(|ui| {
                        ui.add_space(24.0);
                        let (r, _) = ui.allocate_exact_size(vec2(14.0, 18.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.0, OK);
                        ui.add(egui::Label::new(RichText::new(point).size(12.5).color(skin().text)).wrap());
                    });
                }
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        // Centre the two buttons.
                        let w = 210.0 + 8.0 + 110.0;
                        ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                        if icon_text_button(ui, Icon::Bag, s.off_enable, true).clicked() {
                            enable = true;
                        }
                        if icon_text_button(ui, Icon::Gear, s.off_settings, false).clicked() {
                            self.go_settings = true;
                        }
                    });
                });
                ui.add_space(4.0);
            });
        });
        enable
    }

    fn not_found(&mut self, ui: &mut Ui, s: &St) {
        banner(ui, WARN, s.nf_title, s.nf_text);
        ui.add_space(10.0);
        if icon_text_button(ui, Icon::Gear, s.nf_open_settings, true).clicked() {
            self.go_settings = true;
        }
    }

    fn backfill_prompt(&mut self, ui: &mut Ui, s: &St, status: &SourceStatus) {
        let size = status.file_len.map_or_else(|| "—".to_owned(), human_bytes);
        hero_card(ui, accent(), |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.bf_title, 17.0).color(skin().text));
            ui.add_space(4.0);
            ui.label(RichText::new(fmt1(s.bf_text_fmt, size)).color(skin().text_dim));
            if let Some(p) = &status.path {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(p.display().to_string())
                        .monospace()
                        .size(11.5)
                        .color(skin().text_faint),
                );
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if primary_button(ui, s.bf_import).clicked() {
                    self.svc.choose_backfill(true);
                }
                if ghost_button(ui, s.bf_skip).clicked() {
                    self.svc.choose_backfill(false);
                }
            });
        });
    }
}

fn import_progress(ui: &mut Ui, s: &St, done: u64, total: u64) {
    let k = if total > 0 { done as f32 / total as f32 } else { 0.0 };
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(14.0).color(accent()));
            ui.label(
                RichText::new(fmt1(
                    s.importing_fmt,
                    format!("{} / {}", human_bytes(done), human_bytes(total)),
                ))
                .color(skin().text_dim),
            );
        });
        ui.add_space(8.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, egui::CornerRadius::same(3), skin().bg4);
        let shown = ui
            .ctx()
            .animate_value_with_time(ui.make_persistent_id("import-k"), k, 0.4);
        let mut fill = r;
        fill.set_width((r.width() * shown).max(6.0));
        if !flat() {
            glow(p, fill, 3, accent(), 0.5);
        }
        gradient_rect(p, fill, 3, 1.0);
    });
}

fn human_bytes(b: u64) -> String {
    let mb = b as f64 / (1024.0 * 1024.0);
    if mb >= 1.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{:.0} KB", (b as f64 / 1024.0).max(1.0))
    }
}
