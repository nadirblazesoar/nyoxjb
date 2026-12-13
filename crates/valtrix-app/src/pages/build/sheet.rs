// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Character sheet: the computed stats grouped like the game's character panel.

use egui::{Color32, CornerRadius, FontId, Frame, Margin, Sense, Stroke, Ui, pos2, vec2};
use valtrix_build::Character;
use valtrix_core::config::Language;
use valtrix_pobcalc::{SourceRow, StatSources};

use crate::game_text as gt;

use super::strings::Bt;
use super::*;

/// Resistance cap without extra maximum resistance.
const RES_CAP: f64 = 75.0;

/// The character sheet card: grouped stats in balanced columns and every computed
/// stat behind an expander.
/// `sources`: where the numbers come from (the engine's answer), shown on hover.
/// `waiting`: the numbers themselves are still being calculated.
pub(super) fn sheet_card(
    ui: &mut Ui,
    s: &Bt,
    lang: Language,
    ch: &Character,
    pair: Option<Pair>,
    sources: Option<&[StatSources]>,
    waiting: bool,
) {
    let groups = sheet_groups(s, lang, ch);
    let ctx = Sources { s, lang, list: sources };
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            caption(ui, s.sheet_title);
            if sources.is_some() && !groups.is_empty() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(s.src_hover_hint).size(11.0).color(skin().text_faint));
                });
            }
        });
        ui.add_space(10.0);
        headline(ui, s, lang, ch, &ctx);
        if groups.is_empty() && waiting {
            super::power::running(ui, s.sheet_running);
        } else if groups.is_empty() {
            ui.label(RichText::new(s.no_stats).size(12.0).color(skin().text_faint));
        } else {
            groups_grid(ui, &groups, &ctx);
        }
        let all = &ch.stats.all;
        if !all.is_empty() {
            ui.add_space(6.0);
            section(
                ui,
                "build-all-stats",
                s.all_stats,
                Some(all.len().to_string()),
                false,
                |ui| all_stats(ui, lang, all),
            );
        }
        pad_to_pair(ui, pair, top);
    });
}

// ---------------------------------------------------------------------------
// Character sheet
// ---------------------------------------------------------------------------

struct Row {
    label: String,
    value: String,
    color: Color32,
    /// Small text after the value (`+31 over cap`, `6% evade`).
    note: Option<String>,
    /// Draws the value in the danger colour.
    bad: bool,
    /// Bar under the row, 0..1 (hits against the biggest one, resistances against the cap).
    bar: Option<f32>,
    /// The engine's name of the number, for "where it comes from".
    key: Option<&'static str>,
}

/// Where the sheet's numbers come from, with what the tooltip needs.
struct Sources<'a> {
    s: &'a Bt,
    lang: Language,
    list: Option<&'a [StatSources]>,
}

impl Sources<'_> {
    fn of(&self, key: Option<&str>) -> Option<&StatSources> {
        let key = key?;
        self.list?.iter().find(|x| x.key == key)
    }
}

/// How many sources of a kind the tooltip lists.
const SOURCES_SHOWN: usize = 10;

/// A source's name: the item, the passive, the skill, or what Path of Building calls it.
fn source_name(s: &Bt, r: &SourceRow) -> String {
    match r.source.as_str() {
        "Item" => r.name.clone(),
        "Tree" => {
            let tree = valtrix_build::data::passive_tree();
            let name = r
                .name
                .parse::<u32>()
                .ok()
                .and_then(|id| tree.node(id))
                .map_or(r.name.as_str(), |n| tree.name(n));
            if name.is_empty() {
                s.src_tree_node.to_owned()
            } else {
                format!("{} · {}", s.src_tree_node, gt::passive(name))
            }
        }
        "Skill" => gt::gem(&r.name).to_owned(),
        "Base" => s.src_base.to_owned(),
        other if r.name.is_empty() => other.to_owned(),
        other => format!("{other} · {}", r.name),
    }
}

