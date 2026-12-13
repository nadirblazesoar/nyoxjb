// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Filter editor: toggle mods, edit min/max, item-level filters. Edits only
//! `SearchFilters`; the original `ItemData` is never touched.

use egui::{DragValue, RichText, Ui, vec2};
use valtrix_poe_data::trade_data::Lang;
use valtrix_poe_data::{Affix, ItemData, ModKind};
use valtrix_pricecheck::filters::{RarityFilter, SearchFilters, StatFilter};

use super::format::{mod_job, mod_text, value};
use crate::i18n::{Tr, data_lang, fmt1, fmt2};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Implicit,
    Prefix,
    Suffix,
    Unique,
    Other,
    Runes,
}

fn group_of(s: &StatFilter) -> Group {
    match (s.kind, s.affix) {
        (ModKind::Implicit, _) => Group::Implicit,
        (ModKind::Rune | ModKind::Enchant, _) => Group::Runes,
        (ModKind::Unique, _) => Group::Unique,
        (_, Some(Affix::Prefix)) => Group::Prefix,
        (_, Some(Affix::Suffix)) => Group::Suffix,
        _ => Group::Other,
    }
}

pub fn show(ui: &mut Ui, sh: &mut Shared, t: &Tr, item: &ItemData) {
    let mut roll = sh.roll_multiplier;
    let ui_lang = sh.config.general.language;
    let lang = data_lang(ui_lang);
    let class = item.item_class.as_deref().map(|c| super::class_label(sh, c));
    let league = crate::i18n::league_name(&sh.config.price_check.league, lang);
    let Some(f) = sh.session.filters.as_mut() else {
        return;
    };

    ui.add_space(6.0);
    // Search scope: exact base or the whole item class.
    if let (Some(base), Some(class)) = (f.base_type.clone(), class) {
        let base = crate::game_text::name(&base);
        let resp = segmented(ui, &mut f.use_base_type, &[(true, base), (false, class.as_str())]);
        resp.on_hover_text(format!("{} / {}", t.filter_base, t.filter_class));
        ui.add_space(2.0);
    }
    // Always instant buyout (trade2 "securable") in the configured league.
    ui.label(
        RichText::new(format!("{}  ·  {}", t.status_instant, league))
            .size(12.0)
            .color(skin().text_faint),
    )
    .on_hover_text(t.filter_scope_hint);
    ui.add_space(2.0);
    egui::Grid::new("filter-grid")
        .num_columns(4)
        .spacing(vec2(10.0, 8.0))
        .show(ui, |ui| {
            let dim = |ui: &mut Ui, s: &str| ui.label(RichText::new(s).size(12.5).color(skin().text_dim));
            dim(ui, t.filter_age);
            dropdown(ui, "age", 84.0, &mut f.max_age_days, &ages(t));
            dim(ui, t.filter_corrupted);
            corrupted_dropdown(ui, t, f, 118.0);
            ui.end_row();
            if let Some(ilvl) = f.item_level_min.as_mut() {
                ui.checkbox(
                    &mut f.use_item_level,
                    RichText::new(t.filter_ilvl).size(12.5).color(skin().text_dim),
                );
                ui.add_enabled(f.use_item_level, DragValue::new(ilvl).range(1..=100).speed(0.2));
            }
            // A unique is searched by its name.
            if !matches!(f.rarity, RarityFilter::Any | RarityFilter::Unique) {
                dim(ui, t.filter_rarity);
                rarity_dropdown(ui, t, f, ui_lang, 118.0);
            }
            ui.end_row();
        });
    single_mod_box(ui, t, f);
    if roll_slider(ui, t, &mut roll) {
        f.apply_roll_multiplier(roll);
    }
    sh.roll_multiplier = roll;

    // The item's own numbers the trade site filters by (damage, defences, a gem's level).
    if !f.props.is_empty() {
        let s = crate::pages::settings::strings::ss(ui_lang);
        ui.add_space(10.0);
        caption(ui, &format!("{}  ·  {}", t.group_props, f.props.len()));
        for (i, p) in f.props.iter_mut().enumerate() {
            prop_row(ui, t, s, p, i);
        }
    }

    ui.add_space(6.0);
    let groups = [
        (Group::Implicit, t.group_implicit),
        (Group::Prefix, t.group_prefix),
        (Group::Suffix, t.group_suffix),
        (Group::Unique, t.group_unique),
        (Group::Other, t.group_other),
        (Group::Runes, t.group_runes),
    ];
    for (group, title) in groups {
        let idx: Vec<usize> = (0..f.stats.len()).filter(|i| group_of(&f.stats[*i]) == group).collect();
        if idx.is_empty() {
            continue;
        }
        ui.add_space(4.0);
        caption(ui, &format!("{title}  ·  {}", idx.len()));
        for i in idx {
            stat_row(ui, t, &mut f.stats[i], i, item.advanced_format, lang);
        }
    }
}

