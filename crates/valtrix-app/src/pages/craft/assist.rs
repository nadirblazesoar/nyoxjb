// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Crafting assistant: an item from the game, the modifiers wanted on it and what to do
//! next — every way to a wanted modifier with its chance per use, the expected cost and
//! the risk for the other wanted modifiers, the whole craft played many times, and what
//! can roll on the item now.
//!
//! The same item is shown over the game by a hotkey (off by default): a compact card
//! in the overlay window, see [`peek_card`].
//!
//! All odds assume equal weights (`valtrix_craft::advice`) and are labelled as estimates.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use egui::{Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use valtrix_core::config::{AppConfig, Language};
use valtrix_craft::advice::{self, Advice, Gap, GoalStatus, Strategy, StrategyOpts, Way};
use valtrix_craft::craft::{check, preview};
use valtrix_craft::data::data;
use valtrix_craft::import::import_text;
use valtrix_craft::pool::{Family, PoolOdds, base_pool};
use valtrix_craft::rules::CurrencyTier;
use valtrix_craft::{Action, CraftItem, Goal, Rarity, Side, rules};
use valtrix_economy::Overview;
use valtrix_pricecheck::currency::format_amount;

use super::card::{self, ItemView};
use super::database::matches;
use super::goal::{self, GoalState};
use super::history::price_ex;
use super::palette::{self, blocked_text, family_label, pct};
use super::strings::{Ct, kind_short};
use super::{LastImport, fixed_columns};
use super::{buy, fit};
use crate::game_text as gt;
use crate::i18n::{Tr, fmt1, fmt2};
use crate::icons::Icons;
use crate::keys::Recorded;
use crate::theme::*;
use crate::widgets::*;

/// Runs of the whole craft.
const RUNS: u32 = 300;
/// Ways shown per wanted modifier.
const WAYS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SideFilter {
    All,
    Prefix,
    Suffix,
}

/// What the page needs from its owner.
pub struct Ctx<'a> {
    pub t: &'a Tr,
    pub s: &'a Ct,
    pub lang: Language,
    pub icons: &'a Icons,
    /// poe.ninja overviews with currency, essence and omen prices (whatever is loaded).
    pub prices: &'a [Arc<Overview>],
    pub prices_loading: bool,
    /// The trade source for a finished item's price (`None`: the built-in demo data).
    pub market: Option<Arc<dyn valtrix_pricecheck::market::MarketSource>>,
    pub league: &'a str,
    pub max_age_days: u32,
    /// The Path of Building engine and the saved build, when there is one.
    pub engine: &'a crate::engine::EngineService,
    pub xml: Option<Arc<str>>,
}

/// What the page asks its owner to do.
#[derive(Default)]
pub struct Out {
    /// Continue with this item in the simulator.
    pub to_sim: bool,
    pub cfg_changed: bool,
}

pub struct Assist {
    pub item: Option<CraftItem>,
    pub goals: GoalState,
    note: Option<LastImport>,
    /// Advice for the item, the goals and the prices it was made for.
    advice: Option<(u64, Arc<Advice>)>,
    side: SideFilter,
    search: String,
    /// Budget of the whole craft in exalted orbs (0: none).
    budget: f64,
    running: Option<(u64, Receiver<Option<Strategy>>)>,
    strategy: Option<(u64, Option<Strategy>)>,
    /// The next combination pressed becomes the in-game hotkey.
    recording: bool,
    /// Developer screenshots: play the whole craft once without a click.
    pub dev_run: bool,
    /// Developer screenshots: price the finished item and suggest for the build as well.
    pub dev_buy: bool,
    pub dev_fit: bool,
    buy: buy::Buy,
    fit: Option<fit::Fit>,
}

impl Default for Assist {
    fn default() -> Self {
        Self {
            item: None,
            goals: GoalState::default(),
            note: None,
            advice: None,
            side: SideFilter::All,
            search: String::new(),
            budget: 0.0,
            running: None,
            strategy: None,
            recording: false,
            dev_run: false,
            dev_buy: false,
            dev_fit: false,
            buy: buy::Buy::default(),
            fit: None,
        }
    }
}

impl Assist {
    pub fn recording(&self) -> bool {
        self.recording
    }

    pub fn stop_recording(&mut self) {
        self.recording = false;
    }

    /// Whether prices are worth asking for.
    pub fn wants_prices(&self) -> bool {
        self.item.is_some() && !self.goals.goals.is_empty()
    }

