// free signals: https://194-242-56-10.sslip.io/m/gh
//! The crafted item drawn like an in-game tooltip: rarity header with the base art,
//! its numbers (damage, defences) with the change since the previous step, implicits,
//! then prefixes and suffixes with tier badges, what each gives, roll meters and open
//! slots.

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, pos2, vec2,
};
use valtrix_core::config::Language;
use valtrix_craft::craft::Event;
use valtrix_craft::data::{PropVal, data};
use valtrix_craft::pool::base_pool;
use valtrix_craft::{CraftItem, Goal, ItemStats, Metric, Rarity, RolledMod, Side};

use super::strings::{Ct, class_label, tag_label};
use crate::game_text as gt;
use crate::i18n::{fmt1, fmt2, tr};
use crate::icons::Icons;
use crate::theme::*;
use crate::widgets::*;

pub fn rarity_color(r: Rarity) -> Color32 {
    match r {
        Rarity::Normal => RARITY_NORMAL,
        Rarity::Magic => RARITY_MAGIC,
        Rarity::Rare => RARITY_RARE,
    }
}

pub fn rarity_name(s: &Ct, r: Rarity) -> &'static str {
    match r {
        Rarity::Normal => s.rarity_normal,
        Rarity::Magic => s.rarity_magic,
        Rarity::Rare => s.rarity_rare,
    }
}

/// Colour of a tier badge: tier 1 in the accent, low tiers fade to neutral.
pub fn tier_color(tier: u32, of: u32) -> Color32 {
    let q = if of <= 1 {
        1.0
    } else {
        1.0 - (tier.saturating_sub(1) as f32 / (of - 1) as f32)
    };
    lerp_color(NEUTRAL, accent_hi(), q * q)
}

/// What an affix does for the saved build: DPS and EHP in %, `None` while calculating.
pub type OnBuild<'a> = &'a dyn Fn(usize) -> Option<Option<(f64, f64)>>;

pub struct ItemView<'a> {
    pub item: &'a CraftItem,
    /// The item one step before.
    pub prev: Option<&'a CraftItem>,
    pub events: &'a [Event],
    pub goals: &'a [Goal],
    /// Asked only while an affix's tooltip is open; the outer `None`: no saved build.
    pub on_build: OnBuild<'a>,
}

/// Draws the card; returns a quality the user set.
pub fn item_card(ui: &mut Ui, s: &Ct, lang: Language, icons: &Icons, v: &ItemView) -> Option<u32> {
    let item = v.item;
    let mut quality = None;
    let color = if item.corrupted {
        DANGER
    } else {
        rarity_color(item.rarity)
    };
    let width = ui.available_width();
    let glow_idx = ui.painter().add(egui::Shape::Noop);
    let resp = Frame::new()
        .fill(skin().bg1)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(R_LG))
        .show(ui, |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 2.0;
            header(ui, s, lang, icons, item, color);
            Frame::new().inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
                ui.set_width(width - 28.0);
                // The card never shrinks while the same base is crafted (undo, a mod
                // removed), so the currency below it stays where the mouse is.
                let top = ui.cursor().top();
                quality = body(ui, s, lang, v, color);
                let natural = ui.cursor().top() - top;
                let id = ui.make_persistent_id(("craft-card-h", item.base));
                let tallest = ui.ctx().data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0).max(natural);
                ui.ctx().data_mut(|d| d.insert_temp(id, tallest));
                if tallest > natural + 0.5 {
                    ui.add_space(tallest - natural);
                }
            });
        })
        .response;
    if !flat() {
        let shadow = egui::epaint::Shadow {
            offset: [0, 6],
            blur: 26,
            spread: 0,
            color: color.gamma_multiply(0.08 * glow_k()),
        };
        ui.painter()
            .set(glow_idx, shadow.as_shape(resp.rect, CornerRadius::same(R_LG)));
    }
    quality
}