/// The rarely changed limits (minimal and game-like overlays, behind one line there).
/// `roll`: with the roll slider.
pub(super) fn more_limits(ui: &mut Ui, sh: &mut Shared, t: &Tr, with_roll: bool) {
    let mut roll = sh.roll_multiplier;
    let lang = sh.config.general.language;
    let Some(f) = sh.session.filters.as_mut() else {
        return;
    };
    ui.horizontal(|ui| {
        let dim = |ui: &mut Ui, s: &str| ui.label(RichText::new(s).size(12.5).color(skin().text_dim));
        dim(ui, t.filter_corrupted);
        corrupted_dropdown(ui, t, f, 92.0);
        if !matches!(f.rarity, RarityFilter::Any | RarityFilter::Unique) {
            dim(ui, t.filter_rarity);
            rarity_dropdown(ui, t, f, lang, 92.0);
        }
    });
    single_mod_box(ui, t, f);
    if with_roll && roll_slider(ui, t, &mut roll) {
        f.apply_roll_multiplier(roll);
    }
    sh.roll_multiplier = roll;
}

/// Min and max of a filter in one dark field, as both reference overlays have them.
/// An empty bound shows its name; a right click empties it. True when changed.
pub(super) fn bounds(
    ui: &mut Ui,
    t: &Tr,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    min: &mut Option<f64>,
    max: Option<&mut Option<f64>>,
    fallback: Option<f64>,
) -> bool {
    let p = ui.painter();
    p.rect_filled(rect, egui::CornerRadius::same(2), skin().bg0);
    let mut cells = vec![(min, t.min)];
    cells.extend(max.map(|m| (m, t.max)));
    let w = rect.width() / cells.len() as f32;
    if cells.len() > 1 {
        p.vline(
            rect.center().x,
            rect.y_range().shrink(2.0),
            egui::Stroke::new(1.0, skin().border_soft),
        );
    }
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect));
    child.spacing_mut().button_padding = vec2(2.0, 1.0);
    let v = &mut child.visuals_mut().widgets;
    for (state, fill) in [
        (&mut v.inactive, egui::Color32::TRANSPARENT),
        (&mut v.hovered, skin().bg4),
        (&mut v.active, skin().bg4),
    ] {
        state.bg_stroke = egui::Stroke::NONE;
        state.weak_bg_fill = fill;
        state.bg_fill = fill;
    }
    let mut changed = false;
    for (i, (value, name)) in cells.into_iter().enumerate() {
        let cell = egui::Rect::from_min_size(rect.min + vec2(w * i as f32, 0.0), vec2(w, rect.height()));
        changed |= bound(&mut child, cell, value, fallback, name);
    }
    changed
}

fn bound(ui: &mut Ui, cell: egui::Rect, v: &mut Option<f64>, fallback: Option<f64>, name: &str) -> bool {
    let Some(x) = v else {
        let empty = egui::Button::new(RichText::new(name).size(12.0).color(skin().text_faint))
            .wrap_mode(egui::TextWrapMode::Extend);
        if ui.put(cell, empty).clicked() {
            *v = fallback.or(Some(0.0));
            return true;
        }
        return false;
    };
    let speed = (x.abs() * 0.01).max(0.01);
    let small = x.abs() < 20.0 && x.fract() != 0.0;
    let drag = DragValue::new(x)
        .speed(if small { speed } else { speed.max(0.1) })
        .max_decimals(if small { 2 } else { 1 })
        .custom_formatter(|n, _| value(n));
    let resp = ui.put(cell, drag).on_hover_text(name);
    if resp.secondary_clicked() {
        *v = None;
        return true;
    }
    resp.changed()
}

/// Trade name of a property filter in the interface language.
pub(super) fn prop_name<'a>(t: &'a Tr, s: &'a crate::pages::settings::strings::Ss, id: &'a str) -> &'a str {
    match id {
        "dps" => t.item_dps,
        "pdps" => t.item_phys,
        "edps" => t.item_elem,
        "crit" => s.p_crit,
        "aps" => s.p_aps,
        "block" => s.p_block,
        "ar" => s.p_armour,
        "ev" => s.p_evasion,
        "es" => s.p_es,
        "spirit" => s.p_spirit,
        "gem_level" => s.p_gem_level,
        "gem_sockets" => t.item_sockets,
        "quality" => s.p_quality,
        "area_level" => s.p_area_level,
        other => other,
    }
}

pub(super) fn ages(t: &Tr) -> Vec<(u32, String)> {
    [1u32, 3, 7, 14, 30, 60]
        .into_iter()
        .map(|d| (d, fmt1(t.days_fmt, d)))
        .collect()
}

