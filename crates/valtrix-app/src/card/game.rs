// free signals: https://194-242-56-10.sslip.io/m/gh
//! Game-like overlay: the item as the game's own tooltip, its modifiers switching the
//! search filters, then the plain listings table. Frame and ornaments are drawn here;
//! no game art is used. Never shows an estimate.

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_core::config::DisplayCurrency;
use valtrix_poe_data::trade_data::Lang;
use valtrix_poe_data::{Affix, ItemData, ModKind, Rarity};
use valtrix_pricecheck::currency::Currency;
use valtrix_pricecheck::filters::{SearchFilters, StatFilter};
use valtrix_pricecheck::session::Phase;

use super::filters::{ages, bounds, more_limits, prop_name, stat_color, stat_tip, tier_tag};
use super::format::{mod_text, value};
use super::{CardAction, PriceLine, listings};
use crate::i18n::{Tr, currency_name, data_lang, fmt1};
use crate::pages::settings::strings::{Ss, ss};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

const PREFIX: Color32 = Color32::from_rgb(0xe0, 0x7a, 0x72);
const SUFFIX: Color32 = Color32::from_rgb(0x7c, 0xb0, 0xf0);
const AUGMENTED: Color32 = Color32::from_rgb(0x9a, 0xa2, 0xff);
const BLOOD: Color32 = Color32::from_rgb(0xe0, 0x30, 0x30);
/// Behind the words of a line that is searched by.
const MARK: Color32 = Color32::from_rgb(0x3a, 0x38, 0x4a);
/// Width of the columns beside a line: the tier on the left, the bounds on the right.
const SIDE_W: f32 = 50.0;
const SIZE: f32 = 14.5;

/// The nameplate: name and base centred in the rarity colour between two gold lines.
pub fn nameplate(ui: &mut Ui, title: &str, base: Option<&str>, rarity: Color32) {
    let h = if base.is_some() { 54.0 } else { 36.0 };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::ZERO, lerp_color(Color32::BLACK, rarity, 0.07));
    // Light from the middle, dark ends.
    p.add(fading_band(r, rarity.gamma_multiply(0.14)));
    let inside = egui::StrokeKind::Inside;
    p.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, accent()), inside);
    let inner = Stroke::new(1.0, accent().gamma_multiply(0.35));
    p.rect_stroke(r.shrink(3.0), CornerRadius::ZERO, inner, inside);
    // Ornaments at the ends: a diamond between two short rays.
    for (x, dir) in [(r.left() + 14.0, 1.0), (r.right() - 14.0, -1.0)] {
        let c = pos2(x, r.center().y);
        diamond(p, c, 5.0, accent());
        diamond(p, c, 2.0, accent_hi());
        for dy in [-1.0, 1.0] {
            let ray = [
                c + vec2(0.0, dy * 7.0),
                c + vec2(-dir * 7.0, dy * (r.height() / 2.0 - 5.0)),
            ];
            p.line_segment(ray, Stroke::new(1.0, accent().gamma_multiply(0.6)));
        }
        let tail = [c + vec2(dir * 8.0, 0.0), c + vec2(dir * 18.0, 0.0)];
        p.line_segment(tail, Stroke::new(1.0, accent().gamma_multiply(0.6)));
    }
    let max_w = r.width() - 76.0;
    let line = |text: &str| {
        // Long names shrink instead of running into the ornaments.
        let mut size = 20.0;
        loop {
            let g = p.layout_no_wrap(text.to_owned(), semibold(size), rarity);
            if g.size().x <= max_w || size <= 12.0 {
                return g;
            }
            size -= 1.0;
        }
    };
    let lines: Vec<_> = std::iter::once(title).chain(base).map(line).collect();
    let total: f32 = lines.iter().map(|g| g.size().y - 3.0).sum();
    let mut y = r.center().y - total / 2.0 - 1.5;
    for g in lines {
        let size = g.size();
        p.galley(pos2(r.center().x - size.x / 2.0, y), g, rarity);
        y += size.y - 3.0;
    }
}

