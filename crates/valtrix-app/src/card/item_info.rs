//! Item facts under the header: weapon DPS / defences as compact tiles,
//! requirements, sockets and reference links (wiki, database).

use egui::{Align2, Color32, CornerRadius, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_poe_data::trade_data::Lang;
use valtrix_poe_data::{ItemData, Rarity};

use crate::i18n::{Tr, fmt1};
use crate::theme::*;
use crate::widgets::*;

struct Tile {
    label: &'static str,
    value: String,
    sub: Option<String>,
    highlight: bool,
}

pub fn show(ui: &mut Ui, t: &Tr, item: &ItemData) {
    let mut tiles = Vec::new();
    if let Some(w) = item.weapon_stats() {
        tiles.push(Tile {
            label: t.item_dps,
            value: num(w.total_dps()),
            sub: None,
            highlight: true,
        });
        if w.physical_dps > 0.0 {
            let sub = w.physical_dps_q20.map(|q| fmt1(t.item_q20_fmt, num(q)));
            tiles.push(Tile {
                label: t.item_phys,
                value: num(w.physical_dps),
                sub,
                highlight: false,
            });
        }
        if w.elemental_dps > 0.0 {
            tiles.push(Tile {
                label: t.item_elem,
                value: num(w.elemental_dps),
                sub: None,
                highlight: false,
            });
        }
        if w.chaos_dps > 0.0 {
            tiles.push(Tile {
                label: t.item_chaos,
                value: num(w.chaos_dps),
                sub: None,
                highlight: false,
            });
        }
        if let Some(aps) = w.aps {
            tiles.push(Tile {
                label: t.item_aps,
                value: format!("{aps:.2}"),
                sub: None,
                highlight: false,
            });
        }
        if let Some(c) = w.crit {
            tiles.push(Tile {
                label: t.item_crit,
                value: format!("{c:.2}%"),
                sub: None,
                highlight: false,
            });
        }
    }
    let d = item.defence_stats();
    for (label, v, pct) in [
        (t.item_armour, d.armour, false),
        (t.item_evasion, d.evasion, false),
        (t.item_es, d.energy_shield, false),
        (t.item_block, d.block, true),
        (t.item_spirit, d.spirit, false),
    ] {
        if let Some(v) = v {
            let value = if pct { format!("{v:.0}%") } else { num(v) };
            tiles.push(Tile {
                label,
                value,
                sub: None,
                highlight: false,
            });
        }
    }

    if !tiles.is_empty() {
        ui.add_space(8.0);
        tile_grid(ui, &tiles);
    }

    // Requirements · sockets, and reference links on the right.
    let mut facts = Vec::new();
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
    if !req.is_empty() {
        facts.push(format!("{} {}", t.item_requires, req.join(", ")));
    }
    if let Some(s) = item.sockets.filter(|s| *s > 0) {
        facts.push(format!("{} {s}", t.item_sockets));
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(facts.join("  ·  ")).size(12.0).color(skin().text_faint));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (label, url) in links(item, t.data, t) {
                if link_chip(ui, label)
                    .on_hover_text(fmt1(t.link_tooltip_fmt, label))
                    .clicked()
                    && let Err(e) = open::that(&url)
                {
                    tracing::warn!("opening {url} failed: {e}");
                }
            }
        });
    });
}

