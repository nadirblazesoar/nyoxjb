// free signals: https://194-242-56-10.sslip.io/m/gh
//! Price card: the overlay's content. Pure UI over [`Shared`]; no platform code.

pub(crate) mod exchange;
mod explain;
mod filters;
pub(crate) mod for_build;
pub mod format;
mod game;
mod item_info;
mod listings;
mod minimal;

use std::time::Duration;

use egui::{Align, Layout, RichText, Sense, Spinner, Ui, vec2};
use valtrix_core::config::{DisplayCurrency, OverlayStyle};
use valtrix_poe_data::ParseWarning;
use valtrix_poe_data::trade_data;
use valtrix_pricecheck::currency::{Currency, Rates, most_common};
use valtrix_pricecheck::session::Phase;
use valtrix_pricecheck::valuation::{Confidence, StepKind, ValuationResult};

use crate::i18n::{Tr, currency_name, data_lang, fmt1, fmt2};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

#[derive(Debug, Clone, PartialEq)]
pub enum CardAction {
    Close,
    TogglePin,
    StartDrag,
    /// Open the item in the crafting assistant (the hub window).
    Craft,
    /// Open the Price Checker settings (the hub window).
    Settings,
}

pub fn confidence_text(t: &Tr, c: Confidence) -> &'static str {
    match c {
        Confidence::High => t.conf_high,
        Confidence::Medium => t.conf_medium,
        Confidence::Low => t.conf_low,
        Confidence::Insufficient => t.conf_insufficient,
    }
}

pub fn step_text(t: &Tr, k: StepKind) -> &'static str {
    match k {
        StepKind::Exact => t.step_exact,
        StepKind::Relaxed => t.step_relaxed,
        StepKind::Core => t.step_core,
    }
}

pub fn forced_currency(d: DisplayCurrency) -> Option<Currency> {
    match d {
        DisplayCurrency::Auto => None,
        DisplayCurrency::Exalted => Some(Currency::Exalted),
        DisplayCurrency::Chaos => Some(Currency::Chaos),
        DisplayCurrency::Divine => Some(Currency::Divine),
    }
}

/// The currency chosen by the user: on this card, else in the settings. `None` also when
/// its rate is not known.
fn chosen_currency(sh: &Shared, r: &ValuationResult) -> Option<Currency> {
    sh.overlay
        .currency
        .or_else(|| forced_currency(sh.config.price_check.display_currency))
        .filter(|c| r.rates.rate(*c) > 0.0)
}

/// The currency of the prices on the card: the chosen one, else the one the similar
/// items are listed in.
fn price_currency(sh: &Shared, r: &ValuationResult) -> Currency {
    chosen_currency(sh, r).unwrap_or_else(|| {
        let used = r.listings.iter().filter(|s| s.excluded.is_none());
        let listed = most_common(used.map(|s| s.listing.price.currency));
        let ex = r.estimate.map(|e| e.mid_ex).or(r.median_listed_ex).unwrap_or(0.0);
        r.rates.display_as_listed(ex, listed)
    })
}

/// The currencies the price `ex` can be shown in: the main ones and those similar items
/// are listed in. One that would read "0.00" is left out.
fn currency_choices(r: &ValuationResult, ex: f64) -> Vec<Currency> {
    let listed = |c: &Currency| {
        r.listings
            .iter()
            .any(|s| s.excluded.is_none() && s.listing.price.currency == *c)
    };
    let others = Currency::ALL.into_iter().filter(|c| !Currency::MAIN.contains(c));
    Currency::MAIN
        .into_iter()
        .chain(others.filter(listed))
        .filter(|c| {
            let amount = r.rates.from_exalted(ex, *c);
            amount.is_finite() && amount >= 0.005
        })
        .collect()
}

/// The price in one more currency; a click shows the whole card in it.
fn currency_option(ui: &mut Ui, t: &Tr, rates: &Rates, ex: f64, cur: Currency) -> bool {
    let (amount, _) = price_parts(rates, ex, Some(cur));
    let frame = egui::Frame::new()
        .corner_radius(egui::CornerRadius::same(R_SM))
        .inner_margin(egui::Margin::symmetric(8, 3));
    let mut frame = frame.begin(ui);
    money(&mut frame.content_ui, &amount, cur, 12.0, skin().text_dim, None);
    let resp = frame.allocate_space(ui).interact(Sense::click());
    frame.frame = frame
        .frame
        .fill(if resp.hovered() { skin().bg4 } else { skin().bg3 })
        .stroke(egui::Stroke::new(
            1.0,
            if resp.hovered() {
                accent().gamma_multiply(0.6)
            } else {
                skin().border
            },
        ));
    frame.paint(ui);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(fmt1(t.show_in_fmt, currency_name(t, cur)))
        .clicked()
}

/// Item class in the interface language (official trade category label).
pub fn class_label(sh: &Shared, class: &str) -> String {
    if class == "Stackable Currency" {
        return crate::i18n::category_label(valtrix_economy::Category::Currency, sh.config.general.language).to_owned();
    }
    trade_data::category_for_class(class)
        .and_then(|c| trade_data::category_label(c, data_lang(sh.config.general.language)))
        .map_or_else(|| class.to_owned(), str::to_owned)
}

