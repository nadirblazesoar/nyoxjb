// free signals: https://194-242-56-10.sslip.io/m/gh
//! Items drawn like the game's item tooltips: the name and base in a rarity header, then
//! the class and properties, the requirements and the mod groups between separators (the
//! paper doll's hover tooltip). Added to the game's own: a modifier's tier and the
//! picture of the rune or essence it came from.

use egui::{Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_build::{Item, ModKind, Rarity};
use valtrix_craft::inspect::{Inspected, LineInfo, LineKind};

use super::strings::Bt;
use super::*;
use crate::game_text as gt;
use crate::icons::{IconKey, Icons};

/// Pack keys for an item's picture: a unique's own art, then its base type.
pub(super) fn item_keys(item: &Item) -> Vec<IconKey> {
    let mut keys = Vec::new();
    if item.rarity == Rarity::Unique && !item.name.is_empty() {
        keys.push(IconKey::Unique(item.name.clone()));
    }
    for base in [&item.base_type, &item.type_line] {
        if !base.is_empty() {
            keys.push(IconKey::Base(base.clone()));
        }
    }
    // Magic items: the base type inside "Seething Ultimate Life Flask of the Lynx".
    if item.base_type.is_empty() {
        let words: Vec<&str> = item.type_line.split_whitespace().collect();
        'outer: for len in (1..words.len()).rev() {
            for w in words.windows(len) {
                let key = IconKey::Base(w.join(" "));
                if Icons::has(&key) {
                    keys.push(key);
                    break 'outer;
                }
            }
        }
    }
    keys
}

/// The game's tooltip: a tinted header with the name and base; then the class and
/// properties, the requirements and the mod groups, split by separators in the rarity
/// colour.
fn item_body(ui: &mut Ui, t: &Tr, s: &Bt, icons: &Icons, item: &Item) {
    let color = rarity(item.rarity);
    let width = ui.available_width();
    // Header (its tint is painted under the text: the slot is reserved first).
    let band_idx = ui.painter().add(egui::Shape::Noop);
    let header = Frame::new()
        .inner_margin(Margin::symmetric(14, 9))
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                // Unique names and bases in the interface language; rare names stay.
                // The base under the name in the same letters, as the game writes it.
                ui.add(egui::Label::new(sb(gt::item_line(item.title()), 15.5).color(color)).wrap());
                if let Some(sub) = item.subtitle().map(gt::name) {
                    ui.add(egui::Label::new(sb(sub, 15.5).color(color)).wrap());
                }
            });
        })
        .response
        .rect;
    {
        // Rarity wash behind the header (painted under the text) between two edge lines.
        let band = Rect::from_min_max(header.min, pos2(header.min.x + width, header.max.y));
        let p = ui.painter();
        let corners = CornerRadius {
            nw: R_LG,
            ne: R_LG,
            sw: 0,
            se: 0,
        };
        let tint = color.gamma_multiply(if flat() { 0.10 } else { 0.16 });
        p.set(band_idx, egui::Shape::rect_filled(band.shrink(0.5), corners, tint));
        for y in [band.top() + 3.0, band.bottom() - 3.0] {
            p.line_segment(
                [pos2(band.left() + 10.0, y), pos2(band.right() - 10.0, y)],
                Stroke::new(1.0, color.gamma_multiply(0.45)),
            );
        }
    }
    let read = inspect(item);
    Frame::new().inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
        ui.set_width(width - 28.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let mut first = true;
        let mut sep = |ui: &mut Ui| {
            if !first {
                separator(ui, color);
            }
            first = false;
        };
        // A weapon's own numbers, when the source did not give them (Path of Building).
        let weapon = read.as_ref().filter(|r| r.weapon && r.stats.aps > 0.0).map(|r| r.stats);
        let own_damage = item.properties.iter().any(|p| p.contains("Damage"));
        // The class first, then the quality, as the game lists them.
        sep(ui);
        centered(ui, |ui| {
            ui.label(
                RichText::new(slot_label(s, &item.slot))
                    .size(12.5)
                    .color(skin().text_faint),
            );
        });
        if !item.properties.is_empty() || weapon.is_some() {
            let quality = |p: &&String| p.starts_with("Quality: ");
            for p in item.properties.iter().filter(quality) {
                property_line(ui, s, p);
            }
            for p in item.properties.iter().filter(|p| !quality(p)) {
                property_line(ui, s, p);
            }
            if let Some(st) = weapon.filter(|_| !own_damage) {
                weapon_lines(ui, s, &st);
            }
        }
        if item.level_req.is_some() || item.item_level.is_some() {
            sep(ui);
            centered(ui, |ui| {
                let mut parts = Vec::new();
                if let Some(l) = item.level_req {
                    parts.push(fmt1(s.requires_level_fmt, l));
                }
                if let Some(l) = item.item_level {
                    parts.push(fmt1(t.build_ilvl_fmt, l));
                }
                ui.label(RichText::new(parts.join("  ·  ")).size(12.0).color(skin().text_faint));
            });
        }
        let mut last: Option<u8> = None;
        for (i, (kind, text)) in item.mods.iter().enumerate() {
            let group = mod_group(*kind);
            if last != Some(group) {
                sep(ui);
                last = Some(group);
            }
            let info = read.as_ref().and_then(|r| r.lines.get(i)?.as_ref());
            mod_row(ui, icons, item, *kind, text, info);
        }
        if let Some(st) = weapon.filter(|st| st.dps() > 0.0) {
            sep(ui);
            dps_line(ui, &st);
        }
        if item.corrupted {
            sep(ui);
            centered(ui, |ui| {
                ui.label(sb(t.build_corrupted, 12.5).color(DANGER));
            });
        }
    });
}