    /// Reads copied item text. Returns `true` when it became the item.
    pub fn import(&mut self, text: &str) -> bool {
        match import_text(text) {
            Ok(imp) => {
                self.goals.keep_for(imp.item.base);
                self.note = Some(LastImport::Ok {
                    mapped: imp.mapped,
                    unknown: imp.unknown,
                    plain: !imp.advanced,
                    unid: imp.unidentified,
                });
                self.item = Some(imp.item);
                self.strategy = None;
                self.running = None;
                self.fit = None;
                true
            }
            Err(e) => {
                self.note = Some(LastImport::Err(e));
                false
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, c: &Ctx, cfg: &mut AppConfig) -> Out {
        let mut out = Out::default();
        self.handle_paste(ui);
        if let Some((key, rx)) = &self.running
            && let Ok(result) = rx.try_recv()
        {
            self.strategy = Some((*key, result));
            self.running = None;
        }
        let (key, advice) = self.advice(c);
        let avail = ui.available_width();
        let gap = 12.0;
        if avail >= 800.0 {
            let left_w = (avail * 0.29).clamp(230.0, 300.0);
            let right_w = (avail * 0.29).clamp(230.0, 300.0);
            let mid_w = avail - left_w - right_w - gap * 2.0;
            fixed_columns(ui, &[left_w, mid_w, right_w], gap, |i, ui| match i {
                0 => self.left(ui, c, cfg, &mut out),
                1 => self.center(ui, c, key, &advice),
                _ => self.pool_card(ui, c),
            });
        } else {
            self.left(ui, c, cfg, &mut out);
            ui.add_space(gap);
            self.center(ui, c, key, &advice);
            ui.add_space(gap);
            self.pool_card(ui, c);
        }
        if self.recording {
            match crate::keys::record(ui) {
                Some(Recorded::Cancel) => self.recording = false,
                Some(Recorded::Combo(spec)) => {
                    self.recording = false;
                    if cfg.hotkeys.craft_assist != spec {
                        cfg.hotkeys.craft_assist = spec;
                        out.cfg_changed = true;
                    }
                }
                None => {}
            }
        }
        out
    }

    /// Ctrl+V outside text fields: item text becomes the item.
    fn handle_paste(&mut self, ui: &Ui) {
        if self.recording || ui.ctx().memory(|m| m.focused().is_some()) {
            return;
        }
        let pasted = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Paste(s) => Some(s.clone()),
                _ => None,
            })
        });
        if let Some(text) = pasted
            && valtrix_poe_data::parse_item(&text).is_ok()
        {
            self.import(&text);
        }
    }

    /// The advice, made again only when the item, the goals or the prices change.
    fn advice(&mut self, c: &Ctx) -> (u64, Arc<Advice>) {
        let Some(item) = &self.item else {
            return (0, Arc::new(Advice::default()));
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{item:?}{:?}", self.goals.goals).hash(&mut h);
        for o in c.prices {
            o.items.len().hash(&mut h);
            o.ex_per_div.to_bits().hash(&mut h);
        }
        let key = h.finish();
        if let Some((k, a)) = &self.advice
            && *k == key
        {
            return (key, a.clone());
        }
        let a = Arc::new(advice::advise(item, &self.goals.goals, &|name| {
            price_ex(c.prices, name)
        }));
        self.advice = Some((key, a.clone()));
        (key, a)
    }

    // -----------------------------------------------------------------------
    // Left: the item and the goals
    // -----------------------------------------------------------------------

    fn left(&mut self, ui: &mut Ui, c: &Ctx, cfg: &mut AppConfig, out: &mut Out) {
        let s = c.s;
        match &self.item {
            None => {
                card(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add_space(14.0);
                    ui.vertical_centered(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                        paint_icon(ui.painter(), r, Icon::Hammer, accent());
                        ui.add_space(6.0);
                        ui.label(sb(s.as_empty_title, 15.0).color(skin().text));
                        ui.add_space(4.0);
                        ui.label(RichText::new(s.as_empty_text).size(12.0).color(skin().text_dim));
                        ui.add_space(8.0);
                        if let Some(text) = paste_button(ui, s.as_paste) {
                            self.import(&text);
                        }
                    });
                    self.import_note(ui, s);
                    ui.add_space(10.0);
                });
            }
            Some(item) => {
                let view = ItemView {
                    item,
                    prev: None,
                    events: &[],
                    goals: &self.goals.goals,
                    on_build: &|_| None,
                };
                // The quality control of the card belongs to the simulator's history.
                let _ = card::item_card(ui, s, c.lang, c.icons, &view);
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(text) = paste_button(ui, s.as_paste) {
                        self.import(&text);
                    }
                    if ghost_button(ui, s.as_to_sim).clicked() {
                        out.to_sim = true;
                    }
                });
                self.import_note(ui, s);
            }
        }
        if let Some(item) = self.item.clone() {
            notes_card(ui, s, &item);
            ui.add_space(12.0);
            goal::goal_card(ui, s, c.lang, &item, &mut self.goals, false);
            ui.add_space(12.0);
            self.fit_card(ui, c, &item);
        }
        ui.add_space(12.0);
        self.hotkey_card(ui, c, cfg, out);
    }

    fn import_note(&self, ui: &mut Ui, s: &Ct) {
        let Some(note) = &self.note else {
            return;
        };
        let (text, color) = super::import_note_text(s, note);
        ui.add_space(6.0);
        ui.label(RichText::new(text).size(12.0).color(color));
    }

    fn hotkey_card(&mut self, ui: &mut Ui, c: &Ctx, cfg: &mut AppConfig, out: &mut Out) {
        let s = c.s;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.as_hotkey_title, 15.0).color(skin().text));
            ui.add_space(6.0);
            if toggle(ui, &mut cfg.craft.assist_hotkey, s.as_hotkey_on).changed() {
                out.cfg_changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if self.recording {
                    status_pill(ui, c.t.hotkey_press_prompt, accent());
                } else {
                    kbd(ui, &cfg.hotkeys.craft_assist);
                    if ghost_button(ui, c.t.btn_change).clicked() {
                        self.recording = true;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new(s.as_hotkey_hint).size(12.0).color(skin().text_faint));
        });
    }

    // -----------------------------------------------------------------------
    // Centre: what to do next
    // -----------------------------------------------------------------------

    fn center(&mut self, ui: &mut Ui, c: &Ctx, key: u64, advice: &Advice) {
        let s = c.s;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(sb(s.as_next_title, 15.0).color(skin().text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(s.odds_short).size(11.0).color(skin().text_faint))
                        .on_hover_text(s.odds_note);
                });
            });
            ui.add_space(6.0);
            let Some(item) = &self.item else {
                ui.label(RichText::new(s.as_next_no_item).size(12.5).color(skin().text_faint));
                return;
            };
            if self.goals.goals.is_empty() {
                ui.label(RichText::new(s.as_next_no_goals).size(12.5).color(skin().text_dim));
                return;
            }
            if advice.all_met() {
                ui.label(sb(s.as_all_met, 13.0).color(OK));
                return;
            }
            if let Some((g, way)) = advice.next() {
                caption(ui, s.as_best);
                ui.add_space(2.0);
                let label = goal_label(item, &self.goals.goals[g]);
                way_row(ui, s, way, Some(&label), true);
                ui.add_space(8.0);
            }
            for ga in &advice.goals {
                let goal = &self.goals.goals[ga.goal];
                goal_block(ui, s, item, goal, ga);
            }
            if c.prices_loading {
                ui.label(RichText::new(s.prices_loading).size(12.0).color(skin().text_faint));
            } else if c.prices.is_empty() {
                ui.label(RichText::new(s.as_prices_none).size(12.0).color(skin().text_faint));
            }
        });
        let Some(item) = self.item.clone() else {
            return;
        };
        ui.add_space(12.0);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.as_usable, 15.0).color(skin().text));
            ui.add_space(6.0);
            usable_row(ui, s, c.lang, &item);
        });
        if !self.goals.goals.is_empty() && !advice.all_met() && advice.next().is_some() {
            ui.add_space(12.0);
            self.strategy_card(ui, c, key, &item);
        }
        if !self.goals.goals.is_empty() {
            ui.add_space(12.0);
            // The craft played for this item, these goals and these prices, if it was.
            let craft = match &self.strategy {
                Some((k, Some(r))) if *k == key => Some(r.clone()),
                _ => None,
            };
            // The market's answer does not depend on the currency prices.
            let mut h = std::collections::hash_map::DefaultHasher::new();
            format!("{item:?}{:?}", self.goals.goals).hash(&mut h);
            let dev = std::mem::take(&mut self.dev_buy);
            self.buy.show(
                ui,
                s,
                h.finish(),
                &item,
                &self.goals.goals,
                craft.as_ref(),
                c.market.clone(),
                c.max_age_days,
                c.league,
                dev,
            );
        }
    }

    /// What the saved build gains from each modifier that can roll now; a row adds the
    /// modifier to the goal.
    fn fit_card(&mut self, ui: &mut Ui, c: &Ctx, item: &CraftItem) {
        let s = c.s;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{item:?}").hash(&mut h);
        let key = h.finish();
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.as_fit_title, 15.0).color(skin().text));
            let Some(xml) = &c.xml else {
                ui.add_space(4.0);
                ui.label(RichText::new(c.t.fit_no_build).size(12.0).color(skin().text_faint));
                return;
            };
            ui.label(RichText::new(s.as_fit_hint).size(12.0).color(skin().text_faint));
            ui.add_space(6.0);
            let current = self.fit.as_ref().filter(|f| f.key == key);
            let busy = current.is_some_and(|f| !f.done());
            let start = ui
                .add_enabled_ui(!busy, |ui| ghost_button(ui, s.as_fit_btn))
                .inner
                .clicked()
                || (self.dev_fit && current.is_none());
            if start {
                self.dev_fit = false;
                let odds = natural_action(item)
                    .and_then(|a| preview(item, a, &[]).ok())
                    .and_then(|p| p.adds);
                let families: Vec<(&'static Family, u32, f64)> = pool_rows(item, odds.as_ref())
                    .iter()
                    .filter_map(|r| Some((r.family, r.cap, r.share?)))
                    .collect();
                self.fit = Some(fit::Fit::new(key, item, &families));
            }
            let Some(f) = self.fit.as_mut().filter(|f| f.key == key) else {
                return;
            };
            if !f.done() {
                // The engine stays while its answers are being collected.
                c.engine.touch();
                f.step(c.engine, xml);
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(13.0).color(accent()));
                    ui.label(
                        RichText::new(fmt2(s.as_fit_running_fmt, f.asked(), f.total))
                            .size(12.0)
                            .color(skin().text_dim),
                    );
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
                return;
            }
            if let Some(e) = &f.failed {
                ui.label(RichText::new(fmt1(c.t.fit_failed_fmt, e)).size(12.0).color(DANGER));
                return;
            }
            if f.total == 0 {
                ui.label(RichText::new(s.as_fit_no_slot).size(12.0).color(WARN));
                return;
            }
            let rows: Vec<fit::Row> = f.rows.iter().filter(|r| r.score() >= 0.1).take(8).cloned().collect();
            if rows.is_empty() {
                ui.label(RichText::new(s.as_fit_none).size(12.0).color(skin().text_dim));
                return;
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            for row in &rows {
                let fam = row.family;
                let at = self
                    .goals
                    .goals
                    .iter()
                    .position(|g| g.family == fam.key && g.side == fam.side);
                if fit_row(ui, s, row, at.is_some()) {
                    match at {
                        Some(i) => {
                            self.goals.goals.remove(i);
                        }
                        None => {
                            self.goals.add(fam);
                            // A tier the item level cannot give would never be reached.
                            if let Some(g) = self.goals.goals.last_mut() {
                                g.max_tier = g.max_tier.max(row.cap);
                            }
                        }
                    }
                }
            }
        });
    }

    fn strategy_card(&mut self, ui: &mut Ui, c: &Ctx, key: u64, item: &CraftItem) {
        let s = c.s;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.as_strategy_title, 15.0).color(skin().text));
            ui.label(RichText::new(s.as_strategy_hint).size(12.0).color(skin().text_faint));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(s.as_budget).size(12.0).color(skin().text_dim));
                ui.add(egui::DragValue::new(&mut self.budget).range(0.0..=1.0e6).speed(1.0));
            });
            ui.add_space(6.0);
            if std::mem::take(&mut self.dev_run) {
                self.start_strategy(ui.ctx(), c, key, item);
            }
            let busy = self.running.is_some();
            ui.horizontal(|ui| {
                let label = fmt1(s.as_strategy_btn_fmt, RUNS);
                if ui
                    .add_enabled_ui(!busy, |ui| primary_button(ui, &label))
                    .inner
                    .clicked()
                {
                    self.start_strategy(ui.ctx(), c, key, item);
                }
                if busy {
                    ui.add(egui::Spinner::new().size(14.0).color(accent()));
                    ui.label(RichText::new(s.as_strategy_running).size(12.0).color(skin().text_dim));
                }
            });
            // A result made for another item, other goals or other prices is not shown.
            match &self.strategy {
                Some((k, Some(r))) if *k == key => {
                    ui.add_space(8.0);
                    strategy_result(ui, s, r);
                }
                Some((k, None)) if *k == key => {
                    ui.add_space(8.0);
                    ui.label(RichText::new(s.as_st_no_way).size(12.0).color(WARN));
                }
                _ => {}
            }
        });
    }

    fn start_strategy(&mut self, ctx: &egui::Context, c: &Ctx, key: u64, item: &CraftItem) {
        // The worker gets a copy of the prices it needs: every currency, omen and essence.
        let names = rules()
            .currencies
            .iter()
            .map(|c| c.name.as_str())
            .chain(rules().omens.iter().map(|o| o.name.as_str()))
            .chain(data().essences.iter().map(|e| e.name.as_str()));
        let prices: HashMap<&'static str, f64> = names.filter_map(|n| price_ex(c.prices, n).map(|p| (n, p))).collect();
        let (item, goals) = (item.clone(), self.goals.goals.clone());
        let opts = StrategyOpts {
            runs: RUNS,
            budget_ex: (self.budget > 0.0).then_some(self.budget),
            ..StrategyOpts::default()
        };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("craft-strategy".into())
            .spawn(move || {
                let result = advice::strategy(&item, &goals, &|n| prices.get(n).copied(), opts);
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        if spawned.is_ok() {
            self.running = Some((key, rx));
            self.strategy = None;
        }
    }

    // -----------------------------------------------------------------------
    // Right: what can roll
    // -----------------------------------------------------------------------

    fn pool_card(&mut self, ui: &mut Ui, c: &Ctx) {
        let s = c.s;
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.as_pool_title, 15.0).color(skin().text));
            let Some(item) = self.item.clone() else {
                ui.add_space(4.0);
                ui.label(RichText::new(s.as_next_no_item).size(12.5).color(skin().text_faint));
                return;
            };
            let via = natural_action(&item);
            let odds = via.and_then(|a| preview(&item, a, &[]).ok()).and_then(|p| p.adds);
            match (via, &odds) {
                (Some(a), Some(_)) => {
                    ui.label(
                        RichText::new(fmt1(s.as_pool_via_fmt, gt::name(a.name())))
                            .size(12.0)
                            .color(skin().text_faint),
                    )
                    .on_hover_text(s.odds_note);
                }
                _ => {
                    ui.label(RichText::new(s.as_pool_none).size(12.0).color(WARN));
                }
            }
            ui.add_space(6.0);
            segmented(
                ui,
                &mut self.side,
                &[
                    (SideFilter::All, s.as_pool_all),
                    (SideFilter::Prefix, s.db_prefixes),
                    (SideFilter::Suffix, s.db_suffixes),
                ],
            );
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(s.goal_search)
                    .desired_width(ui.available_width())
                    .margin(vec2(8.0, 5.0)),
            );
            ui.add_space(4.0);
            let needle = self.search.trim().to_lowercase();
            let rows = pool_rows(&item, odds.as_ref());
            let mut toggle_goal = None;
            ScrollArea::vertical()
                .id_salt("craft-assist-pool")
                .max_height(560.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let mut any = false;
                    for row in &rows {
                        let f = row.family;
                        let side_ok = match self.side {
                            SideFilter::All => true,
                            SideFilter::Prefix => f.side == Side::Prefix,
                            SideFilter::Suffix => f.side == Side::Suffix,
                        };
                        if !side_ok || !matches(f, &needle, c.lang) {
                            continue;
                        }
                        any = true;
                        let wanted = self.goals.goals.iter().any(|g| g.family == f.key && g.side == f.side);
                        if pool_row(ui, s, row, wanted) {
                            toggle_goal = Some(row);
                        }
                    }
                    if !any {
                        ui.label(RichText::new(s.db_no_match).size(12.0).color(skin().text_faint));
                    }
                });
            if let Some(row) = toggle_goal {
                let f = row.family;
                let goals = &mut self.goals.goals;
                match goals.iter().position(|g| g.family == f.key && g.side == f.side) {
                    Some(i) => {
                        goals.remove(i);
                    }
                    None => {
                        self.goals.add(f);
                        // A tier the item level cannot give would never be reached.
                        if let Some(g) = self.goals.goals.last_mut() {
                            g.max_tier = g.max_tier.max(row.cap);
                        }
                    }
                }
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Pieces shared with the overlay card
// ---------------------------------------------------------------------------

/// The currency a new modifier would come from now.
fn natural_action(item: &CraftItem) -> Option<Action> {
    let open = item.open(Side::Prefix) + item.open(Side::Suffix) > 0;
    let id = match item.rarity {
        Rarity::Normal => "transmute",
        Rarity::Magic if open => "aug",
        Rarity::Magic => "regal",
        Rarity::Rare if open => "exalt",
        Rarity::Rare => "chaos",
    };
    Action::currency_id(id).filter(|a| check(item, *a, &[]).is_ok())
}

struct PoolRow {
    family: &'static Family,
    /// Chance (0..1) per use of the natural currency; `None`: cannot be added now.
    share: Option<f64>,
    /// The best tier the item level allows.
    cap: u32,
    cap_unlock: Option<u32>,
}

/// Families that roll at this item level: the ones that can come now first, most
/// likely first.
fn pool_rows(item: &CraftItem, odds: Option<&PoolOdds>) -> Vec<PoolRow> {
    let mut rows: Vec<PoolRow> = base_pool(item.base)
        .families
        .iter()
        .filter_map(|f| {
            let (cap, cap_unlock) = advice::tier_cap(f, item.ilvl)?;
            let share = odds.and_then(|o| {
                o.families
                    .iter()
                    .find(|x| std::ptr::eq(x.family, f))
                    .map(|x| o.share(x.count))
            });
            Some(PoolRow {
                family: f,
                share,
                cap,
                cap_unlock,
            })
        })
        .collect();
    rows.sort_by(|a, b| b.share.unwrap_or(-1.0).total_cmp(&a.share.unwrap_or(-1.0)));
    rows
}

/// "+9.2% DPS", "+3% EHP", or both when the smaller one is at least 1%.
fn gain_text(dps: f64, ehp: f64, ehp_word: &str) -> String {
    let part = |v: f64, word: &str| {
        let sign = if v < 0.0 { "−" } else { "+" };
        if v.abs() < 10.0 {
            format!("{sign}{:.1}% {word}", v.abs())
        } else {
            format!("{sign}{:.0}% {word}", v.abs())
        }
    };
    match (dps.abs() >= 1.0, ehp.abs() >= 1.0) {
        (true, true) => format!("{} · {}", part(dps, "DPS"), part(ehp, ehp_word)),
        (false, true) => part(ehp, ehp_word),
        (true, false) => part(dps, "DPS"),
        (false, false) if dps.abs() >= ehp.abs() => part(dps, "DPS"),
        (false, false) => part(ehp, ehp_word),
    }
}

/// A modifier with what it gives the build and its chance per use; true when clicked.
fn fit_row(ui: &mut Ui, s: &Ct, row: &fit::Row, wanted: bool) -> bool {
    let f = row.family;
    let w = ui.available_width();
    let g = ui.painter().layout(
        family_label(f),
        FontId::proportional(12.0),
        Color32::PLACEHOLDER,
        (w - 26.0).max(60.0),
    );
    let (r, resp) = ui.allocate_exact_size(vec2(w, g.size().y + 24.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(r, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
    }
    let side = Rect::from_center_size(pos2(r.left() + 11.0, r.top() + 12.0), vec2(15.0, 15.0));
    p.rect_filled(
        side,
        CornerRadius::same(4),
        if wanted { OK.gamma_multiply(0.18) } else { skin().bg4 },
    );
    p.text(
        side.center(),
        Align2::CENTER_CENTER,
        if f.side == Side::Prefix { "P" } else { "S" },
        semibold(11.0),
        if wanted { OK } else { accent_hi() },
    );
    let name = if wanted {
        OK
    } else {
        lerp_color(skin().text_dim, skin().text, h)
    };
    let gh = g.size().y;
    p.galley(pos2(r.left() + 24.0, r.top() + 4.0), g, name);
    p.text(
        pos2(r.left() + 24.0, r.top() + 4.0 + gh + 8.0),
        Align2::LEFT_CENTER,
        gain_text(row.dps, row.ehp, s.as_fit_ehp),
        semibold(12.0),
        if row.score() >= 0.0 { OK } else { DANGER },
    );
    p.text(
        pos2(r.right() - 2.0, r.top() + 4.0 + gh + 8.0),
        Align2::RIGHT_CENTER,
        pct(row.share),
        FontId::proportional(12.0),
        skin().text_faint,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(if wanted { s.as_fit_remove_tip } else { s.as_fit_add_tip })
        .clicked()
}

/// One family; true when clicked.
fn pool_row(ui: &mut Ui, s: &Ct, row: &PoolRow, wanted: bool) -> bool {
    let f = row.family;
    let label = family_label(f);
    let w = ui.available_width();
    let right_w = 78.0;
    let g = ui.painter().layout(
        label.clone(),
        FontId::proportional(12.0),
        Color32::PLACEHOLDER,
        (w - 26.0 - right_w).max(60.0),
    );
    let (r, resp) = ui.allocate_exact_size(vec2(w, g.size().y + 8.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let color = if wanted {
        OK
    } else if row.share.is_none() {
        skin().text_faint
    } else {
        lerp_color(skin().text_dim, skin().text, h)
    };
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(r, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
    }
    let side = Rect::from_center_size(pos2(r.left() + 11.0, r.center().y), vec2(15.0, 15.0));
    p.rect_filled(
        side,
        CornerRadius::same(4),
        if wanted { OK.gamma_multiply(0.18) } else { skin().bg4 },
    );
    let mark = if f.side == Side::Prefix { "P" } else { "S" };
    p.text(
        side.center(),
        Align2::CENTER_CENTER,
        mark,
        semibold(11.0),
        if wanted { OK } else { accent_hi() },
    );
    p.galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, color);
    // Share, and the best tier this item level gives when it is not the first.
    let share = row.share.map_or_else(|| "—".to_owned(), pct);
    p.text(
        pos2(r.right() - 2.0, r.center().y),
        Align2::RIGHT_CENTER,
        share,
        semibold(12.0),
        if row.share.is_some() {
            skin().text
        } else {
            skin().text_faint
        },
    );
    if row.cap > 1 {
        p.text(
            pos2(r.right() - 44.0, r.center().y),
            Align2::RIGHT_CENTER,
            format!("T{}", row.cap),
            semibold(11.0),
            WARN,
        );
    }
    let best = f.mods.get(row.cap as usize - 1).copied().unwrap_or(f.mods[0]);
    let mut tip = format!("{label}\nT{}: {}", row.cap, gt::stat_string(data().m(best).render(&[])));
    if let Some(lvl) = row.cap_unlock {
        tip = format!("{tip}\n{}", fmt2(s.as_pool_cap_fmt, row.cap, lvl));
    }
    tip = format!("{tip}\n{}", if wanted { s.goal_remove } else { s.as_pool_add_tip });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
        .clicked()
}

/// A chip that never wraps its text: in a wrapping row it moves to the next line whole.
fn tag(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(11.0), fg);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(R_SM), bg);
    p.galley(pos2(r.left() + 7.0, r.center().y - g.size().y / 2.0), g, fg);
    resp
}

/// The basic orbs as chips: lit when usable now, with the reason when not.
fn usable_row(ui: &mut Ui, s: &Ct, lang: Language, item: &CraftItem) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        for (i, c) in rules().currencies.iter().enumerate() {
            if c.tier != CurrencyTier::Orb {
                continue;
            }
            let label = kind_short(palette::kind_key(c.kind), lang);
            match check(item, Action::Currency(i), &[]) {
                Ok(()) => tag(ui, label, OK, OK.gamma_multiply(0.14)).on_hover_text(format!(
                    "{}\n{}",
                    gt::name(&c.name),
                    palette::kind_desc(s, c.kind)
                )),
                Err(b) => tag(ui, label, skin().text_faint, skin().bg3).on_hover_text(format!(
                    "{}\n{}",
                    gt::name(&c.name),
                    blocked_text(s, b)
                )),
            };
        }
    });
}