/// Renders the whole card. Returns window-level actions for the overlay host.
/// Card body (scrolls). The title bar is [`header`], drawn above the scroll area.
pub fn show(ui: &mut Ui, sh: &mut Shared, t: &Tr) -> Vec<CardAction> {
    open_listings_on_new_check(ui, sh);
    match sh.config.overlay.style {
        OverlayStyle::Detailed => {}
        OverlayStyle::Compact => return show_compact(ui, sh, t),
        OverlayStyle::Minimal => return minimal::show(ui, sh, t),
        OverlayStyle::Game => {
            return match sh.session.item.clone() {
                Some(item) => game::show(ui, sh, t, &item),
                None => {
                    no_item(ui, sh, t);
                    Vec::new()
                }
            };
        }
    }
    let actions = Vec::new();
    chips(ui, sh, t);

    let Some(item) = sh.session.item.clone() else {
        no_item(ui, sh, t);
        return actions;
    };

    item_info::show(ui, t, &item);

    if !sh.session.warnings.is_empty() {
        ui.add_space(6.0);
        let text = sh
            .session
            .warnings
            .iter()
            .map(|w| format!("• {}", warning_text(t, w)))
            .collect::<Vec<_>>()
            .join("\n");
        banner(ui, WARN, t.warnings_title, &text);
    }

    ui.add_space(10.0);
    // Without the estimate one line is enough; a failed check still explains itself.
    if sh.config.price_check.show_estimate || matches!(sh.session.phase, Phase::Failed(_) | Phase::Unsupported) {
        hero(ui, sh, t);
    } else {
        price_line(ui, sh, t, PriceLine::Card);
    }
    ui.add_space(10.0);
    if sh.session.phase == Phase::Unsupported && exchange::actions(ui, sh, t) {
        return actions; // an exchange item has no mods or listings
    }
    action_row(ui, sh, t);
    ui.add_space(12.0);

    // What the item gives the saved Path of Building build; closed until asked for.
    if let Some((xml, text)) = for_build::target(sh, &item) {
        section(ui, "sec-build", t.fit_title, None, false, |ui| {
            for_build::show(ui, sh, t, &xml, &text);
        });
    }

    let stat_count = sh.session.filters.as_ref().map_or(0, |f| f.stats.len());
    let enabled = sh.session.filters.as_ref().map_or(0, |f| f.enabled_stats().count());
    section(
        ui,
        "sec-mods",
        t.section_mods,
        Some(format!("{enabled}/{stat_count}")),
        true,
        |ui| {
            filters::show(ui, sh, t, &item);
        },
    );
    if let Some(result) = sh.session.listings_view().cloned() {
        let partial = is_partial(sh);
        let mut more = false;
        section(
            ui,
            "sec-listings",
            t.section_listings,
            Some(listings_badge(&result, partial)),
            true,
            |ui| {
                more = listings::show(ui, sh, t, &result, listings::Table::Full);
            },
        );
        if more {
            sh.session.load_more();
        }
        if !partial {
            if sh.config.price_check.show_estimate {
                section(ui, "sec-explain", t.section_explain, None, false, |ui| {
                    explain::show(ui, sh, t, &result);
                });
            }
            footer(ui, sh, t, &result);
        }
    }
    actions
}

/// Every new check opens the listings (a section closed by hand stays closed only
/// until the next check).
fn open_listings_on_new_check(ui: &Ui, sh: &Shared) {
    let generation = sh.session.generation();
    let key = egui::Id::unique("card-listings-generation");
    if ui.ctx().data(|d| d.get_temp::<u64>(key)) != Some(generation) {
        ui.ctx().data_mut(|d| d.insert_temp(key, generation));
        set_section_open(ui, "sec-listings", true);
        set_section_open(ui, "sec-listings-compact", true);
    }
}

/// True while the listings shown come from the running check (no estimate yet).
fn is_partial(sh: &Shared) -> bool {
    matches!(sh.session.phase, Phase::Searching { .. }) && sh.session.partial.is_some()
}

/// "used / listed", or just the count while the check is still running.
fn listings_badge(r: &ValuationResult, partial: bool) -> String {
    if partial {
        r.listings.len().to_string()
    } else {
        format!("{} / {}", r.analogs_used, r.listings.len())
    }
}

/// Spinner line of a running check: what is being searched, or how many listings
/// are in. Steps are numbered only when the check really makes more than one.
fn searching_line(ui: &mut Ui, sh: &Shared, t: &Tr, step: usize, kind: StepKind) {
    ui.add(Spinner::new().size(14.0).color(crate::theme::accent()));
    let planned = sh.session.planned_steps();
    let searching = if planned > 1 {
        fmt2(
            t.searching_fmt,
            format!("{}/{planned}", (step + 1).min(planned)),
            step_text(t, kind),
        )
    } else {
        t.searching_plain.to_owned()
    };
    let text = match &sh.session.partial {
        Some(p) => fmt1(t.pricing_fmt, p.listings.len()),
        None => searching.clone(),
    };
    ui.label(RichText::new(text).size(12.5).color(skin().text_dim))
        .on_hover_text(searching);
}

/// "10 cheapest of 31" while only part of the found listings is fetched (the price
/// then describes the low end), else "analogs used of found".
fn coverage_text(t: &Tr, r: &ValuationResult) -> String {
    if r.partial_sample() {
        fmt2(t.sample_fmt, r.listings.len(), r.total_found)
    } else {
        fmt2(t.analogs_fmt, r.analogs_used, r.total_found)
    }
}