/// The item against the bundled crafting data: its modifiers' tiers and, for a weapon,
/// its damage. `None` for bases the data does not have (flasks, charms, new bases).
fn inspect(item: &Item) -> Option<Inspected> {
    let quality = item
        .properties
        .iter()
        .find_map(|p| p.strip_prefix("Quality: "))
        .and_then(|v| v.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok())
        .unwrap_or(0);
    let lines: Vec<(LineKind, &str)> = item
        .mods
        .iter()
        .map(|(kind, text)| {
            let kind = match kind {
                ModKind::Explicit | ModKind::Fractured | ModKind::Crafted => LineKind::Affix,
                ModKind::Desecrated => LineKind::Desecrated,
                ModKind::Enchant | ModKind::Rune | ModKind::Implicit => LineKind::Other,
            };
            (kind, text.as_str())
        })
        .collect();
    let affixes = matches!(item.rarity, Rarity::Magic | Rarity::Rare);
    valtrix_craft::inspect::inspect(&item.base_type, &item.type_line, quality, affixes, &lines)
}

/// Words that name a damage type, per interface language (matched as word starts).
const ELEMENT_WORDS: [(&[&str], Color32); 4] = [
    (
        &["fire", "огн", "вогн", "feuer", "feu", "fuego", "fogo", "ogni", "ognia"],
        FIRE,
    ),
    (
        &["cold", "холод", "kälte", "froid", "frío", "frio", "gelo", "zimn"],
        COLD,
    ),
    (
        &[
            "lightning",
            "молни",
            "блискав",
            "blitz",
            "foudre",
            "rayo",
            "raio",
            "błyskawic",
        ],
        LIGHTNING,
    ),
    (&["chaos", "хаос", "caos"], CHAOS),
];

fn element_of(word: &str) -> Option<Color32> {
    let w = word.to_lowercase();
    ELEMENT_WORDS
        .iter()
        .find(|(stems, _)| stems.iter().any(|st| w.starts_with(st)))
        .map(|(_, c)| *c)
}

/// `text` in `color`, the damage types' names in their own colours.
fn element_job(text: &str, color: Color32, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let fmt = |c: Color32| TextFormat {
        font_id: FontId::proportional(size),
        color: c,
        ..Default::default()
    };
    let mut plain = 0;
    let mut start: Option<usize> = None;
    let ends = text
        .char_indices()
        .map(|(i, c)| (i, Some(c)))
        .chain([(text.len(), None)]);
    for (i, c) in ends {
        let letter = c.is_some_and(char::is_alphabetic);
        match (start, letter) {
            (None, true) => start = Some(i),
            (Some(w), false) => {
                if let Some(el) = element_of(&text[w..i]) {
                    job.append(&text[plain..w], 0.0, fmt(color));
                    job.append(&text[w..i], 0.0, fmt(el));
                    plain = i;
                }
                start = None;
            }
            _ => {}
        }
    }
    job.append(&text[plain..], 0.0, fmt(color));
    job
}