fn corrupted_dropdown(ui: &mut Ui, t: &Tr, f: &mut SearchFilters, width: f32) {
    let tri: Vec<(Option<bool>, String)> = [None, Some(true), Some(false)]
        .into_iter()
        .map(|v| (v, tri_text(t, v).to_owned()))
        .collect();
    dropdown(ui, "corrupted", width, &mut f.corrupted, &tri);
}

fn rarity_dropdown(ui: &mut Ui, t: &Tr, f: &mut SearchFilters, lang: valtrix_core::config::Language, width: f32) {
    let c = crate::pages::craft::strings::ct(lang);
    let options = [
        (RarityFilter::NonUnique, t.filter_rarity_any.to_owned()),
        (RarityFilter::Normal, c.rarity_normal.to_owned()),
        (RarityFilter::Magic, c.rarity_magic.to_owned()),
        (RarityFilter::Rare, c.rarity_rare.to_owned()),
    ];
    dropdown(ui, "rarity", width, &mut f.rarity, &options);
}

fn single_mod_box(ui: &mut Ui, t: &Tr, f: &mut SearchFilters) {
    if let Some(single) = f.single_mod.as_mut() {
        ui.checkbox(
            single,
            RichText::new(t.filter_single_mod).size(12.5).color(skin().text_dim),
        );
    }
}

/// True when the multiplier was moved.
fn roll_slider(ui: &mut Ui, t: &Tr, roll: &mut f64) -> bool {
    ui.horizontal(|ui| {
        ui.label(RichText::new(t.filter_roll).size(12.5).color(skin().text_dim));
        ui.add(
            egui::Slider::new(roll, 0.5..=1.5)
                .custom_formatter(|v, _| format!("{:.0}%", v * 100.0))
                .step_by(0.05),
        )
        .changed()
    })
    .inner
}

/// Colour of a modifier by its kind.
pub(super) fn stat_color(s: &StatFilter) -> egui::Color32 {
    if s.fractured {
        MOD_FRACTURED
    } else if s.desecrated {
        MOD_DESECRATED
    } else {
        match s.kind {
            ModKind::Implicit => MOD_IMPLICIT,
            ModKind::Enchant | ModKind::Rune => MOD_ENCHANT,
            ModKind::Crafted => MOD_CRAFTED,
            _ => MOD_EXPLICIT,
        }
    }
}

/// Game text and roll range of a modifier, shown on hover.
pub(super) fn stat_tip(t: &Tr, s: &StatFilter, shown: &str) -> String {
    let mut tip = Vec::new();
    if shown != s.text {
        tip.push(s.text.clone()); // original game text
    }
    if let (Some(v), Some((lo, hi))) = (s.item_value, s.item_range) {
        tip.push(fmt2(
            t.roll_tooltip_fmt,
            value(v),
            format!("{}–{}", value(lo), value(hi)),
        ));
    }
    tip.join("\n")
}

fn stat_row(ui: &mut Ui, t: &Tr, s: &mut StatFilter, i: usize, advanced: bool, lang: Lang) {
    let mod_color = stat_color(s);
    let text_color = if s.enabled {
        mod_color
    } else {
        mod_color.gamma_multiply(0.45)
    };
    // Fixed-width text column so the inputs line up in one column: the checkbox and the
    // tier tag before it, the roll meter and two inputs after it.
    let gap = 5.0;
    let check_w = ui.spacing().interact_size.y;
    let text_w = (ui.available_width() - check_w - 26.0 - 26.0 - 2.0 * 52.0 - 5.0 * gap).max(80.0);
    let shown = mod_text(&s.template, &s.text, lang);
    let text = ui.fonts_mut(|f| f.layout_job(mod_job(&shown, text_color, 13.0, text_w)));
    // The height is set before anything is placed: a row that grows while it is filled
    // centres each item differently.
    let height = text.size().y.max(BOUND_H);
    let size = vec2(ui.available_width(), height);
    ui.push_id(i, |ui| {
        ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.add_sized(vec2(check_w, height), egui::Checkbox::without_text(&mut s.enabled));
            let tag = tier_tag(s);
            let tag_color = match s.tier {
                Some(1) => accent_hi(),
                Some(2 | 3) => accent(),
                Some(_) => skin().text_dim,
                None => skin().text_faint,
            };
            let (rect, _) = ui.allocate_exact_size(vec2(26.0, 18.0), egui::Sense::hover());
            if !tag.is_empty() {
                let bg = if s.tier == Some(1) {
                    accent().gamma_multiply(0.16)
                } else {
                    skin().bg3
                };
                ui.painter().rect_filled(rect, egui::CornerRadius::same(R_SM), bg);
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    tag,
                    regular(11.0),
                    tag_color,
                );
            }
            let (rect, resp) = ui.allocate_exact_size(vec2(text_w, text.size().y), egui::Sense::hover());
            ui.painter().galley(rect.min, text, text_color);
            let tip = stat_tip(t, s, &shown);
            if !tip.is_empty() {
                resp.on_hover_text(tip);
            }
            // Roll position inside the tier range (advanced format only).
            match (advanced, s.item_value, s.item_range) {
                (true, Some(v), Some((lo, hi))) if hi > lo => {
                    roll_meter(ui, (v - lo) / (hi - lo));
                }
                _ => {
                    ui.allocate_exact_size(vec2(26.0, 6.0), egui::Sense::hover());
                }
            }
            let changed_min = opt_value(ui, &mut s.min, s.item_value, t.min, 52.0);
            let changed_max = opt_value(ui, &mut s.max, s.item_value, t.max, 52.0);
            if changed_min || changed_max {
                s.enabled = true; // editing a bound implies the user wants it
            }
        });
    });
}

