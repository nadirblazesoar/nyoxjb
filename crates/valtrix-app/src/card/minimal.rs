// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Minimal overlay, laid out as Exiled Exchange 2: the item's facts as switches, every
//! number and modifier as a row with its bounds, then a dense list of prices.

use egui::{Align, Align2, CornerRadius, Label, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_poe_data::{ItemData, ModKind};
use valtrix_pricecheck::filters::StatFilter;
use valtrix_pricecheck::session::Phase;

use super::filters::{ages, bounds, more_limits, prop_name, stat_tip, tri_text};
use super::format::{mod_text, value};
use super::{CardAction, PriceLine, listings};
use crate::i18n::{Tr, data_lang, fmt1, fmt2};
use crate::pages::settings::strings::{Ss, ss};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

const BOUNDS_W: f32 = 104.0;

pub fn show(ui: &mut Ui, sh: &mut Shared, t: &Tr) -> Vec<CardAction> {
    let Some(item) = sh.session.item.clone() else {
        super::no_item(ui, sh, t);
        return Vec::new();
    };
    let s = ss(sh.config.general.language);
    if sh.session.phase == Phase::Unsupported {
        super::state_chips(ui, sh, t);
        super::price_line(ui, sh, t, PriceLine::Slim);
        ui.add_space(4.0);
        if !super::exchange::actions(ui, sh, t) {
            super::action_row(ui, sh, t);
        }
        return Vec::new();
    }
    facts(ui, sh, t, s, &item);
    ui.add_space(4.0);
    let folded = flag(ui, "minimal-folded");
    let more = flag(ui, "minimal-more");
    if !folded {
        rows(ui, sh, t, s);
    }
    fold_bar(ui, s, folded, more);
    if more {
        more_limits(ui, sh, t, true);
        if sh.session.filters_modified() && ghost_button(ui, t.btn_reset_filters).clicked() {
            sh.session.reset_filters();
            sh.roll_multiplier = 1.0;
        }
    }
    if sh.session.filters_dirty() && sh.session.phase == Phase::Ready {
        ui.add_space(2.0);
        if wide_button(ui, t.btn_research_dirty) {
            sh.session.search();
        }
    }
    matched(ui, sh, t, s);
    if let Some(result) = sh.session.listings_view().cloned() {
        if listings::show(ui, sh, t, &result, listings::Table::Minimal) {
            sh.session.load_more();
        }
        super::widen_link(ui, sh, t);
        if !super::is_partial(sh) {
            super::footer(ui, sh, t, &result);
        }
    }
    Vec::new()
}

fn flag(ui: &Ui, name: &str) -> bool {
    ui.ctx()
        .data(|d| d.get_temp(egui::Id::unique(name)))
        .unwrap_or_else(|| name == "minimal-more" && crate::devshot::expand_all())
}

fn toggle(ui: &Ui, name: &str, now: bool) {
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(name), !now));
}

/// A fact of the item that is a search limit: framed in the accent while it is on.
fn fact(ui: &mut Ui, text: &str, on: bool, max_w: f32) -> egui::Response {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), semibold(13.5), skin().text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w - 18.0);
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 18.0, 25.0), Sense::click());
    let stroke = if on {
        Stroke::new(1.0, skin().text_dim)
    } else {
        Stroke::NONE
    };
    let fill = if resp.hovered() { skin().bg4 } else { skin().bg0 };
    ui.painter()
        .rect(r, CornerRadius::same(3), fill, stroke, egui::StrokeKind::Inside);
    let color = if on { skin().text } else { skin().text_dim };
    ui.painter()
        .galley_with_override_text_color(pos2(r.left() + 9.0, r.center().y - g.size().y / 2.0), g, color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Category or base, corruption, item level, how many rows are searched by.
fn facts(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss, item: &ItemData) {
    let demo = sh.session.is_demo();
    let class = item.item_class.as_deref().map(|c| super::class_label(sh, c));
    let Some(f) = sh.session.filters.as_mut() else {
        return;
    };
    ui.spacing_mut().item_spacing.y = 5.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let max_w = ui.available_width() - 182.0;
        if let Some(class) = class {
            let category = fmt1(s.category_fmt, class);
            let text = match f.base_type.as_deref().filter(|_| f.use_base_type) {
                Some(base) => crate::game_text::name(base),
                None => &category,
            };
            let tip = format!("{} / {}", t.filter_base, t.filter_class);
            if fact(ui, text, true, max_w).on_hover_text(tip).clicked() && f.base_type.is_some() {
                f.use_base_type = !f.use_base_type;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = format!("{}: {}", t.filter_corrupted, tri_text(t, f.corrupted));
            if fact(ui, &text, f.corrupted.is_some(), 176.0).clicked() {
                f.corrupted = match f.corrupted {
                    None => Some(false),
                    Some(false) => Some(true),
                    Some(true) => None,
                };
            }
        });
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if let Some(level) = item.item_level {
            let text = format!("{}: {level}", s.p_ilvl);
            if fact(ui, &text, f.use_item_level, 200.0)
                .on_hover_text(s.prop_filter_hint)
                .clicked()
            {
                f.use_item_level = !f.use_item_level;
            }
            if f.use_item_level {
                let mut min = f.item_level_min.map(f64::from);
                let (r, _) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::hover());
                if bounds(ui, t, r, "ilvl", &mut min, None, Some(f64::from(level))) {
                    f.item_level_min = Some(min.unwrap_or(1.0).clamp(1.0, 100.0) as u32);
                }
            }
        }
        let all = f.stats.len();
        if all > 0 {
            let on = f.stats.iter().filter(|x| x.enabled).count();
            if fact(ui, &fmt2(s.in_search_fmt, on, all), true, 190.0).clicked() {
                let folded = flag(ui, "minimal-folded");
                toggle(ui, "minimal-folded", folded);
            }
        }
        if demo {
            ui.label(RichText::new(t.demo_chip).size(12.0).color(WARN))
                .on_hover_text(t.reason_demo);
        }
    });
}