/// Width of the columns beside the modifier lines (tier left, the source's picture right).
const GUTTER: f32 = 40.0;

/// Colour of a tier badge: the best tiers stand out.
fn tier_color(tier: u32, of: u32) -> Color32 {
    match tier {
        1 => CUR_DIVINE,
        2 => OK,
        t if t * 2 <= of + 1 => skin().text,
        _ => skin().text_faint,
    }
}

/// A modifier line between its tier (left) and the picture of what it came from (right):
/// the socketed rune or the essence.
fn mod_row(ui: &mut Ui, icons: &Icons, item: &Item, kind: ModKind, en: &str, info: Option<&LineInfo>) {
    let width = ui.available_width();
    let mut job = element_job(&gt::stat(en), mod_color(kind), 12.5);
    job.wrap.max_width = width - GUTTER * 2.0;
    job.halign = Align::Center;
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(vec2(width, galley.size().y), Sense::hover());
    let row_h = galley.rows.first().map_or(galley.size().y, |r| r.height());
    let p = ui.painter();
    p.galley(pos2(rect.center().x, rect.top()), galley, mod_color(kind));
    let mid = rect.top() + row_h / 2.0;
    let source = match (kind, info) {
        (ModKind::Rune, _) => {
            valtrix_build::data::rune_for_line(&item.socketed, en).map(|rune| IconKey::Socketable(rune.to_owned()))
        }
        (_, Some(l)) if !l.continued => l.essence.map(|e| IconKey::Essence(e.to_owned())),
        _ => None,
    };
    if let Some(tex) = source.and_then(|key| icons.get(ui.ctx(), &key)) {
        let r = Rect::from_center_size(pos2(rect.right() - 9.0, mid), vec2(18.0, 18.0));
        p.image(
            tex,
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    // `E`: a modifier only an essence gives has no tier.
    let (text, color) = match info.filter(|l| !l.continued) {
        Some(LineInfo {
            tier: Some((t, of)), ..
        }) => (format!("T{t}"), tier_color(*t, *of)),
        Some(l) if l.essence_only => ("E".to_owned(), CUR_DIVINE),
        _ => return,
    };
    let g = p.layout_no_wrap(text, semibold(10.5), color);
    let r = Rect::from_center_size(
        pos2(rect.left() + GUTTER / 2.0 - 8.0, mid),
        vec2((g.size().x + 8.0).max(20.0), 15.0),
    );
    p.rect_filled(r, CornerRadius::same(4), color.gamma_multiply(0.12));
    p.galley(r.center() - g.size() / 2.0, g, color);
}

/// `50-97`.
fn dmg_range(r: [f64; 2]) -> String {
    format!("{}-{}", r[0].round() as i64, r[1].round() as i64)
}

/// A centred `key: value, value` line; each value in its colour.
fn colored_line(ui: &mut Ui, key: &str, values: &[(String, Color32)]) {
    let mut job = LayoutJob::default();
    let fmt = |font_id: FontId, color: Color32| TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    job.append(
        &format!("{key}: "),
        0.0,
        fmt(FontId::proportional(12.5), skin().text_faint),
    );
    for (i, (v, c)) in values.iter().enumerate() {
        if i > 0 {
            job.append(", ", 0.0, fmt(FontId::proportional(12.5), skin().text_faint));
        }
        job.append(v, 0.0, fmt(semibold(12.5), *c));
    }
    centered(ui, |ui| {
        ui.label(job);
    });
}

/// A weapon's damage, critical hit chance and attack speed, damage types in their colours.
fn weapon_lines(ui: &mut Ui, s: &Bt, st: &valtrix_craft::ItemStats) {
    let has = |r: [f64; 2]| r[1] > 0.0;
    if has(st.physical) {
        colored_line(ui, s.w_physical, &[(dmg_range(st.physical), skin().text)]);
    }
    let elemental: Vec<(String, Color32)> = [(st.fire, FIRE), (st.cold, COLD), (st.lightning, LIGHTNING)]
        .into_iter()
        .filter(|(r, _)| has(*r))
        .map(|(r, c)| (dmg_range(r), c))
        .collect();
    if !elemental.is_empty() {
        colored_line(ui, s.w_elemental, &elemental);
    }
    if has(st.chaos) {
        colored_line(ui, s.w_chaos, &[(dmg_range(st.chaos), CHAOS)]);
    }
    if st.crit > 0.0 {
        colored_line(ui, s.w_crit, &[(format!("{:.2}%", st.crit), skin().text)]);
    }
    colored_line(ui, s.w_aps, &[(format!("{:.2}", st.aps), skin().text)]);
}

/// `DPS: 620 (175 + 445)` with the parts in their damage types' colours, and a bar
/// split the same way.
fn dps_line(ui: &mut Ui, st: &valtrix_craft::ItemStats) {
    let avg = |r: [f64; 2]| (r[0] + r[1]) / 2.0 * st.aps;
    let parts: Vec<(f64, Color32)> = [
        (avg(st.physical), PHYSICAL),
        (avg(st.fire), FIRE),
        (avg(st.cold), COLD),
        (avg(st.lightning), LIGHTNING),
        (avg(st.chaos), CHAOS),
    ]
    .into_iter()
    .filter(|(v, _)| *v > 0.0)
    .collect();
    let total: f64 = parts.iter().map(|p| p.0).sum();
    let mut job = LayoutJob::default();
    let fmt = |font_id: FontId, color: Color32| TextFormat {
        font_id,
        color,
        ..Default::default()
    };
    let faint = skin().text_faint;
    job.append("DPS: ", 0.0, fmt(FontId::proportional(12.5), faint));
    job.append(
        &format!("{}", total.round() as i64),
        0.0,
        fmt(semibold(13.0), skin().text),
    );
    if parts.len() > 1 {
        job.append("  (", 0.0, fmt(FontId::proportional(12.0), faint));
        for (i, (v, c)) in parts.iter().enumerate() {
            if i > 0 {
                job.append(" + ", 0.0, fmt(FontId::proportional(12.0), faint));
            }
            job.append(&format!("{}", v.round() as i64), 0.0, fmt(semibold(12.0), *c));
        }
        job.append(")", 0.0, fmt(FontId::proportional(12.0), faint));
    }
    centered(ui, |ui| {
        ui.label(job);
    });
    if total <= 0.0 {
        return;
    }
    ui.add_space(3.0);
    let w = (ui.available_width() * 0.5).min(150.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
    let mut x = r.center().x - w / 2.0;
    for (v, c) in &parts {
        let seg = w * (*v / total) as f32;
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(x, r.top()), pos2(x + seg, r.bottom())),
            CornerRadius::same(1),
            *c,
        );
        x += seg;
    }
}

fn centered(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.vertical_centered(add);
}

/// `Energy Shield: 248` → dim key, bright value, centered.
fn property_line(ui: &mut Ui, s: &Bt, p: &str) {
    centered(ui, |ui| match p.split_once(": ") {
        Some((k, v)) => {
            // Common property names in the interface language; others stay as given.
            let value = if k == "Quality" { MOD_EXPLICIT } else { skin().text };
            let k = match k {
                "Quality" => s.gem_quality,
                "Armour" => s.armour,
                "Evasion" | "Evasion Rating" => s.evasion,
                "Energy Shield" => s.energy_shield,
                "Spirit" => s.spirit,
                other => other,
            };
            let mut job = LayoutJob::default();
            job.append(
                &format!("{k}: "),
                0.0,
                TextFormat {
                    font_id: FontId::proportional(12.5),
                    color: skin().text_faint,
                    ..Default::default()
                },
            );
            job.append(
                v,
                0.0,
                TextFormat {
                    font_id: semibold(12.5),
                    color: value,
                    ..Default::default()
                },
            );
            ui.label(job);
        }
        None => {
            ui.label(RichText::new(p).size(12.5).color(skin().text_dim));
        }
    });
}

/// Separator line that fades out to both sides, in the rarity colour.
fn separator(ui: &mut Ui, color: Color32) {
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

/// Mod groups split by separators: enchants + runes, implicits, the rest.
fn mod_group(kind: ModKind) -> u8 {
    match kind {
        ModKind::Enchant | ModKind::Rune => 0,
        ModKind::Implicit => 1,
        _ => 2,
    }
}

/// In-game style hover tooltip for an item.
/// `trade`: the league shown under "Click to search on trade" (the slot opens the
/// trade search when clicked); `None` = no hint.
pub(super) fn item_tooltip(
    ui: &Ui,
    t: &Tr,
    s: &Bt,
    icons: &Icons,
    item: &Item,
    resp: &egui::Response,
    trade: Option<&str>,
) {
    let add = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let color = rarity(item.rarity);
        // The popup frame has its own margin; draw the item flush inside a rarity frame.
        Frame::new()
            .fill(skin().bg1)
            .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
            .corner_radius(CornerRadius::same(R_LG))
            .inner_margin(Margin::ZERO)
            .show(ui, |ui| {
                ui.set_width(372.0);
                item_body(ui, t, s, icons, item);
                if let Some(league) = trade {
                    // Footer inside the frame: how to open the item on trade.
                    Frame::new()
                        .fill(accent().gamma_multiply(0.08))
                        .corner_radius(CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: R_LG,
                            se: R_LG,
                        })
                        .inner_margin(Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.set_width(372.0 - 28.0);
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                                paint_icon(ui.painter(), r, Icon::External, accent_hi());
                                ui.label(sb(s.trade_hint, 12.0).color(accent_hi()));
                            });
                            ui.label(
                                RichText::new(fmt1(s.trade_league_fmt, league))
                                    .size(11.0)
                                    .color(skin().text_faint),
                            );
                        });
                }
            });
    };
    if crate::devshot::tip() == Some(item.slot.as_str()) {
        egui::Area::new(resp.id.with("dev-tip"))
            .order(egui::Order::Tooltip)
            .fixed_pos(resp.rect.right_top() + vec2(8.0, -60.0))
            .constrain(true)
            .show(ui.ctx(), |ui| {
                Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(392.0);
                    add(ui);
                });
            });
        return;
    }
    smooth_tooltip(ui, resp, 392.0, add);
}