/// What the item level caps and what is not modelled on this item.
fn notes(s: &Ct, item: &CraftItem) -> Vec<(String, Color32)> {
    let a = advice::assess(item);
    let pool = base_pool(item.base);
    let mut out = Vec::new();
    for m in &a.mods {
        let (Some(cap), Some(unlock), Some((tier, _))) = (m.cap, m.cap_unlock, m.tier) else {
            continue;
        };
        // Worth a line only when the modifier already sits at the cap.
        if tier > cap {
            continue;
        }
        let Some(f) = item.affixes[m.affix].id.and_then(|id| pool.family_of(id)) else {
            continue;
        };
        out.push((
            format!("{}: {}", family_label(f), fmt2(s.as_cap_fmt, cap, unlock)),
            skin().text_dim,
        ));
    }
    for g in a.gaps {
        let text = match g {
            Gap::Desecrated => s.as_gap_desecrated,
            Gap::Sockets => s.as_gap_sockets,
            Gap::UnknownMods => s.as_gap_unknown,
        };
        out.push((text.to_owned(), WARN));
    }
    out
}

fn notes_card(ui: &mut Ui, s: &Ct, item: &CraftItem) {
    let lines = notes(s, item);
    if lines.is_empty() {
        return;
    }
    ui.add_space(12.0);
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(sb(s.as_notes, 15.0).color(skin().text));
        ui.add_space(4.0);
        for (text, color) in lines {
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).wrap());
        }
    });
}