/// "m:ss" of a wait, rounded up so it never shows 0:00 while still waiting.
fn countdown(wait: Duration) -> String {
    let secs = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Why the check failed, as far as the card treats the cases differently.
enum Failure {
    /// The request limit: counts down, and Retry unlocks when the wait is over.
    /// `paused`: the trade site itself paused this network (a 429 or full counters).
    Limit {
        wait: Duration,
        paused: bool,
    },
    /// The trade site refused the request: nothing to retry right away.
    Refused,
    Other,
}

fn failure(sh: &Shared) -> Failure {
    use valtrix_pricecheck::market::MarketError as E;
    if let Some(wait) = sh.session.limit_wait() {
        let paused = sh
            .trade_limits()
            .iter()
            .any(|s| s.blocked_for >= Duration::from_secs(30));
        return Failure::Limit { wait, paused };
    }
    match sh.session.last_error {
        Some(E::Blocked(_)) => Failure::Refused,
        _ => Failure::Other,
    }
}

/// Accent of a failed check: a limit is a wait, not an error.
fn failure_color(sh: &Shared) -> egui::Color32 {
    if sh.session.limit_wait().is_some() {
        WARN
    } else {
        DANGER
    }
}

/// Retry, locked while the limit wait runs. `timed`: the button itself shows the
/// remaining time (the compact strip has no line for it; one countdown is enough).
fn retry_button(ui: &mut Ui, sh: &mut Shared, t: &Tr, wait: Duration, timed: bool) {
    if wait.is_zero() {
        if ghost_button(ui, t.btn_retry).clicked() {
            sh.session.search();
        }
    } else {
        // The countdown ticks without input.
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        ui.add_enabled_ui(false, |ui| {
            if timed {
                ghost_button(ui, &fmt1(t.btn_retry_in_fmt, countdown(wait)));
            } else {
                ghost_button(ui, t.btn_retry);
            }
        });
    }
}

/// The card without an item: why the last copy did not give one.
fn no_item(ui: &mut Ui, sh: &Shared, t: &Tr) {
    if let Some(err) = &sh.overlay.error {
        ui.add_space(8.0);
        banner(ui, DANGER, t.failed_title, err);
    }
}

/// Compact layout: one price line, closed filters, short listings table.
fn show_compact(ui: &mut Ui, sh: &mut Shared, t: &Tr) -> Vec<CardAction> {
    chips(ui, sh, t);
    let Some(item) = sh.session.item.clone() else {
        no_item(ui, sh, t);
        return Vec::new();
    };
    ui.add_space(8.0);
    price_line(ui, sh, t, PriceLine::Card);
    ui.add_space(8.0);
    if sh.session.phase == Phase::Unsupported && exchange::actions(ui, sh, t) {
        return Vec::new();
    }
    action_row(ui, sh, t);
    ui.add_space(6.0);
    // Closed by default: the compact card is the price and the listings.
    let stat_count = sh.session.filters.as_ref().map_or(0, |f| f.stats.len());
    let enabled = sh.session.filters.as_ref().map_or(0, |f| f.enabled_stats().count());
    section(
        ui,
        "sec-mods-compact",
        t.section_mods,
        Some(format!("{enabled}/{stat_count}")),
        false,
        |ui| {
            filters::show(ui, sh, t, &item);
        },
    );
    if let Some(result) = sh.session.listings_view().cloned() {
        let partial = is_partial(sh);
        let mut more = false;
        section(
            ui,
            "sec-listings-compact",
            t.section_listings,
            Some(listings_badge(&result, partial)),
            true,
            |ui| {
                more = listings::show(ui, sh, t, &result, listings::Table::Compact);
            },
        );
        if more {
            sh.session.load_more();
        }
        if !partial {
            footer(ui, sh, t, &result);
        }
    }
    Vec::new()
}

/// How the one-line price is drawn.
#[derive(Clone, Copy, PartialEq)]
enum PriceLine {
    /// On its own surface (compact layout).
    Card,
    /// Bare and lower (minimal layout).
    Slim,
    /// As [`PriceLine::Slim`], and never an estimate: only the search's state and how
    /// many listings there are (game-like layout).
    Count,
}

/// One-line price: amount, range, confidence; or what the search is doing.
fn price_line(ui: &mut Ui, sh: &mut Shared, t: &Tr, look: PriceLine) {
    let (height, pad) = if look == PriceLine::Card {
        (44.0, 14.0)
    } else {
        (32.0, 2.0)
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let show_estimate = sh.config.price_check.show_estimate && look != PriceLine::Count;
    let tint = match (&sh.session.phase, &sh.session.result) {
        (Phase::Ready, Some(r)) if show_estimate => confidence_color(r.confidence),
        (Phase::Failed(_), _) => failure_color(sh),
        (Phase::Unsupported, _) => NEUTRAL,
        _ => accent(),
    };
    if look == PriceLine::Card {
        let p = ui.painter();
        p.rect_filled(rect, egui::CornerRadius::same(R_MD), skin().bg2);
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.top() + 8.0),
            vec2(3.0, rect.height() - 16.0),
        );
        glow(p, bar, 2, tint, 0.5);
        p.rect_filled(bar, egui::CornerRadius::same(2), tint);
    }
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(pad, 0.0)))
            .layout(Layout::left_to_right(Align::Center)),
    );
    let ui = &mut child;
    match (&sh.session.phase, sh.session.result.clone()) {
        (Phase::Searching { step, kind }, _) => {
            let (step, kind) = (*step, *kind);
            searching_line(ui, sh, t, step, kind);
        }
        (Phase::Unsupported, _) => exchange::strip(ui, sh, t),
        (Phase::Failed(_), _) => match failure(sh) {
            Failure::Limit { wait, paused } => {
                let label = ui.label(RichText::new(t.limit_title).color(WARN));
                if wait.is_zero() {
                    label.on_hover_text(t.limit_over);
                } else if paused {
                    label.on_hover_text(t.limit_paused_text);
                }
                retry_button(ui, sh, t, wait, true);
            }
            Failure::Refused => {
                ui.label(RichText::new(t.blocked_title).color(DANGER))
                    .on_hover_text(t.err_blocked);
            }
            Failure::Other => {
                ui.label(RichText::new(t.failed_title).color(DANGER))
                    .on_hover_text(fail_text(t, sh));
                if ghost_button(ui, t.btn_retry).clicked() {
                    sh.session.search();
                }
            }
        },
        (Phase::Ready, Some(r)) if !show_estimate => {
            if let Some(m) = r.median_listed_ex.filter(|_| look != PriceLine::Count) {
                let (a, c) = price_parts(&r.rates, m, Some(price_currency(sh, &r)));
                label_value(ui, t.median_listed, &format!("{a} {}", c.short()));
                ui.add_space(10.0);
            }
            let found = fmt2(t.sample_fmt, r.listings.len(), r.total_found);
            label_value(ui, "", &found);
        }
        (Phase::Ready, Some(r)) => match r.estimate {
            Some(e) => {
                let (amount, cur) = price_parts(&r.rates, e.mid_ex, Some(price_currency(sh, &r)));
                // One line has no room for the other currencies: a click goes through them.
                let choices = currency_choices(&r, e.mid_ex);
                let at = choices.iter().position(|c| *c == cur).map_or(0, |i| i + 1);
                let next = choices.get(at).or(choices.first()).copied().unwrap_or(cur);
                if money(ui, &amount, cur, 22.0, skin().text, None)
                    .interact(Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(fmt1(t.show_in_fmt, currency_name(t, next)))
                    .clicked()
                {
                    sh.overlay.currency = Some(next);
                }
                let (lo, _) = price_parts(&r.rates, e.low_ex, Some(cur));
                let (hi, _) = price_parts(&r.rates, e.high_ex, Some(cur));
                ui.label(
                    RichText::new(format!("{lo} – {hi}"))
                        .size(12.0)
                        .color(skin().text_faint),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_pill(ui, confidence_text(t, r.confidence), confidence_color(r.confidence))
                        .on_hover_text(coverage_text(t, &r));
                });
            }
            None => {
                ui.label(RichText::new(t.insufficient_title).color(skin().text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_pill(ui, confidence_text(t, r.confidence), confidence_color(r.confidence));
                });
            }
        },
        _ => {}
    }
}