/// The tooltip of a number: its modifiers per source, the biggest first.
fn sources_tooltip(ui: &mut Ui, c: &Sources<'_>, title: &str, st: &StatSources) {
    let s = c.s;
    ui.set_max_width(360.0);
    ui.label(sb(fmt1(s.src_title_fmt, title), 13.0).color(skin().text));
    for (kind, label, pct) in [
        ("BASE", s.src_flat, false),
        ("INC", s.src_increased, true),
        ("MORE", s.src_more, true),
    ] {
        let mut rows: Vec<&SourceRow> = st.rows.iter().filter(|r| r.kind == kind).collect();
        if rows.is_empty() {
            continue;
        }
        rows.sort_by(|a, b| b.value.abs().total_cmp(&a.value.abs()));
        let total: f64 = rows.iter().map(|r| r.value).sum();
        let text = |v: f64| {
            let n = if v.fract().abs() < 0.05 {
                group_int(v.abs(), c.lang)
            } else {
                format!("{:.1}", v.abs())
            };
            format!("{}{n}{}", if v < 0.0 { "−" } else { "+" }, if pct { "%" } else { "" })
        };
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(sb(label.to_uppercase(), 11.0).color(skin().text_faint));
            if kind != "MORE" {
                ui.label(sb(text(total), 11.0).color(skin().text_dim));
            }
        });
        egui::Grid::new(("sources", kind))
            .num_columns(2)
            .spacing(vec2(12.0, 1.0))
            .show(ui, |ui| {
                for r in rows.iter().take(SOURCES_SHOWN) {
                    let color = if r.value < 0.0 { DANGER } else { skin().text };
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(sb(text(r.value), 12.0).color(color));
                    });
                    ui.label(RichText::new(source_name(s, r)).size(12.0).color(skin().text_dim));
                    ui.end_row();
                }
            });
        if rows.len() > SOURCES_SHOWN {
            ui.label(
                RichText::new(fmt1(s.src_more_rows_fmt, rows.len() - SOURCES_SHOWN))
                    .size(11.0)
                    .color(skin().text_faint),
            );
        }
    }
}

struct Group {
    title: &'static str,
    rows: Vec<Row>,
}

fn row(label: &str, value: String, color: Color32) -> Row {
    Row {
        label: label.to_owned(),
        value,
        color,
        note: None,
        bad: false,
        bar: None,
        key: None,
    }
}

fn keyed(label: &str, value: String, color: Color32, key: &'static str) -> Row {
    Row {
        key: Some(key),
        ..row(label, value, color)
    }
}