fn mod_color(kind: ModKind) -> Color32 {
    match kind {
        ModKind::Enchant | ModKind::Rune => MOD_ENCHANT,
        ModKind::Implicit => MOD_IMPLICIT,
        ModKind::Fractured => MOD_FRACTURED,
        ModKind::Explicit => MOD_EXPLICIT,
        ModKind::Desecrated => MOD_DESECRATED,
        ModKind::Crafted => MOD_CRAFTED,
    }
}

pub(super) fn rarity(r: Rarity) -> Color32 {
    match r {
        Rarity::Normal => RARITY_NORMAL,
        Rarity::Magic => RARITY_MAGIC,
        Rarity::Rare => RARITY_RARE,
        Rarity::Unique => RARITY_UNIQUE,
        Rarity::Gem => RARITY_GEM,
        Rarity::Currency => RARITY_CURRENCY,
        Rarity::Other => skin().text,
    }
}

/// Slot label in the interface language.
pub(super) fn slot_label(s: &Bt, slot: &str) -> String {
    match slot {
        "Weapon" => s.slot_weapon,
        "Offhand" => s.slot_offhand,
        "Weapon2" => s.slot_weapon_swap,
        "Offhand2" => s.slot_offhand_swap,
        "Helm" => s.slot_helmet,
        "BodyArmour" => s.slot_body,
        "Gloves" => s.slot_gloves,
        "Boots" => s.slot_boots,
        "Belt" => s.slot_belt,
        "Amulet" => s.slot_amulet,
        "Ring" | "Ring2" | "Ring3" => s.slot_ring,
        "Flask" => s.slot_flask,
        "Charm" => s.slot_charm,
        "PassiveJewels" => s.slot_jewel,
        other => return other.to_owned(),
    }
    .to_owned()
}