/// `color` in the middle of `r`, transparent at its left and right ends.
fn fading_band(r: Rect, color: Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    for (x, c) in [
        (r.left(), Color32::TRANSPARENT),
        (r.center().x, color),
        (r.right(), Color32::TRANSPARENT),
    ] {
        mesh.colored_vertex(pos2(x, r.top()), c);
        mesh.colored_vertex(pos2(x, r.bottom()), c);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    mesh
}

fn diamond(p: &egui::Painter, c: egui::Pos2, r: f32, color: Color32) {
    p.add(egui::Shape::convex_polygon(
        vec![c + vec2(0.0, -r), c + vec2(r, 0.0), c + vec2(0.0, r), c + vec2(-r, 0.0)],
        color.gamma_multiply(0.35),
        Stroke::new(1.0, color),
    ));
}

/// Gold line fading out at both ends.
fn separator(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    let line = Rect::from_center_size(r.center(), vec2(r.width() * 0.72, 1.2));
    ui.painter().add(fading_band(line, accent()));
}

fn span(job: &mut LayoutJob, text: &str, size: f32, color: Color32) {
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: regular(size),
            color,
            ..Default::default()
        },
    );
}

/// Centred, wrapped line.
fn centered(ui: &mut Ui, mut job: LayoutJob) {
    job.halign = Align::Center;
    job.wrap.max_width = ui.available_width();
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 3.0), Sense::hover());
    ui.painter().galley(pos2(r.center().x, r.top() + 1.5), g, skin().text);
}

fn line(ui: &mut Ui, text: &str, color: Color32) {
    let mut job = LayoutJob::default();
    span(&mut job, text, SIZE, color);
    centered(ui, job);
}

/// The game's name of a property in the interface language.
fn prop_label<'a>(s: &'a Ss, name: &'a str) -> &'a str {
    match name {
        "Physical Damage" => s.p_phys,
        "Elemental Damage" => s.p_elem,
        "Fire Damage" => s.p_fire,
        "Cold Damage" => s.p_cold,
        "Lightning Damage" => s.p_light,
        "Chaos Damage" => s.p_chaos,
        "Critical Hit Chance" => s.p_crit,
        "Attacks per Second" => s.p_aps,
        "Armour" => s.p_armour,
        "Evasion Rating" | "Evasion" => s.p_evasion,
        "Energy Shield" => s.p_es,
        "Block chance" | "Block Chance" => s.p_block,
        "Quality" => s.p_quality,
        "Spirit" => s.p_spirit,
        other => other,
    }
}

fn prop_color(name: &str, augmented: bool) -> Color32 {
    match name {
        "Fire Damage" => Color32::from_rgb(0xe8, 0x5a, 0x3c),
        "Cold Damage" => Color32::from_rgb(0x5c, 0x94, 0xe0),
        "Lightning Damage" => Color32::from_rgb(0xf0, 0xd0, 0x3c),
        "Chaos Damage" => Color32::from_rgb(0xd0, 0x40, 0xa0),
        _ if augmented => AUGMENTED,
        _ => skin().text,
    }
}

/// Property value without the game's notes: `82-142 (augmented)` → `82-142`.
/// Every range of a list stays: `27-36 (fire), 9-13 (cold)` → `27-36, 9-13`.
fn bare_value(v: &str) -> String {
    let parts = v.split(", ").map(|p| p.split(" (").next().unwrap_or(p).trim());
    parts.collect::<Vec<_>>().join(", ")
}

/// Trade filter of a printed property.
fn prop_id(name: &str) -> Option<&'static str> {
    Some(match name {
        "Critical Hit Chance" => "crit",
        "Attacks per Second" => "aps",
        "Armour" => "ar",
        "Evasion Rating" | "Evasion" => "ev",
        "Energy Shield" => "es",
        "Block chance" | "Block Chance" => "block",
        "Spirit" => "spirit",
        "Level" => "gem_level",
        "Quality" => "quality",
        "Area Level" => "area_level",
        _ => return None,
    })
}