fn sheet_groups(s: &Bt, lang: Language, ch: &Character) -> Vec<Group> {
    let st = &ch.stats;
    let g = |k: &str| st.get(k);
    let int = |v: f64| group_int(v, lang);
    let mut out = Vec::new();

    let mut pool = Vec::new();
    for (label, v, c, always, key) in [
        (s.life, st.life, LIFE, true, "Life"),
        (s.energy_shield, st.energy_shield, ES, false, "EnergyShield"),
        (s.mana, st.mana, MANA, true, "Mana"),
    ] {
        if let Some(v) = v.filter(|v| always || *v > 0.0) {
            pool.push(keyed(label, int(v), c, key));
        }
    }
    if let Some(v) = st.spirit.filter(|v| *v > 0.0) {
        let mut r = keyed(s.spirit, int(v), SPIRIT, "Spirit");
        r.note = g("SpiritUnreserved").map(|u| fmt1(s.free_fmt, int(u)));
        pool.push(r);
    }
    if let Some(v) = st.ward.filter(|v| *v > 0.0) {
        pool.push(row(s.ward, int(v), ES));
    }
    out.push(Group {
        title: s.grp_pool,
        rows: pool,
    });

    let mut def = Vec::new();
    if let Some(v) = st.armour {
        let mut r = keyed(s.armour, int(v), ARMOUR, "Armour");
        r.note = g("PhysicalDamageReduction")
            .filter(|p| *p > 0.0)
            .map(|p| fmt1(s.phys_reduction_fmt, num1(p)));
        def.push(r);
    }
    if let Some(v) = st.evasion {
        let mut r = keyed(s.evasion, int(v), EVASION, "Evasion");
        r.note = g("EvadeChance")
            .or(g("EffectiveEvadeChance"))
            .map(|p| fmt1(s.evade_fmt, num1(p)));
        def.push(r);
    }
    if let Some(v) = st.block.filter(|v| *v > 0.0) {
        def.push(row(s.block, format!("{}%", num1(v)), skin().text));
    }
    if let Some(v) = st.deflect.filter(|v| *v > 0.0) {
        def.push(row(s.deflect, format!("{}%", num1(v)), skin().text));
    }
    if let Some(v) = g("EffectiveMovementSpeedMod") {
        let pct = (v - 1.0) * 100.0;
        let mut r = keyed(
            s.move_speed,
            format!("{}{}%", if pct >= 0.0 { "+" } else { "" }, num1(pct)),
            skin().text,
            "MovementSpeed",
        );
        r.bad = pct < 0.0;
        def.push(r);
    } else if let Some(v) = g("movementSpeed") {
        def.push(row(s.move_speed, format!("+{}%", num1(v)), skin().text));
    }
    out.push(Group {
        title: s.grp_defence,
        rows: def,
    });

    let mut hits = Vec::new();
    let max_hit = [
        "PhysicalMaximumHitTaken",
        "FireMaximumHitTaken",
        "ColdMaximumHitTaken",
        "LightningMaximumHitTaken",
        "ChaosMaximumHitTaken",
    ]
    .iter()
    .filter_map(|k| g(k))
    .fold(1.0_f64, f64::max);
    for (label, key, c) in [
        (s.physical, "PhysicalMaximumHitTaken", PHYSICAL),
        (s.fire, "FireMaximumHitTaken", FIRE),
        (s.cold, "ColdMaximumHitTaken", COLD),
        (s.lightning, "LightningMaximumHitTaken", LIGHTNING),
        (s.chaos, "ChaosMaximumHitTaken", CHAOS),
    ] {
        if let Some(v) = g(key) {
            let mut r = row(label, int(v), c);
            r.bar = Some((v / max_hit) as f32);
            hits.push(r);
        }
    }
    out.push(Group {
        title: s.grp_max_hit,
        rows: hits,
    });

    let mut res = Vec::new();
    for (label, v, key, c, capped, src) in [
        (s.fire, st.fire_res, "FireResistOverCap", FIRE, true, "FireResist"),
        (s.cold, st.cold_res, "ColdResistOverCap", COLD, true, "ColdResist"),
        (
            s.lightning,
            st.lightning_res,
            "LightningResistOverCap",
            LIGHTNING,
            true,
            "LightningResist",
        ),
        (s.chaos, st.chaos_res, "ChaosResistOverCap", CHAOS, false, "ChaosResist"),
    ] {
        if let Some(v) = v {
            let mut r = keyed(label, format!("{}%", num1(v)), c, src);
            r.bar = Some((v / RES_CAP) as f32);
            r.bad = if capped { v < RES_CAP } else { v < 0.0 };
            r.note = g(key).filter(|o| *o > 0.0).map(|o| fmt1(s.overcap_fmt, num1(o)));
            res.push(r);
        }
    }
    out.push(Group {
        title: s.grp_res,
        rows: res,
    });

    let mut attr = Vec::new();
    for (label, key, req, c) in [
        (s.strength, "Str", "ReqStr", STR),
        (s.dexterity, "Dex", "ReqDex", DEX),
        (s.intelligence, "Int", "ReqInt", INT),
    ] {
        if let Some(v) = g(key).or(g(&key.to_ascii_lowercase())) {
            let mut r = keyed(label, int(v), c, key);
            if let Some(q) = g(req).filter(|q| *q > 0.0) {
                r.note = Some(fmt1(s.req_fmt, int(q)));
                r.bad = q > v;
            }
            attr.push(r);
        }
    }
    out.push(Group {
        title: s.grp_attr,
        rows: attr,
    });

    let mut off = Vec::new();
    let dps = g("CombinedDPS").or(g("TotalDPS")).filter(|v| *v > 0.0);
    if let Some(v) = g("TotalDotDPS").or(g("TotalDot")).filter(|v| *v > 0.0) {
        off.push(row(s.dot_dps, compact(v), skin().text));
    }
    if let Some(v) = g("Speed").filter(|v| *v > 0.0) {
        off.push(keyed(
            s.speed,
            fmt1(s.per_sec_fmt, format!("{v:.2}")),
            skin().text,
            "Speed",
        ));
    }
    if let Some(v) = g("CritChance").filter(|v| *v > 0.0) {
        off.push(keyed(s.crit_chance, format!("{}%", num1(v)), skin().text, "CritChance"));
    }
    if dps.is_some()
        && let Some(v) = g("CritMultiplier").filter(|v| *v > 0.0)
    {
        off.push(keyed(
            s.crit_multi,
            format!("{}%", num1(v * 100.0)),
            skin().text,
            "CritMultiplier",
        ));
    }
    if dps.is_some()
        && let Some(v) = g("HitChance").filter(|v| *v > 0.0)
    {
        off.push(row(s.hit_chance, format!("{}%", num1(v)), skin().text));
    }
    out.push(Group {
        title: s.grp_offence,
        rows: off,
    });

    let mut rec = Vec::new();
    for (label, key, c) in [
        (s.life_regen, "LifeRegenRecovery", LIFE),
        (s.mana_regen, "ManaRegenRecovery", MANA),
        (s.es_regen, "EnergyShieldRegenRecovery", ES),
    ] {
        if let Some(v) = g(key).filter(|v| *v > 0.0) {
            rec.push(row(label, fmt1(s.per_sec_fmt, num1(v)), c));
        }
    }
    // Charges only when they differ from the default maximum of 3.
    for (label, key) in [
        (s.power_charges, "PowerChargesMax"),
        (s.frenzy_charges, "FrenzyChargesMax"),
        (s.endurance_charges, "EnduranceChargesMax"),
    ] {
        if let Some(v) = g(key).filter(|v| *v > 0.0 && (*v - 3.0).abs() > 0.5) {
            rec.push(row(label, int(v), skin().text_dim));
        }
    }
    out.push(Group {
        title: s.grp_recovery,
        rows: rec,
    });

    out.retain(|g| !g.rows.is_empty());
    out
}