fn header(ui: &mut Ui, s: &Ct, lang: Language, icons: &Icons, item: &CraftItem, color: Color32) {
    let band_idx = ui.painter().add(egui::Shape::Noop);
    let width = ui.available_width();
    let r = Frame::new()
        .inner_margin(Margin {
            left: 14,
            right: 14,
            top: 12,
            bottom: 10,
        })
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            ui.horizontal(|ui| {
                let (art_r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                if !flat() {
                    glow(ui.painter(), art_r.shrink(14.0), 12, color, 0.3);
                }
                super::picker::art(ui, icons, item.base_name(), art_r);
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    // Imported rares keep their name; crafted ones show the base.
                    match item.name.as_deref().filter(|_| item.rarity == Rarity::Rare) {
                        Some(name) => {
                            ui.add(egui::Label::new(sb(name, 16.0).color(color)).wrap());
                            ui.label(
                                RichText::new(gt::name(item.base_name()))
                                    .size(13.0)
                                    .color(color.gamma_multiply(0.8)),
                            );
                        }
                        None => {
                            ui.add(egui::Label::new(sb(gt::name(item.base_name()), 16.0).color(color)).wrap());
                        }
                    }
                    ui.label(
                        RichText::new(format!(
                            "{}  ·  {}  ·  {}",
                            rarity_name(s, item.rarity),
                            class_label(item.class(), lang),
                            fmt1(s.ilvl_fmt, item.ilvl)
                        ))
                        .size(12.0)
                        .color(skin().text_faint),
                    );
                });
            });
        })
        .response
        .rect;
    let band = Rect::from_min_max(r.min, pos2(r.min.x + width, r.max.y));
    let p = ui.painter();
    let corners = CornerRadius {
        nw: R_LG,
        ne: R_LG,
        sw: 0,
        se: 0,
    };
    p.set(
        band_idx,
        egui::Shape::rect_filled(
            band.shrink(0.5),
            corners,
            color.gamma_multiply(if flat() { 0.05 } else { 0.09 }),
        ),
    );
    p.line_segment(
        [
            pos2(band.left() + 10.0, band.bottom()),
            pos2(band.right() - 10.0, band.bottom()),
        ],
        Stroke::new(1.0, color.gamma_multiply(0.35)),
    );
}

fn body(ui: &mut Ui, s: &Ct, lang: Language, v: &ItemView, color: Color32) -> Option<u32> {
    let (item, events) = (v.item, v.events);
    let b = &data().bases[item.base];
    let stats = ItemStats::of(item);
    let mut quality = None;
    if stats.metric().is_some() {
        quality = numbers(ui, s, lang, item, &stats, v.prev.map(ItemStats::of));
        ui.add_space(4.0);
    }
    let req = req_text(s, b.req);
    if !req.is_empty() {
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(format!("{} {req}", s.requires))
                    .size(12.0)
                    .color(skin().text_faint),
            );
        });
        separator(ui, color);
    }
    if !item.enchants.is_empty() {
        for m in &item.enchants {
            simple_mod(ui, s, item, m, MOD_ENCHANT);
        }
        separator(ui, color);
    }
    if !item.runes.is_empty() {
        for m in &item.runes {
            simple_mod(ui, s, item, m, MOD_ENCHANT);
        }
        separator(ui, color);
    }
    if !item.implicits.is_empty() {
        for m in &item.implicits {
            simple_mod(ui, s, item, m, MOD_IMPLICIT);
        }
        separator(ui, color);
    }
    let added: Vec<&RolledMod> = events
        .iter()
        .filter_map(|e| match e {
            Event::Added(m) | Event::Fractured(m) => Some(m),
            _ => None,
        })
        .collect();
    let (max_p, max_s) = item.limits();
    // The affix block takes the room of a rare's three prefixes and three suffixes from
    // the start: normal → magic → rare adds rows without moving what is below.
    let affix_top = ui.cursor().top();
    if item.rarity == Rarity::Normal && item.affixes.is_empty() {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(s.no_affixes).size(12.0).color(skin().text_faint));
        });
    } else {
        for (side, max, label) in [
            (Side::Prefix, max_p, s.prefixes_fmt),
            (Side::Suffix, max_s, s.suffixes_fmt),
        ] {
            let count = item.count(side);
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                caption(ui, &fmt2(label, count, max));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    slot_pips(ui, count, max);
                });
            });
            for (i, m) in item.affixes.iter().enumerate().filter(|(_, m)| m.side == Some(side)) {
                affix_row(ui, s, lang, v, &stats, i, added.contains(&m));
            }
            for _ in count..max {
                open_row(
                    ui,
                    if side == Side::Prefix {
                        s.open_prefix
                    } else {
                        s.open_suffix
                    },
                );
            }
            ui.add_space(4.0);
        }
        // Unmapped lines without a side.
        for (i, _) in item.affixes.iter().enumerate().filter(|(_, m)| m.side.is_none()) {
            affix_row(ui, s, lang, v, &stats, i, false);
        }
    }
    let gap = ui.spacing().item_spacing.y;
    let caption_h = ui.text_style_height(&egui::TextStyle::Small).max(14.0);
    let rare_block = 2.0 * (2.0 + caption_h + gap + 4.0) + 6.0 * (OPEN_ROW_H + gap);
    let used = ui.cursor().top() - affix_top;
    if used < rare_block {
        ui.add_space(rare_block - used);
    }
    if item.extra_sockets > 0 || item.corrupted {
        separator(ui, color);
        ui.vertical_centered(|ui| {
            if item.extra_sockets > 0 {
                ui.label(
                    RichText::new(fmt1(s.sockets_fmt, item.extra_sockets))
                        .size(12.0)
                        .color(MOD_ENCHANT),
                );
            }
            if item.corrupted {
                ui.label(sb(s.corrupted, 13.0).color(DANGER));
            }
        });
    }
    quality
}