/// Rarity, level, then the item's numbers; those the trade site can filter by are
/// switches like the modifiers.
fn properties(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss, item: &ItemData) {
    let rarity = match item.rarity {
        Some(Rarity::Normal) => s.r_normal,
        Some(Rarity::Magic) => s.r_magic,
        Some(Rarity::Rare) => s.r_rare,
        Some(Rarity::Unique) => s.r_unique,
        _ => "",
    };
    if !rarity.is_empty() {
        let color = rarity_color(item.rarity.as_ref());
        pair(ui, s.rarity, rarity, color);
    }
    let mut no_filters = None;
    let filters = sh.session.filters.as_mut();
    let props = match filters {
        Some(f) => {
            if let (Some(level), Some(_)) = (item.item_level, f.item_level_min) {
                let mut min = f.item_level_min.map(f64::from);
                let line = Line {
                    job: pair_job(s.p_ilvl, &level.to_string(), skin().text),
                    tag: None,
                    tip: s.prop_filter_hint.to_owned(),
                    enabled: &mut f.use_item_level,
                    min: &mut min,
                    max: None,
                    value: Some(f64::from(level)),
                };
                filter_line(ui, t, s, "ilvl", line);
                f.item_level_min = Some(min.unwrap_or(1.0).clamp(1.0, 100.0) as u32);
            }
            f.props.as_mut_slice()
        }
        None => {
            no_filters = item.item_level;
            &mut []
        }
    };
    if let Some(level) = no_filters {
        pair(ui, s.p_ilvl, &level.to_string(), skin().text);
    }
    if item.properties.is_empty() {
        return;
    }
    if !rarity.is_empty() {
        separator(ui);
    }
    for p in &item.properties {
        let label = prop_label(s, &p.name);
        let Some(v) = p.value.as_deref() else {
            line(ui, label, skin().text_dim);
            continue;
        };
        let augmented = p.augmented || v.contains("augmented");
        let color = prop_color(&p.name, augmented);
        let filter = prop_id(&p.name).and_then(|id| props.iter_mut().find(|f| f.id == id));
        match filter {
            Some(f) => prop_line(ui, t, s, f, pair_job(label, &bare_value(v), color)),
            None => pair(ui, label, &bare_value(v), color),
        }
    }
    // Not printed by the game.
    for f in props
        .iter_mut()
        .filter(|f| f.id.ends_with("dps") || f.id == "gem_sockets")
    {
        let value = if f.id == "gem_sockets" {
            format!("{:.0}", f.value)
        } else {
            format!("{:.1}", f.value)
        };
        let job = pair_job(prop_name(t, s, &f.id.clone()), &value, AUGMENTED);
        prop_line(ui, t, s, f, job);
    }
}

fn prop_line(ui: &mut Ui, t: &Tr, s: &Ss, f: &mut valtrix_pricecheck::filters::PropFilter, job: LayoutJob) {
    let line = Line {
        job,
        tag: None,
        tip: s.prop_filter_hint.to_owned(),
        enabled: &mut f.enabled,
        min: &mut f.min,
        max: Some(&mut f.max),
        value: Some(f.value),
    };
    filter_line(ui, t, s, &f.id, line);
}

fn pair_job(label: &str, value: &str, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    span(&mut job, &format!("{label}: "), SIZE, skin().text_dim);
    span(&mut job, value, SIZE, color);
    job
}

fn pair(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    centered(ui, pair_job(label, value, color));
}

fn requirements(ui: &mut Ui, t: &Tr, item: &ItemData) {
    let r = &item.requirements;
    let mut req = Vec::new();
    if let Some(l) = r.level {
        req.push(format!("{} {l}", t.item_level_short));
    }
    for (v, name) in [(r.str, t.attr_str), (r.dex, t.attr_dex), (r.int, t.attr_int)] {
        if let Some(v) = v {
            req.push(format!("{v} {name}"));
        }
    }
    // A gem's sockets are a filter line among its properties.
    let sockets = item
        .sockets
        .filter(|n| *n > 0 && item.rarity != Some(valtrix_poe_data::Rarity::Gem));
    if req.is_empty() && sockets.is_none() {
        return;
    }
    separator(ui);
    if !req.is_empty() {
        let text = format!("{} {}", t.item_requires, req.join(", "));
        line(ui, &text, skin().text_dim);
    }
    if let Some(n) = sockets {
        line(ui, &format!("{} {n}", t.item_sockets), skin().text_dim);
    }
}

/// A line of the tooltip that switches a filter.
struct Line<'a> {
    job: LayoutJob,
    tag: Option<(String, Color32)>,
    tip: String,
    enabled: &'a mut bool,
    min: &'a mut Option<f64>,
    /// `None`: the filter has only a minimum.
    max: Option<&'a mut Option<f64>>,
    value: Option<f64>,
}

