// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Equipment as a paper doll, laid out like the game's inventory: helmet on top,
//! weapons left and right, body armour in the middle with the rings and amulet beside
//! it, gloves / belt / boots below; flasks, charms and jewels in rows underneath.
//! Each slot shows the item's picture (the icon layer, else a drawn silhouette), a
//! rarity-coloured frame and its name, and the in-game style tooltip on hover.

use egui::{Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_build::{Character, Item};

use super::strings::Bt;
use super::trade::TradeCtx;
use super::*;
use crate::icons::Icons;

/// Inventory slots: id, x, y, width, height (grid units).
const DOLL: [(&str, f32, f32, f32, f32); 10] = [
    ("Weapon", 0.0, 0.0, 2.0, 4.15),
    ("Helm", 3.5, 0.0, 2.0, 2.0),
    ("Amulet", 5.65, 0.95, 1.2, 1.2),
    ("Offhand", 7.0, 0.0, 2.0, 4.15),
    ("Ring", 2.15, 2.55, 1.2, 1.2),
    ("BodyArmour", 3.5, 2.15, 2.0, 3.0),
    ("Ring2", 5.65, 2.55, 1.2, 1.2),
    ("Gloves", 0.0, 4.3, 2.0, 2.2),
    ("Boots", 7.0, 4.3, 2.0, 2.2),
    ("Belt", 3.5, 5.3, 2.0, 1.2),
];
const GRID_W: f32 = 9.0;
const GRID_H: f32 = 6.5;
/// Weapon set tabs (I / II) above the weapon (grid units), as in the game.
const TABS_H: f32 = 0.55;
/// Side of a one-cell slot: rings, charms, jewels (grid units).
const CELL: f32 = 1.2;

/// `trade`: items open their trade search when clicked (`None` = not clickable).
#[allow(clippy::too_many_arguments)]
pub(super) fn doll_card(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    icons: &Icons,
    ch: &Character,
    weapon_set: &mut u8,
    trade: Option<&TradeCtx>,
    pair: Option<Pair>,
) {
    if !matches!(*weapon_set, 1 | 2) {
        *weapon_set = 1;
    }
    let slot = |ui: &mut Ui, rect: Rect, kind: &str, item: Option<&Item>, id: (&str, usize)| {
        slot_view(ui, t, s, icons, rect, kind, item, id, trade);
    };
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        let top = ui.cursor().top();
        ui.horizontal(|ui| {
            caption(ui, t.build_equipment);
            let n = ch.equipment.len() + ch.flasks.len() + ch.jewels.len();
            if n > 0 {
                ui.label(RichText::new(n.to_string()).size(12.0).color(skin().text_faint));
            }
        });
        ui.add_space(10.0);

        let avail = ui.available_width();
        let u = (avail / GRID_W).min(60.0).floor();
        let (area, _) = ui.allocate_exact_size(vec2(avail, (GRID_H + TABS_H) * u), Sense::hover());
        let origin = pos2(area.center().x - GRID_W * u / 2.0, area.top() + TABS_H * u);
        // Weapon set tabs over the weapon, like the game's I / II.
        let tabs = Rect::from_min_size(pos2(origin.x, area.top()), vec2(2.0 * u, TABS_H * u - 6.0));
        let tab_w = (tabs.width() - 4.0) / 2.0;
        for set in [1u8, 2] {
            let r = Rect::from_min_size(
                pos2(tabs.left() + f32::from(set - 1) * (tab_w + 4.0), tabs.top()),
                vec2(tab_w, tabs.height()),
            );
            let filled = ch.equipment.iter().any(|i| match set {
                1 => i.slot == "Weapon" || i.slot == "Offhand",
                _ => i.slot == "Weapon2" || i.slot == "Offhand2",
            });
            let resp = set_tab(ui, r, set, *weapon_set == set, filled);
            if resp.clicked() {
                *weapon_set = set;
            }
            resp.on_hover_text(format!("{} {}", s.weapon_set, if set == 1 { "I" } else { "II" }));
        }
        for (i, (kind, x, y, w, h)) in DOLL.into_iter().enumerate() {
            let id = match (kind, *weapon_set) {
                ("Weapon", 2) => "Weapon2",
                ("Offhand", 2) => "Offhand2",
                _ => kind,
            };
            let item = ch.equipment.iter().find(|i| i.slot == id);
            let rect = Rect::from_min_size(origin + vec2(x * u, y * u), vec2(w * u, h * u));
            slot(ui, rect, id, item, (id, i));
        }

        // Flasks and charms: flasks two cells tall, charms one; always two flask slots.
        let flasks: Vec<&Item> = ch.flasks.iter().filter(|i| i.slot == "Flask").collect();
        let charms: Vec<&Item> = ch.flasks.iter().filter(|i| i.slot == "Charm").collect();
        let flask_n = flasks.len().max(2);
        ui.add_space(u * 0.35);
        row_caption(ui, s.flasks_charms);
        let cells = flask_n as f32 + charms.len() as f32 + if charms.is_empty() { 0.0 } else { 0.5 };
        let cell = u * CELL;
        let step = cell + 6.0;
        let (area, _) = ui.allocate_exact_size(vec2(avail, 2.0 * cell), Sense::hover());
        let mut x = area.center().x - (cells * step - 6.0) / 2.0;
        for i in 0..flask_n {
            let rect = Rect::from_min_size(pos2(x, area.top()), vec2(cell, 2.0 * cell));
            slot(ui, rect, "Flask", flasks.get(i).copied(), ("flask", i));
            x += step;
        }
        x += step * 0.5;
        for (i, item) in charms.iter().enumerate() {
            // Charms sit on the flasks' baseline.
            let rect = Rect::from_min_size(pos2(x, area.top() + cell), vec2(cell, cell));
            slot(ui, rect, "Charm", Some(item), ("charm", i));
            x += step;
        }

        // Jewels and a third ring (Primalist): one-cell slots in rows.
        let extra: Vec<&Item> = ch
            .equipment
            .iter()
            .filter(|i| i.slot == "Ring3")
            .chain(ch.jewels.iter())
            .collect();
        if !extra.is_empty() {
            ui.add_space(u * 0.2);
            row_caption(
                ui,
                if ch.jewels.is_empty() {
                    s.slot_ring
                } else {
                    t.build_jewels
                },
            );
            let per_row = ((avail + 6.0) / step).floor().max(1.0) as usize;
            for (r, chunk) in extra.chunks(per_row).enumerate() {
                let (area, _) = ui.allocate_exact_size(vec2(avail, cell), Sense::hover());
                let w = chunk.len() as f32 * step - 6.0;
                let mut x = area.center().x - w / 2.0;
                for (i, item) in chunk.iter().enumerate() {
                    let rect = Rect::from_min_size(pos2(x, area.top()), vec2(cell, cell));
                    slot(ui, rect, &item.slot, Some(item), ("extra", r * per_row + i));
                    x += step;
                }
            }
        }
        pad_to_pair(ui, pair, top);
    });
}