/// Fixed title bar: item name, pin / close, drag handle. With the crafting assistant's
/// item the title is that item's.
pub fn header(ui: &mut Ui, sh: &mut Shared, t: &Tr, actions: &mut Vec<CardAction>) {
    use crate::pages::craft::assist;
    let item = sh.session.item.as_ref();
    let peek = sh.craft_peek.as_ref();
    let rarity = match peek {
        Some(p) => assist::peek_color(p),
        None => rarity_color(item.and_then(|i| i.rarity.as_ref())),
    };
    // The hammer opens a craftable item in the assistant.
    let craft = peek.is_none() && sh.craftable;
    let buttons_w = if craft { 120.0 } else { 92.0 };
    // The game-like card: a thin bar with the buttons, the nameplate under it.
    let game = game_look();

    let top = ui.cursor().min;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width(ui.available_width() - buttons_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            match (peek, item) {
                _ if game => {
                    let lang = data_lang(sh.config.general.language);
                    let league = crate::i18n::league_name(&sh.config.price_check.league, lang);
                    let demo = if sh.session.is_demo() { t.demo_chip } else { "" };
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 5.0;
                        ui.label(RichText::new("Valtrix").size(13.0).color(skin().text_dim));
                        ui.label(RichText::new(format!("({league})")).size(13.0).color(skin().text));
                        ui.label(RichText::new(demo).size(12.0).color(WARN));
                    });
                }
                (Some(p), _) => {
                    let (title, base) = assist::peek_title(p);
                    ui.label(sb(title, 18.0).color(rarity));
                    if let Some(base) = base {
                        ui.label(RichText::new(base).size(12.5).color(skin().text_dim));
                    }
                }
                (None, Some(i)) => {
                    let (title, base) = crate::game_text::item_title(i);
                    ui.label(sb(title, 18.0).color(rarity));
                    if let Some(base) = base {
                        ui.label(RichText::new(base).size(12.5).color(skin().text_dim));
                    }
                }
                (None, None) => {
                    ui.label(sb("Valtrix", 18.0).color(accent()));
                }
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if icon_button(ui, Icon::Close, false)
                .on_hover_text(t.close_tooltip)
                .clicked()
            {
                actions.push(CardAction::Close);
            }
            if icon_button(ui, Icon::Pin, sh.overlay.pinned)
                .on_hover_text(t.pin_tooltip)
                .clicked()
            {
                actions.push(CardAction::TogglePin);
            }
            if icon_button(ui, Icon::Gear, false)
                .on_hover_text(crate::pages::settings::strings::ss(sh.config.general.language).open_settings)
                .clicked()
            {
                actions.push(CardAction::Settings);
            }
            if craft {
                let tip = crate::pages::craft::strings::ct(sh.config.general.language).peek_craft_tip;
                if icon_button(ui, Icon::Hammer, false).on_hover_text(tip).clicked() {
                    actions.push(CardAction::Craft);
                }
            }
        });
    });
    if game && let Some(i) = item {
        let (title, base) = crate::game_text::item_title(i);
        ui.add_space(2.0);
        game::nameplate(ui, &title, base, rarity);
    }
    // Drag handle covering the title area.
    let title_rect = egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right() - buttons_w, ui.cursor().min.y));
    if ui
        .interact(title_rect, ui.scope_id().with("drag"), Sense::drag())
        .drag_started()
    {
        actions.push(CardAction::StartDrag);
    }
}

/// Only what changes the price at a glance: corrupted, mirrored, demo data. The
/// game-like card writes the first ones into the tooltip itself.
fn state_chips(ui: &mut Ui, sh: &Shared, t: &Tr) {
    let Some(i) = sh.session.item.as_ref() else {
        return;
    };
    let own = !game_look();
    let chips = [
        (own && i.flags.corrupted, t.chip_corrupted, DANGER),
        (own && i.flags.mirrored, t.chip_mirrored, MOD_ENCHANT),
        (own && i.flags.unidentified, t.chip_unidentified, WARN),
        (sh.session.is_demo(), t.demo_chip, WARN),
    ];
    if chips.iter().any(|c| c.0) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (_, text, color) in chips.into_iter().filter(|c| c.0) {
                chip(ui, text, color, color.gamma_multiply(0.14));
            }
        });
    }
}

/// Item facts as chips (class, ilvl, affixes, quality, flags).
fn chips(ui: &mut Ui, sh: &Shared, t: &Tr) {
    if let Some(i) = sh.session.item.as_ref() {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            if let Some(class) = &i.item_class {
                chip(ui, &class_label(sh, class), skin().text_dim, skin().bg3);
            }
            if let Some(l) = i.item_level {
                chip(ui, &fmt1(t.chip_ilvl_fmt, l), skin().text_dim, skin().bg3);
            }
            if i.advanced_format && (i.prefix_count() + i.suffix_count()) > 0 {
                chip(
                    ui,
                    &format!("{}P · {}S", i.prefix_count(), i.suffix_count()),
                    skin().text_dim,
                    skin().bg3,
                );
            }
            if let Some(q) = i.quality.filter(|q| *q > 0) {
                chip(ui, &format!("Q {q}%"), skin().text_dim, skin().bg3);
            }
            if i.flags.corrupted {
                chip(ui, t.chip_corrupted, DANGER, DANGER.gamma_multiply(0.14));
            }
            if i.flags.fractured {
                chip(ui, t.chip_fractured, MOD_FRACTURED, MOD_FRACTURED.gamma_multiply(0.14));
            }
            if i.flags.mirrored {
                chip(ui, t.chip_mirrored, MOD_ENCHANT, MOD_ENCHANT.gamma_multiply(0.14));
            }
            if i.flags.unidentified {
                chip(ui, t.chip_unidentified, WARN, WARN.gamma_multiply(0.14));
            }
            if sh.session.is_demo() {
                chip(ui, t.demo_chip, WARN, WARN.gamma_multiply(0.14)).on_hover_text(t.reason_demo);
            }
        });
    }
}