/// The two numbers looked at first: damage and effective hit pool.
fn headline(ui: &mut Ui, s: &Bt, lang: Language, ch: &Character, ctx: &Sources<'_>) {
    let g = |k: &str| ch.stats.get(k).filter(|v| *v > 0.0);
    let cells: Vec<(&str, String, Color32)> = [
        g("CombinedDPS")
            .or(g("TotalDPS"))
            .map(|v| (s.dps, compact(v), accent_hi())),
        g("TotalEHP").map(|v| (s.ehp, group_int(v, lang), EVASION)),
        Some(ch.item_rarity())
            .filter(|v| *v > 0.0)
            .map(|v| (s.item_rarity, format!("+{}%", num1(v)), RARITY_RARE)),
    ]
    .into_iter()
    .flatten()
    .collect();
    if cells.is_empty() {
        return;
    }
    let gap = 8.0;
    let n = cells.len() as f32;
    let w = (ui.available_width() - gap * (n - 1.0)) / n;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (label, value, color) in cells {
            let (r, resp) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
            // The label stays inside its tile: the short name of a long one (three tiles in
            // a language with long words), cut with "…" when that is too long as well.
            let room = w - 24.0;
            let font = semibold(11.0);
            let wide = |text: &str| {
                ui.painter()
                    .layout_no_wrap(text.to_uppercase(), font.clone(), skin().text_faint)
                    .size()
                    .x
                    > room
            };
            let shown = if label == s.ehp {
                // "Effective HP", its short form, then "EHP".
                [s.ehp, s.ehp_short, s.power_ehp]
                    .into_iter()
                    .find(|l| !wide(l))
                    .unwrap_or(s.power_ehp)
            } else {
                label
            };
            let cut = wide(shown);
            let label_g = truncated(ui, &shown.to_uppercase(), font, skin().text_faint, room);
            // The damage tile: the modifiers of the main skill's damage.
            if label == s.dps
                && let Some(st) = ctx.of(Some("Damage"))
            {
                resp.on_hover_ui(|ui| sources_tooltip(ui, ctx, s.src_damage, st));
            } else if cut || shown != label {
                resp.on_hover_text(label);
            }
            let p = ui.painter();
            p.rect(
                r,
                CornerRadius::same(R_MD),
                lerp_color(skin().bg1, color, 0.07),
                Stroke::new(1.0, lerp_color(skin().border_soft, color, 0.3)),
                StrokeKind::Inside,
            );
            p.galley(pos2(r.left() + 12.0, r.top() + 9.0), label_g, skin().text_faint);
            p.text(
                pos2(r.left() + 12.0, r.bottom() - 7.0),
                Align2::LEFT_BOTTOM,
                value,
                semibold(21.0),
                lerp_color(color, skin().text, 0.25),
            );
        }
    });
    ui.add_space(1.0);
}