fn goal_label(item: &CraftItem, g: &Goal) -> String {
    g.family(item.base).map_or_else(|| g.family.clone(), family_label)
}

fn way_name(w: &Way) -> String {
    let mut name = gt::name(w.action.name()).to_owned();
    for &o in &w.omens {
        name.push_str(" + ");
        name.push_str(gt::name(&rules().omens[o].name));
    }
    name
}

fn action_icon(ui: &mut Ui, a: Action, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let p = ui.painter();
    match a {
        Action::Currency(i) => match palette::kind_currency(rules().currencies[i].kind) {
            Some(c) => currency_icon(p, r, c),
            None => paint_icon(p, r.shrink(3.0), Icon::Hammer, MOD_FRACTURED),
        },
        Action::Essence(i) => {
            let col = palette::essence_color(&data().essences[i].family);
            p.circle_filled(r.center(), size * 0.34, col.gamma_multiply(0.3));
            p.circle_stroke(r.center(), size * 0.34, egui::Stroke::new(1.4, col));
        }
    }
}

/// One way: what to use, the chance per use, how many uses and what it costs.
fn way_row(ui: &mut Ui, s: &Ct, w: &Way, goal: Option<&str>, best: bool) {
    let frame = egui::Frame::new()
        .fill(if best {
            accent().gamma_multiply(0.07)
        } else {
            skin().bg2
        })
        .stroke(egui::Stroke::new(
            1.0,
            if best {
                accent().gamma_multiply(0.45)
            } else {
                skin().border_soft
            },
        ))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(egui::Margin::symmetric(8, 6));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            action_icon(ui, w.action, 24.0);
            let chance_w = 58.0;
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.set_width((ui.available_width() - chance_w).max(80.0));
                ui.add(egui::Label::new(sb(way_name(w), 12.5).color(skin().text)).wrap());
                if let Some(g) = goal {
                    ui.add(
                        egui::Label::new(RichText::new(fmt1(s.as_for_fmt, g)).size(12.0).color(MOD_EXPLICIT)).wrap(),
                    );
                }
                let mut parts = Vec::new();
                match w.tries {
                    None => {
                        parts.push(fmt1(s.as_uses_fmt, format!("{:.0}", w.uses().ceil())));
                        if let Some(c) = w.cost_ex() {
                            parts.push(fmt1(s.as_cost_fmt, format_amount(c)));
                        }
                    }
                    Some(n) => {
                        if n > 1 {
                            parts.push(fmt1(s.as_tries_fmt, n));
                        }
                        if let Some(u) = w.unit_ex {
                            parts.push(fmt1(s.as_unit_fmt, format_amount(u)));
                        }
                    }
                }
                if !w.exact {
                    parts.push(s.as_approx.to_owned());
                }
                ui.add(egui::Label::new(RichText::new(parts.join("  ·  ")).size(12.0).color(skin().text_dim)).wrap());
                if w.lose >= 0.001 {
                    ui.label(RichText::new(fmt1(s.as_risk_fmt, pct(w.lose))).size(12.0).color(WARN));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(sb(pct(w.chance), 16.0).color(if w.chance >= 0.999 { OK } else { skin().text }))
                    .on_hover_text(s.as_chance_tip);
            });
        });
    });
}