fn warning_text(t: &Tr, w: &ParseWarning) -> String {
    match w {
        ParseWarning::MissingRarity => t.warn_missing_rarity.into(),
        ParseWarning::MissingItemClass => t.warn_missing_class.into(),
        ParseWarning::MissingItemLevel => t.warn_missing_ilvl.into(),
        ParseWarning::BaseTypeUndetermined => t.warn_base_undetermined.into(),
        ParseWarning::NoAdvancedInfo => t.warn_no_advanced.into(),
        ParseWarning::OrphanModLine(l) => fmt1(t.warn_orphan_fmt, l),
        ParseWarning::UnknownRarity(r) => fmt1(t.warn_unknown_rarity_fmt, r),
    }
}

fn hero(ui: &mut Ui, sh: &mut Shared, t: &Tr) {
    let accent = match (&sh.session.phase, &sh.session.result) {
        (Phase::Ready, Some(r)) => confidence_color(r.confidence),
        (Phase::Failed(_), _) => failure_color(sh),
        (Phase::Unsupported, _) => NEUTRAL,
        _ => accent(),
    };
    hero_card(ui, accent, |ui| {
        ui.set_width(ui.available_width());
        match &sh.session.phase {
            Phase::Searching { step, kind } => {
                let (step, kind) = (*step, *kind);
                ui.horizontal(|ui| searching_line(ui, sh, t, step, kind));
                ui.add_space(10.0);
                skeleton(ui, 150.0, 34.0);
                ui.add_space(10.0);
                skeleton(ui, ui.available_width(), 6.0);
            }
            Phase::Unsupported => exchange::hero(ui, sh, t),
            Phase::Failed(_) => match failure(sh) {
                Failure::Limit { wait, paused } => {
                    ui.label(sb(t.limit_title, 15.0).color(WARN));
                    let line = if wait.is_zero() {
                        t.limit_over.to_owned()
                    } else {
                        fmt1(t.limit_next_fmt, countdown(wait))
                    };
                    ui.label(RichText::new(line).size(12.5).color(skin().text_dim));
                    if paused && !wait.is_zero() {
                        ui.label(RichText::new(t.limit_paused_text).size(12.0).color(skin().text_faint));
                    }
                    ui.add_space(6.0);
                    retry_button(ui, sh, t, wait, false);
                }
                // No Retry: the search opens in the browser from the row below.
                Failure::Refused => {
                    ui.label(sb(t.blocked_title, 15.0).color(DANGER));
                    ui.label(RichText::new(t.err_blocked).size(12.5).color(skin().text_dim));
                }
                Failure::Other => {
                    ui.label(sb(t.failed_title, 15.0).color(DANGER));
                    ui.label(RichText::new(fail_text(t, sh)).size(12.5).color(skin().text_dim));
                    ui.add_space(6.0);
                    if ghost_button(ui, t.btn_retry).clicked() {
                        sh.session.search();
                    }
                }
            },
            Phase::Idle => {}
            Phase::Ready => {
                if let Some(r) = sh.session.result.clone() {
                    hero_result(ui, sh, t, &r);
                }
            }
        }
    });
}

fn hero_result(ui: &mut Ui, sh: &mut Shared, t: &Tr, r: &ValuationResult) {
    let unit = price_currency(sh, r);
    let conf_color = confidence_color(r.confidence);
    // Hundreds of listings and none of the cheapest ones close to the item: their prices
    // are the market's low end, not the item's price, and are named so.
    let floor = r
        .listings
        .iter()
        .map(|l| l.price_ex)
        .min_by(f64::total_cmp)
        .filter(|_| r.total_found >= WIDE_SEARCH && close_analogs(r) == 0);
    match r.estimate {
        Some(_) if floor.is_some() => {
            let cheapest = floor.unwrap_or_default();
            ui.horizontal(|ui| {
                caption(ui, t.floor_title);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_pill(ui, confidence_text(t, r.confidence), conf_color).on_hover_text(t.confidence);
                });
            });
            let (amount, cur) = price_parts(&r.rates, cheapest, Some(unit));
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.floor_from).size(16.0).color(skin().text_dim));
                money(ui, &amount, cur, 30.0, skin().text, Some(currency_name(t, cur)));
            });
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(t.floor_hint).size(12.0).color(skin().text_faint)).wrap());
        }
        Some(e) => {
            ui.horizontal(|ui| {
                caption(ui, t.estimate);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    status_pill(ui, confidence_text(t, r.confidence), conf_color).on_hover_text(t.confidence);
                });
            });
            // The final number at once: a price that counts up reads as a wrong price.
            let (amount, cur) = price_parts(&r.rates, e.mid_ex, Some(unit));
            ui.add_space(2.0);
            money(ui, &amount, cur, 38.0, skin().text, Some(currency_name(t, cur)));
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                ui.label(RichText::new("≈").size(12.0).color(skin().text_faint));
                for c in currency_choices(r, e.mid_ex).into_iter().filter(|c| *c != cur) {
                    if currency_option(ui, t, &r.rates, e.mid_ex, c) {
                        sh.overlay.currency = Some(c);
                    }
                }
            });
            ui.add_space(8.0);
            range_bar(ui, e.low_ex, e.mid_ex, e.high_ex, r.median_listed_ex, conf_color);
            ui.horizontal(|ui| {
                // Range ends use the estimate's currency so they compare at a glance.
                let (lo, lc) = price_parts(&r.rates, e.low_ex, Some(cur));
                let (hi, hc) = price_parts(&r.rates, e.high_ex, Some(cur));
                money(ui, &lo, lc, 12.0, skin().text_dim, None).on_hover_text(currency_name(t, lc));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    money(ui, &hi, hc, 12.0, skin().text_dim, None).on_hover_text(currency_name(t, hc));
                });
            });
        }
        None => {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(ui.available_width() - 120.0);
                    ui.label(sb(t.insufficient_title, 17.0).color(skin().text_dim));
                    ui.label(RichText::new(t.insufficient_hint).size(12.0).color(skin().text_faint));
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    status_pill(ui, confidence_text(t, r.confidence), conf_color);
                });
            });
        }
    }
    ui.add_space(8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, skin().border_soft);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(14.0, 4.0);
        if let Some(m) = r.median_listed_ex {
            let (a, c) = price_parts(&r.rates, m, Some(unit));
            label_value(ui, t.median_listed, &format!("{a} {}", c.short()));
        }
        label_value(ui, "", &coverage_text(t, r));
        if let Some(time) = sh.session.result_time {
            label_value(ui, t.updated, &format::clock(time));
        }
    });
}