fn num(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// Tiles in rows of up to five; at least three slots wide so one or two tiles
/// don't stretch across the card.
fn tile_grid(ui: &mut Ui, tiles: &[Tile]) {
    let gap = 6.0;
    let per_row = match tiles.len() {
        6 => 3,
        n if n <= 5 => n,
        _ => 4,
    };
    let slots = per_row.max(3);
    let width = ui.available_width();
    let w = (width - gap * (slots as f32 - 1.0)) / slots as f32;
    let h = if tiles.iter().any(|t| t.sub.is_some()) {
        52.0
    } else {
        44.0
    };
    for row in tiles.chunks(per_row) {
        let (rect, _) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        for (i, tile) in row.iter().enumerate() {
            let r = Rect::from_min_size(pos2(rect.left() + i as f32 * (w + gap), rect.top()), vec2(w, h));
            paint_tile(ui, r, tile);
        }
        ui.add_space(gap - ui.spacing().item_spacing.y);
    }
}

fn paint_tile(ui: &Ui, r: Rect, tile: &Tile) {
    let p = ui.painter();
    let stroke = if tile.highlight {
        accent().gamma_multiply(0.45)
    } else {
        skin().border_soft
    };
    if tile.highlight {
        glow(p, r, R_MD, accent(), 0.25);
    }
    p.rect(
        r,
        CornerRadius::same(R_MD),
        skin().bg2,
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    // Text never leaves the tile: it shrinks a little, then ends with "…".
    let p = p.with_clip_rect(r.shrink(1.0));
    let max_w = r.width() - 18.0;
    let at = |y: f32| pos2(r.left() + 10.0, r.top() + y);
    fit_text(
        &p,
        at(13.0),
        &tile.label.to_uppercase(),
        9.5,
        true,
        skin().text_faint,
        max_w,
    );
    let color = if tile.highlight { accent_hi() } else { skin().text };
    fit_text(&p, at(30.0), &tile.value, 15.0, true, color, max_w);
    if let Some(sub) = &tile.sub {
        fit_text(&p, at(44.0), sub, 10.5, false, skin().text_dim, max_w);
    }
}

/// Paints one line left-centred at `pos` within `max_w`: scales the font down to 80 %
/// if needed, then truncates with an ellipsis.
fn fit_text(p: &egui::Painter, pos: egui::Pos2, text: &str, size: f32, bold: bool, color: Color32, max_w: f32) {
    let font = |s: f32| if bold { semibold(s) } else { regular(s) };
    let width = |t: &str, s: f32| p.layout_no_wrap(t.to_owned(), font(s), color).size().x;
    let w = width(text, size);
    let size = if w > max_w {
        (size * max_w / w).max(size * 0.8)
    } else {
        size
    };
    let mut shown = text.to_owned();
    if width(&shown, size) > max_w {
        let mut chars: Vec<char> = text.chars().collect();
        while !chars.is_empty() {
            chars.pop();
            let candidate = format!("{}…", chars.iter().collect::<String>().trim_end());
            if width(&candidate, size) <= max_w {
                shown = candidate;
                break;
            }
        }
    }
    p.text(pos, Align2::LEFT_CENTER, shown, font(size), color);
}

fn link_chip(ui: &mut Ui, label: &str) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), regular(12.0), skin().text_dim);
    let size = vec2(galley.size().x + 26.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_SM),
        lerp_color(skin().bg2, skin().bg3, h),
        Stroke::new(1.0, lerp_color(skin().border_soft, accent().gamma_multiply(0.5), h)),
        StrokeKind::Inside,
    );
    let fg = lerp_color(skin().text_dim, accent_hi(), h);
    p.galley(
        pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
        galley,
        fg,
    );
    paint_icon(
        p,
        Rect::from_center_size(pos2(rect.right() - 10.0, rect.center().y), vec2(8.0, 8.0)),
        Icon::External,
        fg,
    );
    resp
}

/// Wiki and database pages for the unique (by name) or the base type.
fn links(item: &ItemData, lang: Lang, t: &Tr) -> Vec<(&'static str, String)> {
    let subject = match item.rarity {
        Some(Rarity::Unique) => item.name.as_deref().or(item.base_type.as_deref()),
        _ => item.base_type.as_deref(),
    };
    let Some(subject) = subject else {
        return Vec::new();
    };
    let page = encode_page(subject);
    let db_lang = match lang {
        Lang::En => "us",
        Lang::Ru => "ru",
        Lang::De => "de",
        Lang::Fr => "fr",
        Lang::Es => "sp",
        Lang::Pt => "pt",
    };
    vec![
        (t.link_db, format!("https://poe2db.tw/{db_lang}/{page}")),
        (t.link_wiki, format!("https://www.poe2wiki.net/wiki/{page}")),
    ]
}

/// Page name as used by wiki-style URLs: spaces become underscores, the rest is
/// percent-encoded.
fn encode_page(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b' ' => out.push('_'),
            b if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'\'' | b'(' | b')') => {
                out.push(b as char)
            }
            b => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