/// One of the item's own numbers as a filter: the same columns as a modifier's row.
fn prop_row(
    ui: &mut Ui,
    t: &Tr,
    s: &crate::pages::settings::strings::Ss,
    p: &mut valtrix_pricecheck::filters::PropFilter,
    i: usize,
) {
    let color = if p.enabled {
        skin().text
    } else {
        skin().text.gamma_multiply(0.45)
    };
    let gap = 5.0;
    let check_w = ui.spacing().interact_size.y;
    let text_w = (ui.available_width() - check_w - 26.0 - 26.0 - 2.0 * 52.0 - 5.0 * gap).max(80.0);
    let name = prop_name(t, s, &p.id).to_owned();
    let size = vec2(ui.available_width(), BOUND_H);
    ui.push_id(("prop", i), |ui| {
        ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.add_sized(vec2(check_w, BOUND_H), egui::Checkbox::without_text(&mut p.enabled));
            // The tier tag's column stays empty: the numbers line up with the modifiers'.
            ui.allocate_exact_size(vec2(26.0, 18.0), egui::Sense::hover());
            let (rect, _) = ui.allocate_exact_size(vec2(text_w, 18.0), egui::Sense::hover());
            ui.painter().text(
                rect.left_center(),
                egui::Align2::LEFT_CENTER,
                format!("{name}: {}", value(p.value)),
                regular(13.0),
                color,
            );
            ui.allocate_exact_size(vec2(26.0, 6.0), egui::Sense::hover());
            let changed_min = opt_value(ui, &mut p.min, Some(p.value), t.min, 52.0);
            let changed_max = opt_value(ui, &mut p.max, Some(p.value), t.max, 52.0);
            if changed_min || changed_max {
                p.enabled = true; // editing a bound implies the user wants it
            }
        });
    });
}

pub(super) fn tier_tag(s: &StatFilter) -> String {
    let prefix = match (s.kind, s.affix) {
        (ModKind::Implicit, _) => "I",
        (ModKind::Rune, _) => "R",
        (ModKind::Enchant, _) => "E",
        (ModKind::Unique, _) => "U",
        (_, Some(Affix::Prefix)) => "P",
        (_, Some(Affix::Suffix)) => "S",
        _ => return String::new(),
    };
    match s.tier {
        Some(tier) => format!("{prefix}{tier}"),
        None => prefix.to_owned(),
    }
}

/// Height of a bound's field.
const BOUND_H: f32 = 30.0;

/// Optional numeric bound: a drag value when set, a "—" button when empty.
/// Right-click clears it. Returns true when changed.
fn opt_value(ui: &mut Ui, v: &mut Option<f64>, fallback: Option<f64>, hint: &str, width: f32) -> bool {
    let size = vec2(width, BOUND_H);
    match v {
        Some(x) => {
            let speed = (x.abs() * 0.01).max(0.1);
            let resp = ui
                .add_sized(
                    size,
                    DragValue::new(x)
                        .speed(speed)
                        .max_decimals(1)
                        .custom_formatter(|n, _| value(n)),
                )
                .on_hover_text(hint);
            if resp.secondary_clicked() {
                *v = None;
                return true;
            }
            resp.changed()
        }
        None => {
            let resp = ui
                .add_sized(
                    size,
                    egui::Button::new(RichText::new("—").color(skin().text_faint)).fill(skin().bg0),
                )
                .on_hover_text(hint);
            if resp.clicked() {
                *v = fallback.or(Some(0.0));
                return true;
            }
            false
        }
    }
}

pub(super) fn tri_text(t: &Tr, v: Option<bool>) -> &'static str {
    match v {
        None => t.any,
        Some(true) => t.yes,
        Some(false) => t.no,
    }
}