fn action_row(ui: &mut Ui, sh: &mut Shared, t: &Tr) {
    let searching = matches!(sh.session.phase, Phase::Searching { .. });
    let unsupported = sh.session.phase == Phase::Unsupported;
    // Stopped by the request limit: nothing is sent until the wait is over.
    let waiting = sh.session.limit_wait().is_some_and(|w| !w.is_zero());
    // "Refresh" and "Trade" keep their places on the first line; what a result offers
    // besides (closer, wider, reset) is a line of its own under them, so no button is
    // pushed to a line alone.
    ui.horizontal(|ui| {
        let dirty = sh.session.filters_dirty();
        let label = if dirty { t.btn_research_dirty } else { t.btn_research };
        ui.add_enabled_ui(!searching && !unsupported && !waiting, |ui| {
            if icon_text_button(ui, Icon::Refresh, label, dirty).clicked() {
                sh.session.search();
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| trade_button(ui, sh, t));
    });
    let wider = sh.session.wider_searches();
    let modified = sh.session.filters_modified();
    if narrower(sh).is_none() && wider == 0 && !modified {
        return;
    }
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        narrow_control(ui, sh, t, true);
        if wider > 0 {
            // The button says what it spends: every wider search is a search and a fetch.
            let label = format!("{} · {}", t.btn_widen, fmt1(t.req_cost_fmt, format!("≤{}", wider * 2)));
            if ghost_button(ui, &label)
                .on_hover_text(fmt1(t.widen_tip_fmt, wider))
                .clicked()
            {
                sh.session.widen();
            }
        }
        if modified && ghost_button(ui, t.btn_reset_filters).clicked() {
            sh.session.reset_filters();
            sh.roll_multiplier = 1.0;
        }
    });
}

/// Opens the current search on the trade site.
fn trade_button(ui: &mut Ui, sh: &Shared, t: &Tr) {
    let (Some(item), Some(filters)) = (sh.session.item.as_ref(), sh.session.filters.as_ref()) else {
        return;
    };
    let lang = data_lang(sh.config.general.language);
    let link = valtrix_pricecheck::trade_url::build(filters, item, lang, &sh.config.price_check.league);
    let mut tip = fmt1(t.trade_link_fmt, lang.trade_host());
    if link.unmapped > 0 {
        tip = format!("{tip}\n{}", fmt1(t.trade_link_partial_fmt, link.unmapped));
    }
    // Long labels on the left leave no room for the text: the icon alone then.
    let text_w = ui
        .painter()
        .layout_no_wrap(t.btn_open_trade.to_owned(), semibold(13.0), skin().text)
        .size()
        .x;
    let button = if ui.available_width() < text_w + 46.0 {
        icon_text_button(ui, Icon::External, "", false)
    } else {
        icon_text_button(ui, Icon::External, t.btn_open_trade, false)
    };
    if button.on_hover_text(tip).clicked()
        && let Err(e) = open::that(&link.url)
    {
        tracing::warn!("opening trade link failed: {e}");
    }
}

/// The wider searches as a quiet line under the listings; says what it spends.
/// Close analogs (about the item's key mods at about its tiers) among the listings.
fn close_analogs(r: &ValuationResult) -> usize {
    r.reasons
        .iter()
        .find_map(|x| match x {
            valtrix_pricecheck::valuation::Reason::Analogs { close, .. } => Some(*close),
            _ => None,
        })
        .unwrap_or(0)
}

/// A search this wide with this few close analogs says little about the item: the
/// cheapest listings of hundreds are mostly worse rolls.
const WIDE_SEARCH: usize = 100;
const FEW_CLOSE: usize = 3;

/// The shown result is of a wide search with few close analogs.
fn wide_and_far(r: &ValuationResult) -> bool {
    r.total_found >= WIDE_SEARCH && close_analogs(r) < FEW_CLOSE
}

/// The filters with the item's key modifiers switched on as well (the "Key modifiers"
/// choice of the settings), when the result is wide and far and that changes anything.
fn narrower(sh: &Shared) -> Option<valtrix_pricecheck::filters::SearchFilters> {
    use valtrix_pricecheck::filters::{DefaultTicks, SearchFilters};
    if sh.session.phase != Phase::Ready || sh.session.filters_dirty() {
        return None;
    }
    sh.session.result.as_ref().filter(|r| wide_and_far(r))?;
    let item = sh.session.item.as_ref()?;
    let key = SearchFilters::from_item(
        item,
        &valtrix_pricecheck::filters::FilterDefaults {
            ticks: DefaultTicks::KeyMods,
            ..sh.session.defaults
        },
    );
    let mut f = sh.session.filters.clone()?;
    let mut changed = false;
    for s in f.stats.iter_mut().filter(|s| !s.enabled) {
        if key
            .stats
            .iter()
            .any(|k| k.enabled && k.template == s.template && k.kind == s.kind)
        {
            s.enabled = true;
            changed = true;
        }
    }
    changed.then_some(f)
}

/// "Closer to my item": one more search with the item's key modifiers. Returns whether
/// the control was shown. `button`: as a button (the detailed card's action row).
fn narrow_control(ui: &mut Ui, sh: &mut Shared, t: &Tr, button: bool) -> bool {
    let Some(filters) = narrower(sh) else {
        return false;
    };
    let total = sh.session.result.as_ref().map_or(0, |r| r.total_found);
    let label = format!("{} · {}", t.btn_narrow, fmt1(t.req_cost_fmt, 2));
    let tip = fmt1(t.narrow_tip_fmt, total);
    let clicked = if button {
        ghost_button(ui, &label).on_hover_text(tip).clicked()
    } else {
        let link = egui::Button::new(RichText::new(label).size(12.5).color(accent_hi())).frame(false);
        ui.add(link).on_hover_text(tip).clicked()
    };
    if clicked {
        sh.session.filters = Some(filters);
        sh.session.search();
    }
    true
}