const PHYSICAL: Color32 = Color32::from_rgb(0xd6, 0xc4, 0xa6);
const FIRE: Color32 = Color32::from_rgb(0xff, 0x7a, 0x48);
const COLD: Color32 = Color32::from_rgb(0x6c, 0xb8, 0xff);
const LIGHTNING: Color32 = Color32::from_rgb(0xff, 0xdf, 0x5a);
const CHAOS: Color32 = Color32::from_rgb(0xd0, 0x6c, 0xd8);

/// A change as `+35` / `−4.5`; `None` when it would read as zero.
pub fn signed(v: f64) -> Option<(String, Color32)> {
    let a = v.abs();
    let text = if a >= 9.95 {
        format!("{a:.0}")
    } else {
        format!("{a:.1}")
    };
    let text = text.strip_suffix(".0").unwrap_or(&text).to_owned();
    (text != "0").then(|| {
        if v > 0.0 {
            (format!("+{text}"), OK)
        } else {
            (format!("−{text}"), DANGER)
        }
    })
}

/// Name of the number an item is judged by.
pub fn metric_name(s: &Ct, lang: Language, m: Metric) -> &'static str {
    match m {
        Metric::Dps => tr(lang).item_dps,
        Metric::Defence => s.st_defence,
    }
}

/// The item's numbers: the main one large, its parts as a bar, the others in cells.
fn numbers(
    ui: &mut Ui,
    s: &Ct,
    lang: Language,
    item: &CraftItem,
    now: &ItemStats,
    prev: Option<ItemStats>,
) -> Option<u32> {
    let t = tr(lang);
    let metric = now.metric()?;
    let delta = |f: fn(&ItemStats) -> f64| prev.as_ref().and_then(|p| signed(f(now) - f(p)));
    let mut quality = None;
    let whole = |v: f64| format!("{v:.0}");
    let block = Frame::new()
        .fill(skin().bg2)
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(sb(whole(now.score()), 26.0).color(skin().text));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add_space(3.0);
                    match delta(ItemStats::score) {
                        Some((d, c)) => ui.label(sb(d, 12.5).color(c)),
                        None => ui.label(RichText::new(" ").size(12.5)),
                    };
                    ui.label(
                        RichText::new(metric_name(s, lang, metric))
                            .size(11.0)
                            .color(skin().text_faint),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let mut q = item.quality;
                    let drag = egui::DragValue::new(&mut q).range(0..=30).speed(0.2).suffix("%");
                    if ui.add(drag).on_hover_text(s.st_quality_tip).changed() {
                        quality = Some(q);
                    }
                    ui.label(RichText::new(s.st_quality).size(12.0).color(skin().text_faint));
                });
            });
            let half = |r: [f64; 2]| (r[0] + r[1]) / 2.0;
            let parts: Vec<(f64, Color32)> = match metric {
                Metric::Dps => vec![
                    (half(now.physical), PHYSICAL),
                    (half(now.fire), FIRE),
                    (half(now.cold), COLD),
                    (half(now.lightning), LIGHTNING),
                    (half(now.chaos), CHAOS),
                ],
                Metric::Defence => vec![(now.armour, PHYSICAL), (now.evasion, OK), (now.energy_shield, COLD)],
            };
            split_bar(ui, &parts);
            if metric == Metric::Dps {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    for (r, c) in [
                        (now.physical, PHYSICAL),
                        (now.fire, FIRE),
                        (now.cold, COLD),
                        (now.lightning, LIGHTNING),
                        (now.chaos, CHAOS),
                    ] {
                        if r[1] > 0.0 {
                            ui.label(sb(format!("{:.0}-{:.0}", r[0], r[1]), 12.5).color(c));
                        }
                    }
                });
            }
            type Cell<'a> = (&'a str, String, Option<(String, Color32)>);
            let mut cells: Vec<Cell> = Vec::new();
            if metric == Metric::Dps {
                cells.push((t.item_phys, whole(now.physical_dps()), delta(ItemStats::physical_dps)));
                if now.elemental_dps() > 0.0 {
                    cells.push((t.item_elem, whole(now.elemental_dps()), delta(ItemStats::elemental_dps)));
                }
                if now.chaos_dps() > 0.0 {
                    cells.push((t.item_chaos, whole(now.chaos_dps()), delta(ItemStats::chaos_dps)));
                }
                cells.push((
                    t.item_aps,
                    format!("{:.2}", now.aps),
                    delta2(now.aps, prev.map(|p| p.aps)),
                ));
                cells.push((
                    t.item_crit,
                    format!("{:.2}%", now.crit),
                    delta2(now.crit, prev.map(|p| p.crit)),
                ));
            } else {
                for (name, v, d) in [
                    (s.p_armour, now.armour, delta(|s| s.armour)),
                    (s.p_evasion, now.evasion, delta(|s| s.evasion)),
                    (s.p_es, now.energy_shield, delta(|s| s.energy_shield)),
                ] {
                    if v > 0.0 {
                        cells.push((name, whole(v), d));
                    }
                }
                if now.block > 0.0 {
                    cells.push((s.p_block, format!("{:.0}%", now.block), delta(|s| s.block)));
                }
            }
            let cols = (((w + 8.0) / 78.0) as usize).clamp(1, cells.len().max(1));
            let cw = w / cols as f32;
            for row in cells.chunks(cols) {
                let (r, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
                for (i, (name, value, d)) in row.iter().enumerate() {
                    let x = r.left() + i as f32 * cw;
                    let mut job =
                        LayoutJob::simple_singleline((*name).to_owned(), FontId::proportional(11.0), skin().text_faint);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(cw - 8.0);
                    let g = ui.fonts_mut(|f| f.layout_job(job));
                    let p = ui.painter();
                    p.galley(pos2(x, r.top()), g, skin().text_faint);
                    let vr = p.text(
                        pos2(x, r.bottom()),
                        Align2::LEFT_BOTTOM,
                        value,
                        semibold(13.5),
                        skin().text,
                    );
                    if let Some((d, c)) = d {
                        p.text(
                            pos2(vr.right() + 5.0, r.bottom() - 1.0),
                            Align2::LEFT_BOTTOM,
                            d,
                            semibold(11.0),
                            *c,
                        );
                    }
                }
            }
        })
        .response;
    if prev.is_some() {
        block.on_hover_text(s.st_delta_tip);
    }
    quality
}