/// What the line is, written small under it.
fn kind_tag(s: &Ss, f: &StatFilter) -> String {
    let kind = match f.kind {
        ModKind::Implicit => s.tag_implicit,
        ModKind::Rune => s.tag_rune,
        ModKind::Enchant => s.tag_enchant,
        ModKind::Crafted => s.tag_crafted,
        ModKind::Unique => s.r_unique,
        _ => s.tag_explicit,
    };
    match f.tier {
        Some(_) => format!("{kind} · {}", super::filters::tier_tag(f)),
        None => kind.to_owned(),
    }
}

struct Row<'a> {
    text: &'a str,
    tag: &'a str,
    tip: String,
    enabled: &'a mut bool,
    min: &'a mut Option<f64>,
    max: &'a mut Option<f64>,
    value: Option<f64>,
}

fn rows(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss) {
    let lang = data_lang(sh.config.general.language);
    let Some(f) = sh.session.filters.as_mut() else {
        return;
    };
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for p in &mut f.props {
            let text = format!("{}: {}", prop_name(t, s, &p.id), value(p.value));
            row(
                ui,
                t,
                &p.id,
                Row {
                    text: &text,
                    tag: "",
                    tip: s.prop_filter_hint.to_owned(),
                    enabled: &mut p.enabled,
                    min: &mut p.min,
                    max: &mut p.max,
                    value: Some(p.value),
                },
            );
        }
        for (i, x) in f.stats.iter_mut().enumerate() {
            let text = mod_text(&x.template, &x.text, lang);
            let (tag, tip) = (kind_tag(s, x), stat_tip(t, x, &text));
            row(
                ui,
                t,
                i,
                Row {
                    text: &text,
                    tag: &tag,
                    tip,
                    enabled: &mut x.enabled,
                    min: &mut x.min,
                    max: &mut x.max,
                    value: x.item_value,
                },
            );
        }
    });
}

/// Checkbox, the line with its kind under it, the bounds; a thin rule below.
fn row(ui: &mut Ui, t: &Tr, id: impl std::hash::Hash + std::fmt::Debug + Copy, r: Row) {
    let w = ui.available_width();
    let color = if *r.enabled { skin().text } else { skin().text_dim };
    let text_w = w - 24.0 - BOUNDS_W - 10.0;
    let g = ui
        .painter()
        .layout(r.text.to_owned(), semibold(14.0), color, text_w.max(60.0));
    let tag_h = if r.tag.is_empty() { 0.0 } else { 12.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, g.size().y + tag_h + 10.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::ZERO, skin().bg3.gamma_multiply(0.6));
    }
    p.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, skin().border_soft),
    );
    let top = rect.top() + 5.0;
    check(p, pos2(rect.left() + 8.0, top + 9.0), *r.enabled);
    let text_h = g.size().y;
    p.galley(pos2(rect.left() + 24.0, top), g, color);
    if !r.tag.is_empty() {
        p.text(
            pos2(rect.left() + 24.0, top + text_h - 2.0),
            Align2::LEFT_TOP,
            r.tag,
            regular(11.0),
            skin().text_faint,
        );
    }
    if r.value.is_some() {
        let field = Rect::from_min_size(
            pos2(rect.right() - BOUNDS_W, rect.center().y - 12.0),
            vec2(BOUNDS_W, 23.0),
        );
        // Editing a bound means the line is wanted.
        if bounds(ui, t, field, ("min-row", id), r.min, Some(r.max), r.value) {
            *r.enabled = true;
        }
    }
    let clicked = resp.clicked();
    if !r.tip.is_empty() {
        resp.on_hover_text(r.tip);
    }
    if clicked {
        *r.enabled = !*r.enabled;
    }
}