fn widen_link(ui: &mut Ui, sh: &mut Shared, t: &Tr) {
    narrow_control(ui, sh, t, false);
    let wider = sh.session.wider_searches();
    if wider == 0 {
        return;
    }
    let label = format!("{} · {}", t.btn_widen, fmt1(t.req_cost_fmt, format!("≤{}", wider * 2)));
    let link = egui::Button::new(RichText::new(label).size(12.5).color(skin().text_dim)).frame(false);
    if ui.add(link).on_hover_text(fmt1(t.widen_tip_fmt, wider)).clicked() {
        sh.session.widen();
    }
}

fn footer(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.label(
            RichText::new(fmt2(t.footer_source_fmt, &r.source_name, r.elapsed_ms))
                .size(11.0)
                .color(skin().text_faint),
        );
        // How many more checks fit into the trade limits right now (nothing to
        // count for generated data).
        if !r.is_demo {
            let left = valtrix_pricecheck::ratelimit::checks_available(&sh.trade_limits());
            // The number grows back as the windows expire.
            ui.ctx().request_repaint_after(Duration::from_secs(1));
            ui.label(
                RichText::new(format!("· {}", fmt1(t.footer_checks_fmt, left)))
                    .size(11.0)
                    .color(if left == 0 { WARN } else { skin().text_faint }),
            )
            .on_hover_text(t.checks_tip);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(t.footer_esc).size(11.0).color(skin().text_faint));
        });
    });
}

/// Localized reason of a failed check.
fn fail_text(t: &Tr, sh: &Shared) -> String {
    sh.session
        .last_error
        .as_ref()
        .and_then(|e| error_text(t, e))
        .unwrap_or_else(|| match &sh.session.phase {
            Phase::Failed(m) => m.clone(),
            _ => String::new(),
        })
}