/// [`signed`] with two decimals (attack speed, crit).
fn delta2(now: f64, prev: Option<f64>) -> Option<(String, Color32)> {
    let d = now - prev?;
    (d.abs() >= 0.005).then(|| {
        if d > 0.0 {
            (format!("+{d:.2}"), OK)
        } else {
            (format!("−{:.2}", -d), DANGER)
        }
    })
}

/// One bar split by the size of its parts.
fn split_bar(ui: &mut Ui, parts: &[(f64, Color32)]) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(2), skin().bg4);
    let total: f64 = parts.iter().map(|x| x.0).sum();
    let mut x = r.left();
    for (v, c) in parts.iter().filter(|x| x.0 > 0.0) {
        let w = r.width() * (v / total) as f32;
        let seg = Rect::from_min_max(pos2(x, r.top()), pos2((x + w - 1.0).max(x + 1.0), r.bottom()));
        p.rect_filled(seg, CornerRadius::same(2), *c);
        x += w;
    }
}

pub fn prop_lines(s: &Ct, p: &valtrix_craft::data::Props) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut push = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            out.push((k.to_owned(), v));
        }
    };
    push(s.p_armour, p.armour.map(PropVal::text));
    push(s.p_evasion, p.evasion.map(PropVal::text));
    push(s.p_es, p.energy_shield.map(PropVal::text));
    push(s.p_block, p.block.map(|v| format!("{}%", v.text())));
    if let (Some(a), Some(b)) = (p.phys_min, p.phys_max) {
        push(s.p_phys, Some(format!("{}-{}", a.text(), b.text())));
    }
    push(s.p_crit, p.crit.map(|v| format!("{:.2}%", v.max() / 100.0)));
    push(
        s.p_aps,
        p.attack_time
            .filter(|v| v.max() > 0.0)
            .map(|v| format!("{:.2}", 1000.0 / v.max())),
    );
    out
}