/// A wanted modifier: where it stands and its best ways.
fn goal_block(ui: &mut Ui, s: &Ct, item: &CraftItem, goal: &Goal, ga: &advice::GoalAdvice) {
    let label = goal_label(item, goal);
    let (status, color) = match ga.status {
        GoalStatus::Met => (s.as_st_met.to_owned(), OK),
        GoalStatus::Open if ga.ways.is_empty() => (s.as_st_no_way.to_owned(), WARN),
        GoalStatus::Open => (String::new(), skin().text_dim),
        GoalStatus::WorseTier { tier, .. } => (fmt1(s.as_st_worse_fmt, tier), WARN),
        GoalStatus::SideFull if goal.side == Side::Prefix => (s.as_st_full_prefix.to_owned(), WARN),
        GoalStatus::SideFull => (s.as_st_full_suffix.to_owned(), WARN),
        GoalStatus::NeedsItemLevel(n) => (fmt1(s.as_st_ilvl_fmt, n), DANGER),
        GoalStatus::NotOnBase => return,
    };
    ui.add_space(4.0);
    ui.add(
        egui::Label::new(sb(label, 12.5).color(if ga.status == GoalStatus::Met { OK } else { MOD_EXPLICIT })).wrap(),
    );
    if !status.is_empty() {
        ui.add(egui::Label::new(RichText::new(status).size(12.0).color(color)).wrap());
    }
    ui.add_space(3.0);
    for w in ga.ways.iter().take(WAYS) {
        way_row(ui, s, w, None, false);
        ui.add_space(3.0);
    }
    if ga.ways.len() > WAYS {
        ui.label(
            RichText::new(fmt1(s.as_more_fmt, ga.ways.len() - WAYS))
                .size(11.0)
                .color(skin().text_faint),
        );
    }
    ui.add_space(4.0);
}