fn row_caption(ui: &mut Ui, text: &str) {
    ui.label(sb(text.to_uppercase(), 11.0).color(skin().text_faint));
    ui.add_space(4.0);
}

/// One weapon set tab (I / II); `filled` = the set holds a weapon.
fn set_tab(ui: &mut Ui, rect: Rect, set: u8, on: bool, filled: bool) -> egui::Response {
    let resp = ui.interact(rect, ui.scope_id().with(("weapon-set", set)), Sense::click());
    let hov = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    let (fill, stroke, fg) = if on {
        (accent().gamma_multiply(0.22), accent().gamma_multiply(0.6), accent_hi())
    } else {
        (
            skin().bg2.gamma_multiply(0.5 + hov * 0.5),
            skin().border_soft,
            lerp_color(
                if filled { skin().text_dim } else { skin().text_faint },
                skin().text,
                hov,
            ),
        )
    };
    p.rect(
        rect,
        CornerRadius::same(R_SM),
        fill,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    let label = if set == 1 { "I" } else { "II" };
    let g = p.layout_no_wrap(label.to_owned(), semibold(12.0), fg);
    p.galley(rect.center() - g.size() / 2.0, g, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One inventory slot. Two-cell-wide slots carry the name inside; one-cell slots show
/// only the picture (the name would not fit; it is in the tooltip).
#[allow(clippy::too_many_arguments)]
fn slot_view(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    icons: &Icons,
    rect: Rect,
    kind: &str,
    item: Option<&Item>,
    id: impl std::hash::Hash + std::fmt::Debug,
    trade: Option<&TradeCtx>,
) {
    let trade = trade.filter(|_| item.is_some());
    let sense = if trade.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(rect, ui.scope_id().with(id), sense);
    #[cfg(test)]
    if let Some(item) = item {
        SLOTS.with_borrow_mut(|v| v.push((item.title().to_owned(), rect)));
    }
    if ui.is_rect_visible(rect.expand(20.0)) {
        let hov = anim(ui.ctx(), resp.id.with("h"), resp.hovered() && item.is_some(), 0.12);
        let color = item.map_or(skin().text_faint, |i| gear::rarity(i.rarity));
        let p = ui.painter();
        if let Some(_item) = item
            && hov > 0.0
        {
            glow(p, rect.shrink(4.0), 10, color, 0.45 * hov);
        }
        let fill = match item {
            Some(_) => lerp_color(skin().bg0, color, 0.05 + 0.04 * hov),
            None => skin().bg0.gamma_multiply(0.7),
        };
        let stroke = match item {
            Some(_) => lerp_color(skin().border_soft, color, 0.45 + 0.4 * hov),
            None => skin().border_soft.gamma_multiply(0.8),
        };
        p.rect(
            rect,
            CornerRadius::same(R_MD),
            fill,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
        let wide = DOLL
            .iter()
            .any(|(id, .., w, _)| *w >= 2.0 && kind.trim_end_matches('2') == *id);
        let name_h = if wide && item.is_some() { 18.0 } else { 0.0 };
        let art = Rect::from_min_max(rect.min, pos2(rect.max.x, rect.max.y - name_h))
            .shrink(rect.width().min(rect.height()) * 0.06);
        let tex = item.and_then(|i| icons.first(ui.ctx(), &gear::item_keys(i)));
        match (item, tex) {
            (Some(_), Some(tex)) => {
                let fit = fit_rect(art, ui.ctx().tex_manager().read().meta(tex).map(|m| m.resolution));
                p.image(
                    tex,
                    fit,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            (Some(_), None) => silhouette(p, art, kind, color.gamma_multiply(0.9), true),
            (None, _) => silhouette(p, art, kind, skin().text_faint.gamma_multiply(0.35), false),
        }
        if let Some(item) = item.filter(|_| wide) {
            let font = semibold(11.0);
            let title = crate::game_text::item_line(item.title());
            let g = truncated(ui, &title, font, color, rect.width() - 10.0);
            let pos = pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 5.0 - g.size().y);
            ui.painter().galley(pos, g, color);
        }
    }
    match item {
        Some(item) => {
            if let Some(tc) = trade {
                if resp.clicked() {
                    tc.open(item);
                }
                gear::item_tooltip(ui, t, s, icons, item, &resp, Some(&tc.league_name));
                resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            } else {
                gear::item_tooltip(ui, t, s, icons, item, &resp, None);
            }
        }
        None => {
            let label = gear::slot_label(s, kind);
            smooth_tooltip(ui, &resp, 240.0, |ui| {
                ui.label(sb(label, 12.5).color(skin().text_dim));
                ui.label(RichText::new(s.slot_empty).size(12.0).color(skin().text_faint));
            });
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Filled slots drawn on this thread, with their rects (tests).
    pub(super) static SLOTS: std::cell::RefCell<Vec<(String, Rect)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Largest rect of the image's aspect inside `r`.
pub(super) fn fit_rect(r: Rect, size: Option<[usize; 2]>) -> Rect {
    let Some([w, h]) = size.filter(|[w, h]| *w > 0 && *h > 0) else {
        return r;
    };
    let k = (r.width() / w as f32).min(r.height() / h as f32);
    Rect::from_center_size(r.center(), vec2(w as f32 * k, h as f32 * k))
}

// ---------------------------------------------------------------------------
// Slot silhouettes (line art; there is no bundled item art)
// ---------------------------------------------------------------------------

/// Draws the slot's outline into `r` (a square or tall box). `filled` adds a faint
/// wash (an item is there but its picture is not available).
pub(super) fn silhouette(p: &Painter, r: Rect, kind: &str, color: Color32, filled: bool) {
    // A box of the shape's own aspect, centred.
    let aspect = match kind {
        "Weapon" | "Weapon2" => 0.42,
        "Offhand" | "Offhand2" => 0.72,
        "BodyArmour" => 0.8,
        "Flask" => 0.5,
        "Belt" => 2.6,
        _ => 1.0,
    };
    let (mut w, mut h) = (r.width(), r.width() / aspect);
    if h > r.height() {
        h = r.height();
        w = h * aspect;
    }
    let b = Rect::from_center_size(r.center(), vec2(w, h));
    let at = |x: f32, y: f32| pos2(b.left() + x * b.width(), b.top() + y * b.height());
    let width = (b.width().min(b.height()) * 0.045).clamp(1.0, 1.8);
    let stroke = Stroke::new(width, color);
    let wash = if filled {
        color.gamma_multiply(0.12)
    } else {
        Color32::TRANSPARENT
    };
    let poly = |pts: &[(f32, f32)]| -> Vec<Pos2> { pts.iter().map(|&(x, y)| at(x, y)).collect() };
    let outline = |pts: &[(f32, f32)]| {
        let pts = poly(pts);
        if filled {
            fill_fan(p, &pts, wash);
        }
        p.add(Shape::closed_line(pts, stroke));
    };
    match kind {
        "Helm" => {
            outline(&[
                (0.12, 0.62),
                (0.14, 0.42),
                (0.24, 0.22),
                (0.4, 0.12),
                (0.6, 0.12),
                (0.76, 0.22),
                (0.86, 0.42),
                (0.88, 0.62),
                (0.78, 0.86),
                (0.62, 0.86),
                (0.62, 0.6),
                (0.38, 0.6),
                (0.38, 0.86),
                (0.22, 0.86),
            ]);
            p.line_segment(
                [at(0.5, 0.14), at(0.5, 0.5)],
                Stroke::new(width * 0.8, color.gamma_multiply(0.7)),
            );
        }
        "BodyArmour" => {
            outline(&[
                (0.3, 0.06),
                (0.42, 0.06),
                (0.5, 0.16),
                (0.58, 0.06),
                (0.7, 0.06),
                (0.94, 0.22),
                (0.84, 0.44),
                (0.76, 0.38),
                (0.76, 0.94),
                (0.24, 0.94),
                (0.24, 0.38),
                (0.16, 0.44),
                (0.06, 0.22),
            ]);
            p.line_segment(
                [at(0.5, 0.16), at(0.5, 0.94)],
                Stroke::new(width * 0.8, color.gamma_multiply(0.5)),
            );
        }
        "Gloves" => outline(&[
            (0.3, 0.92),
            (0.28, 0.52),
            (0.14, 0.4),
            (0.2, 0.32),
            (0.32, 0.4),
            (0.32, 0.14),
            (0.4, 0.1),
            (0.46, 0.14),
            (0.48, 0.08),
            (0.56, 0.08),
            (0.6, 0.14),
            (0.66, 0.12),
            (0.72, 0.18),
            (0.74, 0.92),
        ]),
        "Boots" => outline(&[
            (0.32, 0.08),
            (0.62, 0.08),
            (0.62, 0.58),
            (0.84, 0.7),
            (0.88, 0.9),
            (0.26, 0.9),
            (0.26, 0.6),
        ]),
        "Belt" => {
            outline(&[(0.02, 0.32), (0.98, 0.32), (0.98, 0.68), (0.02, 0.68)]);
            let buckle = Rect::from_center_size(at(0.5, 0.5), vec2(b.height() * 0.55, b.height() * 0.6));
            p.rect(buckle, CornerRadius::same(2), wash, stroke, StrokeKind::Middle);
        }
        "Ring" | "Ring2" | "Ring3" => {
            p.circle(at(0.5, 0.58), b.width() * 0.3, wash, stroke);
            p.add(Shape::convex_polygon(
                poly(&[(0.5, 0.12), (0.62, 0.24), (0.5, 0.34), (0.38, 0.24)]),
                color.gamma_multiply(if filled { 0.5 } else { 0.25 }),
                stroke,
            ));
        }
        "Amulet" => {
            p.add(Shape::line(poly(&[(0.18, 0.08), (0.5, 0.56), (0.82, 0.08)]), stroke));
            p.add(Shape::convex_polygon(
                poly(&[(0.5, 0.5), (0.66, 0.68), (0.5, 0.92), (0.34, 0.68)]),
                color.gamma_multiply(if filled { 0.35 } else { 0.15 }),
                stroke,
            ));
        }
        "Weapon" | "Weapon2" => {
            // Blade, guard, grip, pommel.
            outline(&[(0.5, 0.02), (0.62, 0.12), (0.62, 0.66), (0.38, 0.66), (0.38, 0.12)]);
            p.add(Shape::closed_line(
                poly(&[(0.08, 0.66), (0.92, 0.66), (0.92, 0.71), (0.08, 0.71)]),
                stroke,
            ));
            p.line_segment([at(0.5, 0.71), at(0.5, 0.9)], Stroke::new(width * 2.2, color));
            p.circle(at(0.5, 0.94), b.width() * 0.09, wash, stroke);
        }
        "Offhand" | "Offhand2" => {
            let pts = poly(&[
                (0.08, 0.1),
                (0.5, 0.04),
                (0.92, 0.1),
                (0.9, 0.56),
                (0.5, 0.96),
                (0.1, 0.56),
            ]);
            p.add(Shape::convex_polygon(pts, wash, stroke));
            p.add(Shape::line(
                poly(&[(0.5, 0.16), (0.5, 0.8)]),
                Stroke::new(width * 0.8, color.gamma_multiply(0.6)),
            ));
        }
        "Flask" => {
            p.add(Shape::closed_line(
                poly(&[(0.36, 0.04), (0.64, 0.04), (0.64, 0.12), (0.36, 0.12)]),
                stroke,
            ));
            outline(&[
                (0.4, 0.12),
                (0.6, 0.12),
                (0.6, 0.34),
                (0.86, 0.52),
                (0.86, 0.92),
                (0.14, 0.92),
                (0.14, 0.52),
                (0.4, 0.34),
            ]);
            p.line_segment(
                [at(0.18, 0.62), at(0.82, 0.62)],
                Stroke::new(width * 0.8, color.gamma_multiply(0.6)),
            );
        }
        "Charm" => {
            let c = at(0.5, 0.52);
            let rad = b.width() * 0.34;
            let pts: Vec<Pos2> = (0..6)
                .map(|i| {
                    let a = std::f32::consts::FRAC_PI_3 * i as f32 - std::f32::consts::FRAC_PI_2;
                    c + vec2(a.cos(), a.sin()) * rad
                })
                .collect();
            p.add(Shape::convex_polygon(pts, wash, stroke));
            p.line_segment([at(0.5, 0.05), at(0.5, 0.18)], stroke);
            p.circle_stroke(c, rad * 0.4, Stroke::new(width * 0.8, color.gamma_multiply(0.7)));
        }
        _ => {
            // Jewel: a cut gem.
            let pts = poly(&[(0.5, 0.1), (0.86, 0.38), (0.72, 0.88), (0.28, 0.88), (0.14, 0.38)]);
            p.add(Shape::convex_polygon(pts, wash, stroke));
            p.add(Shape::line(
                poly(&[(0.14, 0.38), (0.86, 0.38)]),
                Stroke::new(width * 0.7, color.gamma_multiply(0.6)),
            ));
        }
    }
}

/// Fills a (possibly non-convex, star-shaped from its centroid) outline.
fn fill_fan(p: &Painter, pts: &[Pos2], color: Color32) {
    if pts.len() < 3 || color.a() == 0 {
        return;
    }
    let c = pts.iter().fold(vec2(0.0, 0.0), |a, p| a + p.to_vec2()) / pts.len() as f32;
    let mut m = egui::Mesh::default();
    m.colored_vertex(c.to_pos2(), color);
    for p in pts {
        m.colored_vertex(*p, color);
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::Mesh(m.into()));
}