pub fn req_text(s: &Ct, r: [u32; 4]) -> String {
    let mut parts = Vec::new();
    for (v, k) in r.iter().zip([s.r_lvl, s.r_str, s.r_dex, s.r_int]) {
        if *v > 0 {
            parts.push(format!("{k} {v}"));
        }
    }
    parts.join(", ")
}

/// Separator that fades out to both sides, in the rarity colour.
pub fn separator(ui: &mut Ui, color: Color32) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    let mut m = egui::Mesh::default();
    let mid = r.center().x;
    let c = color.gamma_multiply(0.45);
    let clear = color.gamma_multiply(0.0);
    for (x0, x1, c0, c1) in [(r.left(), mid, clear, c), (mid, r.right(), c, clear)] {
        let i = m.vertices.len() as u32;
        m.colored_vertex(pos2(x0, r.top()), c0);
        m.colored_vertex(pos2(x1, r.top()), c1);
        m.colored_vertex(pos2(x1, r.bottom()), c1);
        m.colored_vertex(pos2(x0, r.bottom()), c0);
        m.add_triangle(i, i + 1, i + 2);
        m.add_triangle(i, i + 2, i + 3);
    }
    ui.painter().add(egui::Shape::Mesh(m.into()));
    ui.add_space(4.0);
}

fn slot_pips(ui: &mut Ui, count: usize, max: usize) {
    let (r, _) = ui.allocate_exact_size(vec2(max as f32 * 10.0, 10.0), Sense::hover());
    let p = ui.painter();
    for i in 0..max {
        // Right-to-left layout: draw left to right inside the allocated rect.
        let c = pos2(r.left() + 5.0 + i as f32 * 10.0, r.center().y);
        if i < count {
            p.circle_filled(c, 3.0, accent());
        } else {
            p.circle_stroke(c, 2.6, Stroke::new(1.0, skin().text_faint));
        }
    }
}

fn simple_mod(ui: &mut Ui, s: &Ct, item: &CraftItem, m: &RolledMod, color: Color32) {
    let resp = ui
        .vertical_centered(|ui| {
            ui.add(egui::Label::new(RichText::new(gt::stat_string(m.text())).size(12.5).color(color)).wrap())
        })
        .inner;
    mod_tooltip(ui, s, None, item, m, &resp, |_| {});
}

/// Height of an empty affix slot (and about one affix line).
const OPEN_ROW_H: f32 = 28.0;

fn open_row(ui: &mut Ui, label: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), OPEN_ROW_H), Sense::hover());
    let p = ui.painter();
    let box_r = r.shrink2(vec2(0.0, 2.0));
    // Dashed outline.
    let dash = 5.0;
    let stroke = Stroke::new(1.0, skin().border);
    let mut x = box_r.left();
    while x < box_r.right() {
        let x1 = (x + dash).min(box_r.right());
        p.line_segment([pos2(x, box_r.top()), pos2(x1, box_r.top())], stroke);
        p.line_segment([pos2(x, box_r.bottom()), pos2(x1, box_r.bottom())], stroke);
        x += dash * 2.0;
    }
    p.line_segment([box_r.left_top(), box_r.left_bottom()], stroke);
    p.line_segment([box_r.right_top(), box_r.right_bottom()], stroke);
    p.text(
        box_r.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(12.0),
        skin().text_faint,
    );
}