fn strategy_result(ui: &mut Ui, s: &Ct, r: &Strategy) {
    let color = if r.success >= 0.9 {
        OK
    } else if r.success >= 0.5 {
        WARN
    } else {
        DANGER
    };
    ui.label(sb(fmt1(s.as_success_fmt, pct(r.success)), 14.0).color(color));
    if r.success <= 0.0 {
        return;
    }
    ui.label(
        RichText::new(fmt2(s.as_uses_stat_fmt, r.median_uses, r.p90_uses))
            .size(12.5)
            .color(skin().text),
    )
    .on_hover_text(s.as_stat_tip);
    if let (Some(m), Some(p)) = (r.median_ex, r.p90_ex) {
        ui.label(
            RichText::new(fmt2(s.as_cost_stat_fmt, format_amount(m), format_amount(p)))
                .size(12.5)
                .color(skin().text),
        )
        .on_hover_text(s.as_stat_tip);
    }
    if !r.spent.is_empty() {
        ui.add_space(4.0);
        caption(ui, s.as_spent_avg);
        for (name, n) in r.spent.iter().take(5) {
            ui.label(
                RichText::new(format!("{} × {}", format_amount(*n), gt::name(name)))
                    .size(12.0)
                    .color(skin().text_dim),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Over the game
// ---------------------------------------------------------------------------

/// Colour of the item's rarity (the overlay's top light).
pub fn peek_color(item: &CraftItem) -> Color32 {
    if item.corrupted {
        DANGER
    } else {
        card::rarity_color(item.rarity)
    }
}

/// Title and subtitle of the overlay card.
pub fn peek_title(item: &CraftItem) -> (String, Option<String>) {
    let base = gt::name(item.base_name()).to_owned();
    match item.name.as_deref().filter(|_| item.rarity == Rarity::Rare) {
        Some(name) => (name.to_owned(), Some(base)),
        None => (base, None),
    }
}

/// The compact card shown over the game: tiers, what can be used, what can roll.
/// Returns `true` when "Open in Valtrix" was clicked.
pub fn peek_card(ui: &mut Ui, s: &Ct, lang: Language, item: &CraftItem) -> bool {
    let pool = base_pool(item.base);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        tag(ui, card::rarity_name(s, item.rarity), peek_color(item), skin().bg3);
        tag(ui, &fmt1(s.ilvl_fmt, item.ilvl), skin().text_dim, skin().bg3);
        let (p, sfx) = item.limits();
        tag(
            ui,
            &fmt2(s.prefixes_fmt, item.count(Side::Prefix), p),
            skin().text_dim,
            skin().bg3,
        );
        tag(
            ui,
            &fmt2(s.suffixes_fmt, item.count(Side::Suffix), sfx),
            skin().text_dim,
            skin().bg3,
        );
        if item.corrupted {
            tag(ui, s.corrupted, DANGER, DANGER.gamma_multiply(0.14));
        }
    });
    ui.add_space(8.0);
    if item.affixes.is_empty() {
        ui.label(RichText::new(s.no_affixes).size(12.0).color(skin().text_faint));
    }
    for m in &item.affixes {
        let tier = m.id.and_then(|id| pool.tier(id));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (r, _) = ui.allocate_exact_size(vec2(26.0, 18.0), Sense::hover());
            let (text, color) = match tier {
                Some((t, of)) => (format!("T{t}"), card::tier_color(t, of)),
                None => ("?".to_owned(), skin().text_faint),
            };
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(4), color.gamma_multiply(0.16));
            p.text(r.center(), Align2::CENTER_CENTER, text, semibold(11.0), color);
            let color = if m.id.is_none() {
                skin().text_faint
            } else if m.fractured {
                MOD_FRACTURED
            } else if m.desecrated {
                MOD_DESECRATED
            } else {
                MOD_EXPLICIT
            };
            if let Some(q) = m.roll_quality() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    roll_meter(ui, q).on_hover_text(s.roll_tip);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(gt::stat_string(m.text())).size(12.5).color(color)).wrap(),
                        );
                    });
                });
            } else {
                ui.add(egui::Label::new(RichText::new(gt::stat_string(m.text())).size(12.5).color(color)).wrap());
            }
        });
    }
    for (text, color) in notes(s, item) {
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).wrap());
    }
    ui.add_space(8.0);
    caption(ui, s.as_usable);
    ui.add_space(2.0);
    usable_row(ui, s, lang, item);
    let via = natural_action(item);
    if let Some((a, odds)) = via.and_then(|a| Some((a, preview(item, a, &[]).ok()?.adds?))) {
        ui.add_space(8.0);
        caption(ui, s.as_pool_title);
        ui.label(
            RichText::new(fmt1(s.as_pool_via_fmt, gt::name(a.name())))
                .size(11.0)
                .color(skin().text_faint),
        );
        ui.label(
            RichText::new(fmt2(s.split_fmt, odds.prefixes, odds.suffixes))
                .size(11.0)
                .color(skin().text_faint),
        );
        for f in odds.families.iter().take(8) {
            palette::share_row(ui, &family_label(f.family), odds.share(f.count), MOD_EXPLICIT);
        }
    }
    ui.add_space(6.0);
    ui.label(RichText::new(s.odds_note).size(11.0).color(skin().text_faint));
    ui.add_space(8.0);
    icon_text_button(ui, Icon::Hammer, s.peek_open, true).clicked()
}