/// "31+", "31–40", "≤40".
fn bounds_text(min: Option<f64>, max: Option<f64>) -> String {
    match (min, max) {
        (Some(a), Some(b)) => format!("{}–{}", value(a), value(b)),
        (Some(a), None) => format!("{}+", value(a)),
        (None, Some(b)) => format!("≤{}", value(b)),
        (None, None) => "…".to_owned(),
    }
}

/// The words in the middle, marked while they are searched by (a click switches that),
/// the tier on the left, and on the right the bounds: a click there opens them for
/// editing in the line below.
fn filter_line(ui: &mut Ui, t: &Tr, s: &Ss, id: impl std::hash::Hash + std::fmt::Debug, mut l: Line) {
    let id = ui.scope_id().with(("game-line", id));
    let w = ui.available_width();
    l.job.halign = Align::Center;
    l.job.wrap.max_width = w - 2.0 * SIDE_W - 8.0;
    let g = ui.fonts_mut(|f| f.layout_job(l.job));
    let (row, _) = ui.allocate_exact_size(vec2(w, g.size().y + 3.0), Sense::hover());
    let words = row.shrink2(vec2(SIDE_W, 0.0));
    let resp = ui
        .interact(words, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let at = pos2(row.center().x, row.top() + 1.5);
    let p = ui.painter();
    if *l.enabled || resp.hovered() {
        let k = if *l.enabled { 1.0 } else { 0.45 };
        for line in &g.rows {
            let r = line.rect().translate(at.to_vec2());
            p.rect_filled(r.expand2(vec2(5.0, 0.5)), CornerRadius::same(1), MARK.gamma_multiply(k));
        }
    }
    p.galley(at, g, skin().text);
    if let Some((tag, color)) = l.tag {
        p.text(
            pos2(row.left() + 4.0, row.center().y),
            Align2::LEFT_CENTER,
            tag,
            semibold(SIZE),
            color,
        );
    }
    let clicked = resp.clicked();
    resp.on_hover_text(l.tip);
    if clicked {
        *l.enabled = !*l.enabled;
    }
    if !*l.enabled || l.value.is_none() {
        return;
    }
    let edit_id = egui::Id::unique("game-edit");
    let open = ui.ctx().data(|d| d.get_temp::<egui::Id>(edit_id)) == Some(id);
    let side = Rect::from_min_max(pos2(row.right() - SIDE_W, row.top()), row.max);
    let hit = ui
        .interact(side, id.with("bounds"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if hit.hovered() || open {
        accent_hi()
    } else {
        skin().text_faint
    };
    let text = bounds_text(*l.min, l.max.as_deref().copied().flatten());
    ui.painter().text(
        pos2(side.right() - 4.0, side.center().y),
        Align2::RIGHT_CENTER,
        text,
        regular(13.0),
        color,
    );
    if hit.on_hover_text(s.edit_bounds).clicked() {
        ui.ctx().data_mut(|d| {
            if open {
                d.remove::<egui::Id>(edit_id);
            } else {
                d.insert_temp(edit_id, id);
            }
        });
    }
    if open {
        let (r, _) = ui.allocate_exact_size(vec2(w, 27.0), Sense::hover());
        let width = if l.max.is_some() { 136.0 } else { 68.0 };
        let field = Rect::from_center_size(r.center(), vec2(width, 22.0));
        let frame = Stroke::new(1.0, skin().border);
        bounds(ui, t, field, id.with("edit"), l.min, l.max, l.value);
        ui.painter()
            .rect_stroke(field, CornerRadius::same(2), frame, egui::StrokeKind::Outside);
    }
}

/// One modifier as a switch.
fn modifier(ui: &mut Ui, t: &Tr, s: &Ss, f: &mut StatFilter, i: usize, lang: Lang) {
    let shown = mod_text(&f.template, &f.text, lang);
    let color = match f.kind {
        ModKind::Explicit | ModKind::Unique | ModKind::Implicit if !f.fractured && !f.desecrated => AUGMENTED,
        _ => stat_color(f),
    };
    let color = if f.enabled { color } else { color.gamma_multiply(0.85) };
    let mut job = LayoutJob::default();
    span(&mut job, &shown, SIZE, color);
    let tag = (f.tier.is_some() || matches!(f.kind, ModKind::Rune | ModKind::Enchant)).then(|| {
        let color = match f.affix {
            Some(Affix::Prefix) => PREFIX,
            Some(Affix::Suffix) => SUFFIX,
            _ => skin().text_faint,
        };
        (tier_tag(f), color)
    });
    let mut tip = stat_tip(t, f, &shown);
    if !tip.is_empty() {
        tip.push('\n');
    }
    tip.push_str(s.click_filter);
    let line = Line {
        job,
        tag,
        tip,
        enabled: &mut f.enabled,
        min: &mut f.min,
        max: Some(&mut f.max),
        value: f.item_value,
    };
    filter_line(ui, t, s, i, line);
}

/// Several modifiers of one kind as one sum, marked with a joining arrow.
fn totals(ui: &mut Ui, t: &Tr, s: &Ss, f: &mut SearchFilters, lang: Lang) {
    if f.totals.is_empty() {
        return;
    }
    separator(ui);
    for i in 0..f.totals.len() {
        let parts = f.totals[i].parts.iter().map(|p| &f.stats[*p]);
        let parts: Vec<String> = parts.map(|p| mod_text(&p.template, &p.text, lang)).collect();
        let total = &mut f.totals[i];
        let text = valtrix_poe_data::l10n::stat_text(&total.text, lang);
        let color = if total.enabled { skin().text } else { skin().text_dim };
        let mut job = LayoutJob::default();
        span(&mut job, &text, SIZE, color);
        let mut on = total.enabled;
        let row = ui.cursor().min;
        let line = Line {
            job,
            tag: None,
            tip: format!("{}\n{}", parts.join("\n"), s.total_hint),
            enabled: &mut on,
            min: &mut total.min,
            max: Some(&mut total.max),
            value: Some(total.value),
        };
        filter_line(ui, t, s, ("total", i), line);
        joining_arrow(ui.painter(), row + vec2(11.0, 11.0), skin().text_dim);
        f.switch_total(i, on);
    }
}

/// Two strokes running into one.
fn joining_arrow(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    for x in [-4.5, 4.5] {
        p.line_segment([c + vec2(x, 5.5), c + vec2(0.0, 0.5)], stroke);
    }
    p.line_segment([c + vec2(0.0, 0.5), c + vec2(0.0, -5.5)], stroke);
    for x in [-2.5, 2.5] {
        p.line_segment([c + vec2(x, -3.0), c + vec2(0.0, -5.5)], stroke);
    }
}

/// Rune, enchant and implicit lines stand apart from the item's own modifiers.
fn block(kind: ModKind) -> u8 {
    match kind {
        ModKind::Rune | ModKind::Enchant => 0,
        ModKind::Implicit => 1,
        _ => 2,
    }
}

fn modifiers(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss, item: &ItemData) {
    let lang = data_lang(sh.config.general.language);
    if let Some(f) = sh.session.filters.as_mut().filter(|f| !f.stats.is_empty()) {
        for b in 0..3u8 {
            let rows: Vec<usize> = (0..f.stats.len()).filter(|i| block(f.stats[*i].kind) == b).collect();
            if rows.is_empty() {
                continue;
            }
            separator(ui);
            for i in rows {
                modifier(ui, t, s, &mut f.stats[i], i, lang);
            }
        }
        totals(ui, t, s, f, lang);
        return;
    }
    // Nothing to search by (currency, gems): the texts only.
    let lines: Vec<&str> = item
        .mods
        .iter()
        .flat_map(|m| &m.lines)
        .map(|l| l.text.as_str())
        .chain(item.description.iter().map(String::as_str))
        .take(8)
        .collect();
    if !lines.is_empty() {
        separator(ui);
    }
    for l in lines {
        line(ui, l, AUGMENTED);
    }
}

fn flags(ui: &mut Ui, t: &Tr, item: &ItemData) {
    let f = &item.flags;
    let marks = [
        (f.corrupted, t.chip_corrupted, BLOOD),
        (f.mirrored, t.chip_mirrored, MOD_ENCHANT),
        (f.unidentified, t.chip_unidentified, BLOOD),
    ];
    if marks.iter().any(|m| m.0) {
        separator(ui);
    }
    for (_, text, color) in marks.into_iter().filter(|m| m.0) {
        line(ui, text, color);
    }
    if let Some(note) = &item.note {
        separator(ui);
        line(ui, note, RARITY_CURRENCY);
    }
}

/// Quick price or a broader one: diamonds as radio buttons.
fn rolls(ui: &mut Ui, sh: &mut Shared, s: &Ss) {
    let mut options = [(1.0, 0), (0.9, 10), (0.8, 20)]
        .map(|(k, pct)| {
            let text = if pct == 0 {
                s.roll_usual.to_owned()
            } else {
                fmt1(s.roll_broad_fmt, pct)
            };
            (k, ui.painter().layout_no_wrap(text, regular(13.5), skin().text))
        })
        .to_vec();
    let (gap, mark) = (16.0, 17.0);
    let width =
        |o: &[(f64, std::sync::Arc<egui::Galley>)]| o.iter().map(|(_, g)| g.size().x + mark + gap).sum::<f32>() - gap;
    // A narrow card or a long language keeps the first two.
    if width(&options) > ui.available_width() {
        options.pop();
    }
    let total = width(&options);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let mut x = row.center().x - total / 2.0;
    for (i, (k, g)) in options.into_iter().enumerate() {
        let w = g.size().x + mark;
        let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, row.height()));
        x += w + gap;
        let resp = ui
            .interact(r, ui.scope_id().with(("rolls", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = (sh.roll_multiplier - k).abs() < 0.01;
        let color = if on || resp.hovered() {
            skin().text
        } else {
            skin().text_dim
        };
        let p = ui.painter();
        let c = pos2(r.left() + 6.0, r.center().y);
        diamond(p, c, 5.5, if on { accent() } else { skin().text_faint });
        if on {
            diamond(p, c, 2.5, accent_hi());
        }
        p.galley_with_override_text_color(pos2(r.left() + mark, r.center().y - g.size().y / 2.0), g, color);
        if resp.clicked() {
            sh.roll_multiplier = k;
            sh.session.scale_bounds(k);
        }
    }
}

/// "More filters" as a quiet centred line.
fn more(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss) {
    let id = egui::Id::unique("game-more");
    let open = ui
        .ctx()
        .data(|d| d.get_temp(id))
        .unwrap_or_else(crate::devshot::expand_all);
    let text = format!("{} {}", if open { "–" } else { "+" }, s.more_filters);
    let link = egui::Button::new(RichText::new(text).size(13.0).color(skin().text_faint)).frame(false);
    if ui.vertical_centered(|ui| ui.add(link)).inner.clicked() {
        ui.ctx().data_mut(|d| d.insert_temp(id, !open));
    }
    if open {
        more_limits(ui, sh, t, false);
        if sh.session.filters_modified() && ghost_button(ui, t.btn_reset_filters).clicked() {
            sh.session.reset_filters();
            sh.roll_multiplier = 1.0;
        }
    }
}

/// "10/31 · Results from pathofexile.com/trade" and the refresh button.
fn results_line(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss) {
    let Some(r) = sh.session.result.as_ref() else {
        return;
    };
    let count = format!("{}/{}", r.listings.len(), r.total_found);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(
        pos2(row.left() + 2.0, row.center().y),
        Align2::LEFT_CENTER,
        count,
        regular(13.0),
        skin().text_faint,
    );
    let lang = data_lang(sh.config.general.language);
    let link = match (sh.session.filters.as_ref(), sh.session.item.as_ref()) {
        (Some(f), Some(item)) => Some(valtrix_pricecheck::trade_url::build(
            f,
            item,
            lang,
            &sh.config.price_check.league,
        )),
        _ => None,
    };
    let from = ui
        .painter()
        .layout_no_wrap(format!("{} ", s.results_from), regular(13.0), skin().text_faint);
    let host = format!("{}/trade", lang.trade_host().trim_start_matches("www."));
    let site = ui.painter().layout_no_wrap(host, semibold(13.0), skin().text);
    let x = row.center().x - (from.size().x + site.size().x) / 2.0;
    let y = row.center().y;
    let site_rect = Rect::from_min_size(pos2(x + from.size().x, y - site.size().y / 2.0), site.size());
    ui.painter()
        .galley(pos2(x, y - from.size().y / 2.0), from, skin().text_faint);
    let resp = ui
        .interact(site_rect.expand(3.0), ui.scope_id().with("trade-site"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if resp.hovered() { accent_hi() } else { skin().text };
    ui.painter().galley_with_override_text_color(site_rect.min, site, color);
    ui.painter().hline(
        site_rect.x_range(),
        site_rect.bottom() - 1.0,
        Stroke::new(1.0, color.gamma_multiply(0.6)),
    );
    if let Some(link) = link {
        let mut tip = fmt1(t.trade_link_fmt, lang.trade_host());
        if link.unmapped > 0 {
            tip = format!("{tip}\n{}", fmt1(t.trade_link_partial_fmt, link.unmapped));
        }
        if resp.on_hover_text(tip).clicked()
            && let Err(e) = open::that(&link.url)
        {
            tracing::warn!("opening trade link failed: {e}");
        }
    }
    let button = Rect::from_min_max(pos2(row.right() - 26.0, row.top()), row.max);
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("game-refresh").max_rect(button));
    if icon_button(&mut child, Icon::Refresh, false)
        .on_hover_text(t.btn_research)
        .clicked()
    {
        sh.session.search();
    }
}

/// Currency of the prices, base or class, listing age: three equal lists in a row.
fn pickers(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss, item: &ItemData) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let w = (ui.available_width() - 12.0) / 3.0;
        currency_picker(ui, sh, t, s, w);
        let class = item.item_class.as_deref().map(|c| super::class_label(sh, c));
        let Some(f) = sh.session.filters.as_mut() else {
            return;
        };
        if let (Some(base), Some(class)) = (f.base_type.clone(), class) {
            let base = crate::game_text::name(&base).to_owned();
            dropdown(
                ui,
                "game-base",
                w,
                &mut f.use_base_type,
                &[(true, base), (false, class)],
            );
        }
        dropdown(ui, "game-age", w, &mut f.max_age_days, &ages(t));
    });
}

/// Card body (the nameplate is the window's title bar).
pub fn show(ui: &mut Ui, sh: &mut Shared, t: &Tr, item: &ItemData) -> Vec<CardAction> {
    let s = ss(sh.config.general.language);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        properties(ui, sh, t, s, item);
        requirements(ui, t, item);
        modifiers(ui, sh, t, s, item);
        flags(ui, t, item);
    });
    ui.add_space(6.0);

    if sh.session.phase == Phase::Unsupported {
        super::price_line(ui, sh, t, PriceLine::Count);
        ui.add_space(4.0);
        if super::exchange::actions(ui, sh, t) {
            return Vec::new();
        }
        super::action_row(ui, sh, t);
        return Vec::new();
    }
    ui.spacing_mut().item_spacing.y = 4.0;
    more(ui, sh, t, s);
    rolls(ui, sh, s);
    if sh.session.phase == Phase::Ready {
        if sh.session.filters_dirty() && super::minimal::wide_button(ui, t.btn_research_dirty) {
            sh.session.search();
        }
        results_line(ui, sh, t, s);
    } else {
        super::price_line(ui, sh, t, PriceLine::Count);
    }
    pickers(ui, sh, t, s, item);
    let Some(result) = sh.session.listings_view().cloned() else {
        return Vec::new();
    };
    if listings::show(ui, sh, t, &result, listings::Table::Game) {
        sh.session.load_more();
    }
    super::widen_link(ui, sh, t);
    if !super::is_partial(sh) {
        super::footer(ui, sh, t, &result);
    }
    Vec::new()
}

/// The currency other prices are compared in. Only a view: it changes no search.
fn currency_picker(ui: &mut Ui, sh: &mut Shared, t: &Tr, s: &Ss, width: f32) {
    let configured = sh.config.price_check.display_currency;
    let before = sh.overlay.currency.or(super::forced_currency(configured));
    let mut value = before;
    let mut options: Vec<(Option<Currency>, String)> = Vec::new();
    if configured == DisplayCurrency::Auto {
        options.push((None, s.cur_as_listed.to_owned()));
    }
    let main = Currency::MAIN.into_iter();
    options.extend(main.map(|c| (Some(c), currency_name(t, c).to_owned())));
    dropdown(ui, "game-currency", width, &mut value, &options);
    if value != before {
        sh.overlay.currency = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_values_lose_the_games_notes() {
        assert_eq!(bare_value("288-534 (augmented)"), "288-534");
        assert_eq!(bare_value("+20% (augmented)"), "+20%");
        assert_eq!(bare_value("1.20"), "1.20");
        assert_eq!(
            bare_value("27-36 (fire), 9-13 (cold), 5-82 (lightning)"),
            "27-36, 9-13, 5-82"
        );
    }
}