/// One affix: tier, text, what it gives the item and where the roll sits. Everything is
/// centred on the row, so one- and two-line texts line up with the badge.
fn affix_row(ui: &mut Ui, s: &Ct, lang: Language, v: &ItemView, stats: &ItemStats, i: usize, is_new: bool) {
    const BADGE: f32 = 28.0;
    const METER: f32 = 26.0;
    let (item, m) = (v.item, &v.item.affixes[i]);
    let tier = m.id.and_then(|id| base_pool(item.base).tier(id));
    let color = if m.id.is_none() {
        skin().text_faint
    } else if m.fractured {
        MOD_FRACTURED
    } else if m.desecrated {
        MOD_DESECRATED
    } else {
        MOD_EXPLICIT
    };
    let wanted = v.goals.iter().any(|g| g.met_by(item.base, m));
    let gives = stats
        .metric()
        .and_then(|_| signed(stats.score() - ItemStats::without(item, i).score()));
    let mut chips: Vec<(&str, Color32)> = Vec::new();
    if is_new {
        chips.push((s.new_mod, accent_hi()));
    }
    if wanted {
        chips.push((s.goal_title, OK));
    }
    if m.fractured {
        chips.push((s.fractured, MOD_FRACTURED));
    }
    if m.desecrated {
        chips.push((s.desecrated, MOD_DESECRATED));
    }
    if m.id.is_none() {
        chips.push((s.unknown_mod, WARN));
    }
    if m.id.is_some_and(|i| data().m(i).essence_only) {
        chips.push((s.essence_only, MOD_CRAFTED));
    }

    let w = ui.available_width();
    let gives_w = if stats.metric().is_some() { 46.0 } else { 0.0 };
    let text_w = (w - BADGE - 10.0 - gives_w - METER - 12.0).max(60.0);
    let mut format = TextFormat::simple(FontId::proportional(13.0), color);
    format.italics = m.id.is_none();
    let mut job = LayoutJob::single_section(gt::stat_string(m.text()), format);
    job.wrap.max_width = text_w;
    let text = ui.fonts_mut(|f| f.layout_job(job));
    let chip_h = if chips.is_empty() { 0.0 } else { 18.0 };
    let h = (text.size().y + chip_h + 10.0).max(OPEN_ROW_H);
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let hover = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.1);
    let p = ui.painter();
    let back = r.expand2(vec2(6.0, 0.0));
    if is_new {
        p.rect_filled(back, CornerRadius::same(R_SM), accent().gamma_multiply(0.12));
        gradient_rect(
            p,
            Rect::from_min_size(pos2(back.left(), back.top() + 4.0), vec2(2.5, back.height() - 8.0)),
            1,
            1.0,
        );
    }
    if hover > 0.0 {
        p.rect_filled(back, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(0.6 * hover));
    }
    let mid = r.center().y;
    tier_badge(
        p,
        Rect::from_center_size(pos2(r.left() + BADGE / 2.0, mid), vec2(BADGE, 18.0)),
        tier,
    );
    let x = r.left() + BADGE + 10.0;
    let top = mid - (text.size().y + chip_h) / 2.0;
    let chips_y = top + text.size().y + 2.0;
    p.galley(pos2(x, top), text, color);
    let mut cx = x;
    for (label, c) in chips {
        let g = p.layout_no_wrap(label.to_owned(), FontId::proportional(11.0), c);
        let cr = Rect::from_min_size(pos2(cx, chips_y), vec2(g.size().x + 10.0, 16.0));
        p.rect_filled(cr, CornerRadius::same(5), c.gamma_multiply(0.13));
        p.galley(pos2(cr.left() + 5.0, cr.center().y - g.size().y / 2.0), g, c);
        cx = cr.right() + 4.0;
    }
    if let Some(q) = m.roll_quality() {
        let meter = Rect::from_center_size(pos2(r.right() - METER / 2.0, mid), vec2(METER, 6.0));
        p.rect_filled(meter, CornerRadius::same(3), skin().bg4);
        let mut fill = meter;
        fill.set_width((METER * q as f32).max(4.0));
        gradient_rect(p, fill, 3, 0.35 + 0.65 * q as f32);
    }
    if let Some((text, c)) = &gives {
        p.text(
            pos2(r.right() - METER - 10.0, mid),
            Align2::RIGHT_CENTER,
            text,
            semibold(12.0),
            *c,
        );
    }
    mod_tooltip(ui, s, Some(lang), item, m, &resp, |ui| {
        if let (Some((d, c)), Some(metric)) = (&gives, stats.metric()) {
            ui.label(
                sb(
                    fmt1(s.mod_gives_fmt, format!("{d} {}", metric_name(s, lang, metric))),
                    12.5,
                )
                .color(*c),
            );
        }
        match (v.on_build)(i) {
            None => {}
            Some(None) => {
                ui.label(RichText::new(s.mod_build_wait).size(12.0).color(skin().text_faint));
            }
            Some(Some((dps, ehp))) => {
                let pct = |v: f64| signed(v).map_or_else(|| "0%".to_owned(), |(t, _)| format!("{t}%"));
                let c = if dps > 0.05 || ehp > 0.05 { OK } else { skin().text_dim };
                ui.label(sb(fmt2(s.mod_build_fmt, pct(dps), pct(ehp)), 12.5).color(c));
            }
        }
    });
}