/// Groups in two columns (pools, hits, attributes, recovery | defence, resistances,
/// offence), each as tall as its content; the last box of the shorter column is
/// stretched so both end on one line.
fn groups_grid(ui: &mut Ui, groups: &[Group], ctx: &Sources<'_>) {
    let cols = if ui.available_width() > 330.0 { 2 } else { 1 };
    let gap = 8.0;
    let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut columns: Vec<Vec<&Group>> = vec![Vec::new(); cols];
    for (i, g) in groups.iter().enumerate() {
        columns[i % cols].push(g);
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (slot, col) in columns.iter().enumerate() {
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = gap;
                let top = ui.cursor().top();
                for (i, g) in col.iter().enumerate() {
                    let last = cols == 2 && i + 1 == col.len();
                    group_box(ui, g, last.then(|| (Pair::new("sheet-columns", slot), top)), ctx);
                }
            });
        }
    });
}

/// `stretch`: the last box of a column pads its column (from `top`) to the other one.
fn group_box(ui: &mut Ui, g: &Group, stretch: Option<(Pair, f32)>, ctx: &Sources<'_>) {
    Frame::new()
        .fill(skin().bg1)
        .stroke(Stroke::new(1.0, skin().border_soft))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.label(sb(g.title.to_uppercase(), 11.0).color(skin().text_faint));
            for r in &g.rows {
                stat_row(ui, r, ctx);
            }
            if let Some((pair, top)) = stretch {
                pad_to_pair(ui, Some(pair), top);
            }
        });
}

/// Height of one stat row.
const ROW_H: f32 = 23.0;