/// White box with a dark tick; only an outline while off.
fn check(p: &egui::Painter, c: egui::Pos2, on: bool) {
    let r = Rect::from_center_size(c, vec2(13.0, 13.0));
    if !on {
        p.rect_stroke(
            r,
            CornerRadius::same(2),
            Stroke::new(1.3, skin().text_dim),
            egui::StrokeKind::Inside,
        );
        return;
    }
    p.rect_filled(r, CornerRadius::same(2), skin().text);
    let tick = vec![c + vec2(-3.5, 0.2), c + vec2(-1.0, 2.8), c + vec2(3.7, -2.8)];
    p.add(egui::Shape::line(tick, Stroke::new(1.8, skin().bg0)));
}

/// "Collapse" on the left, "More filters" on the right.
fn fold_bar(ui: &mut Ui, s: &Ss, folded: bool, more: bool) {
    let h = 26.0;
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let left = Rect::from_min_size(bar.min, vec2(156.0, h));
    let fold = ui
        .interact(left, ui.scope_id().with("fold"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let label = if folded { s.expand } else { s.collapse };
    let g = ui
        .painter()
        .layout_no_wrap(s.more_filters.to_owned(), semibold(13.0), skin().text_dim);
    let right = Rect::from_min_max(pos2(bar.right() - g.size().x - 26.0, bar.top()), bar.max);
    let limits = ui
        .interact(right, ui.scope_id().with("limits"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let p = ui.painter();
    let fill = if fold.hovered() { skin().bg4 } else { skin().bg3 };
    p.rect_filled(left, CornerRadius::same(2), fill);
    let color = if fold.hovered() { skin().text } else { skin().text_dim };
    p.text(
        left.center() - vec2(8.0, 0.0),
        Align2::CENTER_CENTER,
        label,
        semibold(13.5),
        color,
    );
    arrow(p, pos2(left.right() - 16.0, left.center().y), !folded, color);
    let color = if limits.hovered() || more {
        skin().text
    } else {
        skin().text_dim
    };
    p.galley_with_override_text_color(pos2(right.left(), bar.center().y - g.size().y / 2.0), g, color);
    arrow(p, pos2(right.right() - 10.0, bar.center().y), more, color);
    if fold.clicked() {
        toggle(ui, "minimal-folded", folded);
    }
    if limits.clicked() {
        toggle(ui, "minimal-more", more);
    }
}

fn arrow(p: &egui::Painter, c: egui::Pos2, up: bool, color: egui::Color32) {
    let d = if up { -2.0 } else { 2.0 };
    let pts = vec![c + vec2(-4.0, -d), c + vec2(0.0, d), c + vec2(4.0, -d)];
    p.add(egui::Shape::line(pts, Stroke::new(1.5, color)));
}

/// Full-width search button: shown once a filter has changed.
pub(super) fn wide_button(ui: &mut Ui, text: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let k = if resp.hovered() { 0.42 } else { 0.28 };
    ui.painter().rect(
        r,
        CornerRadius::same(3),
        accent().gamma_multiply(k),
        Stroke::new(1.0, accent().gamma_multiply(0.8)),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .text(r.center(), Align2::CENTER_CENTER, text, semibold(14.0), skin().text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// "Matched: 31", the estimate in short, refresh, listing age, the trade site.
fn matched(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss) {
    let ready = sh.session.phase == Phase::Ready;
    if !ready {
        super::price_line(ui, sh, t, PriceLine::Slim);
        return;
    }
    let Some(r) = sh.session.result.clone() else {
        return;
    };
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(
            RichText::new(fmt1(s.matched_fmt, r.total_found))
                .size(13.5)
                .color(skin().text_dim),
        );
        if icon_button(ui, Icon::Refresh, false)
            .on_hover_text(t.btn_research)
            .clicked()
        {
            sh.session.search();
        }
        if let Some(f) = sh.session.filters.as_mut() {
            dropdown(ui, "min-age", 76.0, &mut f.max_age_days, &ages(t));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            super::trade_button(ui, sh, t);
        });
    });
    if sh.config.price_check.show_estimate {
        super::price_line(ui, sh, t, PriceLine::Slim);
    } else if let Some(m) = r.median_listed_ex {
        let (a, c) = price_parts(&r.rates, m, Some(super::price_currency(sh, &r)));
        let text = format!("{} {a} {}", t.median_listed, c.short());
        ui.add(Label::new(RichText::new(text).size(13.0).color(skin().text_dim)).truncate());
    }
}