fn tier_badge(p: &egui::Painter, r: Rect, tier: Option<(u32, u32)>) {
    let (text, c) = match tier {
        Some((t, n)) => (format!("T{t}"), tier_color(t, n)),
        None => ("—".to_owned(), skin().text_faint),
    };
    p.rect(
        r,
        CornerRadius::same(R_SM),
        c.gamma_multiply(0.12),
        Stroke::new(1.0, c.gamma_multiply(0.45)),
        egui::StrokeKind::Inside,
    );
    if tier.is_some_and(|(t, _)| t == 1) && !flat() {
        glow(p, r, R_SM, c, 0.35);
    }
    p.text(r.center(), Align2::CENTER_CENTER, text, semibold(11.0), c);
}

/// Hover details of a modifier: name, tier, level, range, group, tags.
/// `worth`: what the modifier gives, under its name.
fn mod_tooltip(
    ui: &Ui,
    s: &Ct,
    lang: Option<Language>,
    item: &CraftItem,
    m: &RolledMod,
    resp: &egui::Response,
    worth: impl FnOnce(&mut Ui),
) {
    smooth_tooltip(ui, resp, 320.0, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        let Some(id) = m.id else {
            ui.label(sb(s.unknown_mod, 13.0).color(WARN));
            ui.label(RichText::new(s.unknown_mod_tip).size(12.0).color(skin().text_dim));
            worth(ui);
            return;
        };
        let def = data().m(id);
        let name = if def.name.is_empty() {
            def.id.as_str()
        } else {
            def.name.as_str()
        };
        ui.label(sb(name, 14.0).color(skin().text));
        worth(ui);
        if let Some((t, n)) = base_pool(item.base).tier(id) {
            ui.label(sb(fmt2(s.tier_fmt, t, n), 12.0).color(tier_color(t, n)));
        }
        ui.label(
            RichText::new(fmt1(s.mod_level_fmt, def.level))
                .size(12.0)
                .color(skin().text_dim),
        );
        if def.range_count() > 0 {
            if let Some(q) = m.roll_quality() {
                ui.label(
                    RichText::new(format!("{}: {:.0}%", s.roll_tip, q * 100.0))
                        .size(12.0)
                        .color(skin().text_dim),
                );
            }
            ui.label(RichText::new(s.mod_range).size(11.0).color(skin().text_faint));
            ui.label(
                RichText::new(gt::stat_string(def.render(&[])))
                    .size(12.0)
                    .color(MOD_EXPLICIT),
            );
        }
        let groups = def.groups.join(", ");
        ui.label(
            RichText::new(format!("{}: {}   ·   {}: {}", s.mod_group, groups, s.mod_id, def.id))
                .size(11.0)
                .color(skin().text_faint),
        );
        if let Some(lang) = lang
            && !def.tags.is_empty()
        {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for t in &def.tags {
                    chip(ui, tag_label(t, lang), skin().text_dim, skin().bg3);
                }
            });
        }
    });
}