/// Localized market error (None for the ones without a translation).
pub(crate) fn error_text(t: &Tr, e: &valtrix_pricecheck::market::MarketError) -> Option<String> {
    use valtrix_pricecheck::market::MarketError as E;
    Some(match e {
        E::RateLimited { retry_after_secs } => fmt1(t.err_rate_limited_fmt, retry_after_secs),
        E::Blocked(_) => t.err_blocked.to_owned(),
        E::Maintenance => t.err_maintenance.to_owned(),
        E::ServerError(status) => fmt1(t.err_server_fmt, status),
        E::NoRates => t.err_no_rates.to_owned(),
        E::Network(m) => fmt1(t.err_network_fmt, m),
        E::BadResponse(m) => fmt1(t.err_bad_response_fmt, m),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use valtrix_pricecheck::currency::Price;

    /// A result whose used listings are priced in `currencies`.
    fn result(currencies: &[Currency]) -> ValuationResult {
        let listing = |c: &Currency| valtrix_pricecheck::valuation::ScoredListing {
            listing: valtrix_pricecheck::market::Listing {
                id: String::new(),
                seller: String::new(),
                price: Price {
                    amount: 1.0,
                    currency: *c,
                },
                indexed_hours_ago: 0.0,
                online: true,
                base_type: String::new(),
                item_level: None,
                quality: 0,
                frame_type: None,
                stats: Vec::new(),
            },
            place: 0,
            price_ex: 1.0,
            adjusted_ex: 1.0,
            similarity: valtrix_pricecheck::similarity::Similarity {
                score: 1.0,
                matched: 0,
                missing: 0,
                extra: 0,
                roll_factor: 1.0,
                key_total: 0,
                key_matched: 0,
                tier_gap: 0.0,
            },
            step: 0,
            weight: 1.0,
            excluded: None,
        };
        ValuationResult {
            estimate: None,
            median_listed_ex: None,
            confidence: Confidence::Low,
            reasons: Vec::new(),
            steps: Vec::new(),
            listings: currencies.iter().map(listing).collect(),
            analogs_used: 0,
            total_found: 0,
            combination_premium: None,
            rates: Rates::DEMO,
            is_demo: true,
            source_name: String::new(),
            web_url: None,
            elapsed_ms: 0,
            more: Vec::new(),
        }
    }

    #[test]
    fn a_wide_search_with_few_close_analogs_is_told_apart() {
        use valtrix_pricecheck::valuation::Reason;
        let mut r = result(&[Currency::Exalted]);
        r.total_found = 2390;
        r.reasons = vec![Reason::Analogs { used: 6, close: 0 }];
        assert_eq!(close_analogs(&r), 0);
        assert!(wide_and_far(&r));
        r.reasons = vec![Reason::Analogs { used: 6, close: 3 }];
        assert!(!wide_and_far(&r));
        // A narrow search is what it is: nothing to narrow.
        r.reasons = vec![Reason::Analogs { used: 6, close: 0 }];
        r.total_found = 40;
        assert!(!wide_and_far(&r));
    }

    #[test]
    fn currencies_of_the_listings_are_offered() {
        use Currency::*;
        assert_eq!(currency_choices(&result(&[]), 12.0), [Exalted, Chaos, Divine]);
        assert_eq!(
            currency_choices(&result(&[Augmentation, Annulment, Exalted, Annulment]), 12.0),
            [Exalted, Chaos, Divine, Annulment, Augmentation]
        );
        // 1 ex is 0.003 div: "0.00" says nothing.
        assert_eq!(
            currency_choices(&result(&[Transmutation]), 1.0),
            [Exalted, Chaos, Transmutation]
        );
        let mut unknown = result(&[Annulment]);
        unknown.rates.ex_per_unit[Annulment.index()] = 0.0;
        assert_eq!(currency_choices(&unknown, 12.0), [Exalted, Chaos, Divine]);
    }

    #[test]
    fn a_click_picks_the_other_currency() {
        use egui::{Event, PointerButton, pos2};
        let r = result(&[]);
        let t = crate::i18n::tr(valtrix_core::config::Language::En);
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx, 1.0, crate::theme::Palette::from_config(&Default::default()));
        let at = pos2(24.0, 16.0);
        let button = |pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut clicks = 0;
        for events in [
            vec![Event::PointerMoved(at)],
            vec![],
            vec![button(true)],
            vec![button(false)],
            vec![],
        ] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 200.0))),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                clicks += usize::from(currency_option(ui, t, &r.rates, 12.0, Currency::Chaos));
            });
            out.drop_without_applying_deltas();
        }
        assert_eq!(clicks, 1);
    }

    /// A demo check drawn without a window: finds words on the card and clicks them.
    struct Bench {
        ctx: egui::Context,
        sh: Shared,
        game: bool,
    }

    impl Bench {
        fn new(style: OverlayStyle) -> Self {
            let ctx = egui::Context::default();
            crate::theme::apply(&ctx, 1.0, crate::theme::Palette::from_config(&Default::default()));
            let mut config = valtrix_core::config::AppConfig::default();
            config.price_check.demo_mode = true;
            // The clicks below start from single modifiers that are on.
            config.price_check.default_ticks = valtrix_core::config::DefaultTicks::KeyMods;
            config.overlay.style = style;
            config.general.language = valtrix_core::config::Language::En;
            let trade = valtrix_pricecheck::trade::TradeMarket::new("test", std::sync::Arc::new(|_: &str| None));
            let dir = std::env::temp_dir().join("valtrix-card-test");
            let economy = valtrix_economy::EconomyService::new(dir, "test".into(), std::sync::Arc::new(|| {}));
            let engine = crate::engine::EngineService::new(&ctx, false);
            let mut sh = Shared::new(config, trade.into(), engine, economy.into());
            let item = include_str!("../../../../tests/fixtures/items/ee2/RareItem.txt");
            sh.session.check_text(item).unwrap();
            let started = std::time::Instant::now();
            while sh.session.phase != Phase::Ready && started.elapsed().as_secs() < 20 {
                std::thread::sleep(Duration::from_millis(20));
                sh.session.poll();
            }
            assert_eq!(sh.session.phase, Phase::Ready);
            let game = style == OverlayStyle::Game;
            Self { ctx, sh, game }
        }

        /// Draws one frame and returns every text on it with its place.
        fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(String, egui::Rect)> {
            let _game = GameScope::new(self.game);
            let _square = SquareScope::new(true);
            let size = vec2(390.0, 1600.0);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            };
            let t = crate::i18n::tr(valtrix_core::config::Language::En);
            let sh = &mut self.sh;
            let out = self.ctx.run_ui(input, |ui| {
                show(ui, sh, t);
            });
            let mut texts = Vec::new();
            for s in &out.shapes {
                if let egui::Shape::Text(x) = &s.shape {
                    texts.push((x.galley.text().to_owned(), x.visual_bounding_rect()));
                }
            }
            out.drop_without_applying_deltas();
            texts
        }

        fn sees(&mut self, text: &str) -> bool {
            self.frame(Vec::new()).iter().any(|(x, _)| x == text)
        }

        fn click(&mut self, text: &str) {
            use egui::{Event, PointerButton};
            let all = self.frame(Vec::new());
            let found = all.iter().find(|(x, _)| x == text);
            let at = found.unwrap_or_else(|| panic!("no {text:?} in {all:?}")).1.center();
            let button = |pressed| Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            for events in [
                vec![Event::PointerMoved(at)],
                vec![],
                vec![button(true)],
                vec![button(false)],
                vec![Event::PointerGone],
            ] {
                self.frame(events);
            }
        }

        fn filters(&self) -> &valtrix_pricecheck::filters::SearchFilters {
            self.sh.session.filters.as_ref().unwrap()
        }
    }

    const ACCURACY: usize = 3;

    /// Changed filters add buttons to the row under the estimate: they wrap, and nothing
    /// of the card is pushed past the window's right edge.
    #[test]
    fn changed_filters_keep_the_card_inside_its_window() {
        for style in [OverlayStyle::Detailed, OverlayStyle::Compact] {
            let mut b = Bench::new(style);
            let stats = &mut b.sh.session.filters.as_mut().unwrap().stats;
            stats[ACCURACY].enabled = !stats[ACCURACY].enabled;
            b.frame(Vec::new());
            let texts = b.frame(Vec::new());
            assert!(texts.iter().any(|(x, _)| x == "Filters changed — refresh"), "{style:?}");
            let over: Vec<_> = texts.iter().filter(|(_, r)| r.right() > 390.5).collect();
            assert!(over.is_empty(), "{style:?}: past the right edge: {over:?}");
        }
    }

    #[test]
    fn minimal_rows_switch_fold_and_search_again() {
        let mut b = Bench::new(OverlayStyle::Minimal);
        assert!(!b.filters().stats[ACCURACY].enabled);
        b.click("+57 to Accuracy Rating");
        assert!(b.filters().stats[ACCURACY].enabled);
        b.click("DPS: 161.4");
        assert!(b.filters().props[0].enabled);
        b.click("Item Level: 80");
        assert!(b.filters().use_item_level);
        b.click("Rider Bow");
        assert!(!b.filters().use_base_type);
        b.click("Corrupted: Any");
        assert_eq!(b.filters().corrupted, Some(false));
        b.click("Collapse");
        assert!(!b.sees("DPS: 161.4"));
        b.click("Show modifiers");
        assert!(b.sees("DPS: 161.4"));
        b.click("Filters changed — refresh");
        assert!(matches!(b.sh.session.phase, Phase::Searching { .. }));
    }

    #[test]
    fn game_lines_switch_and_open_their_bounds() {
        let mut b = Bench::new(OverlayStyle::Game);
        assert!(b.filters().stats[0].enabled);
        b.click("Adds 5 to 82 Lightning Damage");
        assert!(!b.filters().stats[0].enabled);
        b.click("+57 to Accuracy Rating");
        assert!(b.filters().stats[ACCURACY].enabled);
        b.click("DPS: 161.4");
        assert!(b.filters().props[0].enabled);
        let before = b.filters().stats[1].min.unwrap();
        b.click("Broad (−20%)");
        assert!(b.filters().stats[1].min.unwrap() < before);
        b.click("Quick price");
        assert_eq!(b.filters().stats[1].min, Some(before));
        let shown = format!("{}+", format::value(before));
        assert!(!b.sees("max"));
        b.click(&shown);
        assert!(b.sees("max"));
        b.click("max");
        assert!(b.filters().stats[1].max.is_some());
    }
}