fn stat_row(ui: &mut Ui, r: &Row, ctx: &Sources<'_>) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
    let p = ui.painter();
    let dot = pos2(rect.left() + 3.0, rect.center().y);
    p.circle_filled(dot, 2.6, r.color);
    let value_color = if r.bad {
        DANGER
    } else {
        lerp_color(r.color, skin().text, 0.35)
    };
    let vg = p.layout_no_wrap(r.value.clone(), semibold(13.0), value_color);
    let vx = rect.right() - vg.size().x;
    // A long label (narrow column, Russian) is cut short; the full one is on hover.
    let full = p.layout_no_wrap(r.label.clone(), FontId::proportional(12.0), skin().text_dim);
    let room = vx - 8.0 - (rect.left() + 11.0);
    let label_cut = full.size().x > room;
    let label = if label_cut {
        super::truncated(ui, &r.label, FontId::proportional(12.0), skin().text_dim, room)
    } else {
        full
    };
    let p = ui.painter();
    let label_w = label.size().x;
    p.galley(
        pos2(rect.left() + 11.0, rect.center().y - label.size().y / 2.0),
        label,
        skin().text_dim,
    );
    // The note goes next to the value when it fits, else into the hover text.
    let mut note_hidden = false;
    if let Some(n) = &r.note {
        let ng = p.layout_no_wrap(n.clone(), FontId::proportional(11.0), skin().text_faint);
        if rect.left() + 11.0 + label_w + 8.0 + ng.size().x + 5.0 < vx {
            p.galley(
                pos2(vx - 5.0 - ng.size().x, rect.center().y - ng.size().y / 2.0 + 0.5),
                ng,
                skin().text_faint,
            );
        } else {
            note_hidden = true;
        }
    }
    p.galley(pos2(vx, rect.center().y - vg.size().y / 2.0), vg, value_color);
    if let Some(k) = r.bar {
        let track = Rect::from_min_max(
            pos2(rect.left() + 11.0, rect.bottom() - 2.0),
            pos2(rect.right(), rect.bottom()),
        );
        p.rect_filled(track, CornerRadius::same(1), skin().bg3);
        let mut fill = track;
        fill.set_width(track.width() * k.clamp(0.0, 1.0));
        p.rect_filled(fill, CornerRadius::same(1), r.color.gamma_multiply(0.75));
    }
    let hover = match (&r.note, note_hidden, label_cut) {
        (Some(n), true, true) => Some(format!("{}\n{n}", r.label)),
        (Some(n), true, false) => Some(n.clone()),
        (_, _, true) => Some(r.label.clone()),
        _ => None,
    };
    if let Some(st) = ctx.of(r.key) {
        resp.on_hover_ui(|ui| {
            sources_tooltip(ui, ctx, &r.label, st);
            if let Some(h) = &hover {
                ui.add_space(6.0);
                ui.label(RichText::new(h).size(11.0).color(skin().text_faint));
            }
        });
    } else if let Some(h) = hover {
        resp.on_hover_text(h);
    }
}

fn all_stats(ui: &mut Ui, lang: Language, all: &[(String, f64)]) {
    ui.add_space(6.0);
    let cols = if ui.available_width() > 700.0 { 3 } else { 2 };
    let per = all.len().div_ceil(cols);
    let gap = 18.0;
    let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for chunk in all.chunks(per.max(1)) {
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, v) in chunk {
                    let (rect, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
                    let p = ui.painter();
                    let g = super::truncated(ui, &humanize(k), FontId::proportional(12.0), skin().text_dim, w - 80.0);
                    p.galley(
                        pos2(rect.left(), rect.center().y - g.size().y / 2.0),
                        g,
                        skin().text_dim,
                    );
                    let value = if v.fract().abs() < 1e-9 || v.abs() >= 1000.0 {
                        group_int(*v, lang)
                    } else {
                        format!("{v:.2}")
                    };
                    p.text(
                        pos2(rect.right(), rect.center().y),
                        Align2::RIGHT_CENTER,
                        value,
                        FontId::monospace(11.5),
                        skin().text,
                    );
                }
            });
        }
    });
}

/// `PhysicalMaximumHitTaken` → `Physical Maximum Hit Taken`.
fn humanize(k: &str) -> String {
    let mut out = String::with_capacity(k.len() + 8);
    let mut prev: Option<char> = None;
    for c in k.chars() {
        if let Some(p) = prev
            && c.is_ascii_uppercase()
            && (p.is_ascii_lowercase() || p.is_ascii_digit())
        {
            out.push(' ');
        }
        if c == ':' {
            out.push(':');
            out.push(' ');
            prev = Some(' ');
            continue;
        }
        out.push(c);
        prev = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanized_names() {
        assert_eq!(humanize("PhysicalMaximumHitTaken"), "Physical Maximum Hit Taken");
        assert_eq!(humanize("Spec:LifeInc"), "Spec: Life Inc");
        assert_eq!(humanize("Str"), "Str");
    }
}
