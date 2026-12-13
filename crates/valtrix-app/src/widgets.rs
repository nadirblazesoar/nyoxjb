// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Reusable widgets for the Valtrix look: quiet surfaces, neon only where the eye
//! should go (primary action, estimate, selection), short eased transitions.

use egui::text::{LayoutJob, TextFormat};
use egui::{
    Align2, Color32, CornerRadius, Frame, Id, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    pos2, vec2,
};
use valtrix_pricecheck::currency::{Currency, Rates, format_amount};

use crate::theme::*;

/// Semibold text helper.
pub fn sb(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(semibold(size))
}

/// Hover animation 0..1 for a response (eased by egui).
fn hover_t(ui: &Ui, resp: &Response) -> f32 {
    anim(ui.ctx(), resp.id.with("hover"), resp.hovered(), 0.14)
}

// ---------------------------------------------------------------------------
// Surfaces
// ---------------------------------------------------------------------------

/// Raised surface used for grouped content.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(skin().bg2)
        .stroke(Stroke::new(1.0, skin().border_soft))
        .corner_radius(CornerRadius::same(R_LG))
        .inner_margin(Margin::same(16))
        .show(ui, add)
        .inner
}

/// Featured surface: soft glow in `accent` behind a card with a neon hairline on top.
pub fn hero_card<R>(ui: &mut Ui, accent: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let glow_idx = ui.painter().add(egui::Shape::Noop);
    let out = Frame::new()
        .fill(skin().bg2)
        .stroke(Stroke::new(1.0, skin().border))
        .corner_radius(CornerRadius::same(R_LG))
        .inner_margin(Margin::same(16))
        .show(ui, add);
    let r = out.response.rect;
    let shadow = egui::epaint::Shadow {
        offset: [0, 6],
        blur: 28,
        spread: 0,
        color: accent.gamma_multiply(0.10),
    };
    // Calm themes keep this soft glow; only the compact overlay drops it.
    if !compact_flat() {
        ui.painter().set(glow_idx, shadow.as_shape(r, CornerRadius::same(R_LG)));
    }
    // Neon strip on the top edge: tapers out before the rounded corners, glows inward.
    let line = Rect::from_min_max(
        pos2(r.left() + 14.0, r.top() - 0.5),
        pos2(r.right() - 14.0, r.top() + 1.0),
    );
    light_bar(ui.painter(), line, crate::theme::accent(), accent2(), 0.0, 10.0, 1.0);
    out.inner
}

/// Tinted callout (demo notice, warnings) with an accent bar on the left.
pub fn banner(ui: &mut Ui, accent: Color32, title: &str, text: &str) {
    let resp = Frame::new()
        .fill(accent.gamma_multiply(0.07))
        .stroke(Stroke::new(1.0, accent.gamma_multiply(0.22)))
        .corner_radius(CornerRadius::same(control_radius()))
        .inner_margin(Margin {
            left: 18,
            right: 12,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(sb(title, 13.0).color(accent));
            ui.label(RichText::new(text).color(skin().text_dim).size(12.5));
        })
        .response;
    let r = resp.rect;
    let bar = Rect::from_min_size(pos2(r.left() + 7.0, r.top() + 10.0), vec2(2.5, r.height() - 20.0));
    ui.painter().rect_filled(bar, CornerRadius::same(2), accent);
}

/// Compact rounded label.
pub fn chip(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) -> Response {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(R_SM))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| ui.label(RichText::new(text).color(fg).size(11.0)))
        .response
}

/// Pill with a glowing status dot (confidence, hotkey state).
pub fn status_pill(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), semibold(12.0), color);
    let size = vec2(galley.size().x + 30.0, 22.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(11),
        color.gamma_multiply(0.10),
        Stroke::new(1.0, color.gamma_multiply(0.35)),
        StrokeKind::Inside,
    );
    let dot = pos2(rect.left() + 12.0, rect.center().y);
    p.circle_filled(dot, 6.0, color.gamma_multiply(0.18));
    p.circle_filled(dot, 3.0, color);
    p.galley(
        pos2(rect.left() + 21.0, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    resp
}

/// Keyboard key cap, e.g. `Alt+E`.
pub fn kbd(ui: &mut Ui, text: &str) -> Response {
    Frame::new()
        .fill(skin().bg0)
        .stroke(Stroke::new(1.0, skin().border))
        .corner_radius(CornerRadius::same(R_SM))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| ui.label(RichText::new(text).monospace().color(accent_hi())))
        .response
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// Painted button: `primary` = neon gradient + glow, otherwise a quiet outline.
fn button_impl(ui: &mut Ui, icon: Option<Icon>, text: &str, primary: bool) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), semibold(13.0), skin().text);
    // Without a text the icon is alone in the middle, and bigger.
    let icon_px = if text.is_empty() { 16.0 } else { 12.0 };
    let icon_w = match icon {
        Some(_) if text.is_empty() => icon_px,
        Some(_) => 18.0,
        None => 0.0,
    };
    let size = vec2(galley.size().x + icon_w + 28.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    let h = if enabled { hover_t(ui, &resp) } else { 0.0 };
    let p = ui.painter();
    let radius = CornerRadius::same(control_radius());
    let fg = if primary {
        skin().bg0
    } else {
        lerp_color(skin().text, accent_hi(), h)
    };
    if primary {
        glow(p, rect, R_MD, accent(), 0.35 + 0.65 * h);
        gradient_rect(p, rect, radius, 0.88 + 0.12 * h);
        if resp.is_pointer_button_down_on() {
            p.rect_filled(rect, radius, Color32::from_black_alpha(40));
        }
    } else {
        p.rect(
            rect,
            radius,
            lerp_color(skin().bg3, skin().bg4, h),
            Stroke::new(1.0, lerp_color(skin().border, accent().gamma_multiply(0.6), h)),
            StrokeKind::Inside,
        );
    }
    let mut x = rect.left() + 14.0;
    if let Some(icon) = icon {
        paint_icon(
            p,
            Rect::from_center_size(pos2(x + icon_px / 2.0, rect.center().y), vec2(icon_px, icon_px)),
            icon,
            fg,
        );
        x += icon_w;
    }
    p.galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg);
    resp
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    button_impl(ui, None, text, true)
}

pub fn ghost_button(ui: &mut Ui, text: &str) -> Response {
    button_impl(ui, None, text, false)
}

/// Button with a leading painted icon.
pub fn icon_text_button(ui: &mut Ui, icon: Icon, text: &str, primary: bool) -> Response {
    button_impl(ui, Some(icon), text, primary)
}

/// Square icon button without frame.
pub fn icon_button(ui: &mut Ui, icon: Icon, active: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
    let h = hover_t(ui, &resp);
    let color = if active {
        accent()
    } else {
        lerp_color(skin().text_faint, skin().text, h)
    };
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
    }
    if active {
        glow(p, rect.shrink(6.0), 6, accent(), 0.5);
    }
    paint_icon(p, rect.shrink(7.0), icon, color);
    resp
}

/// Segmented control: one pill with options, the selected one lifted and lit.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> Response {
    let font = regular(12.5);
    let pad = 12.0;
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, l)| {
            ui.painter()
                .layout_no_wrap((*l).to_owned(), font.clone(), skin().text)
                .size()
                .x
                + pad * 2.0
        })
        .collect();
    let total = widths.iter().sum::<f32>() + 6.0;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(total, 30.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(R_MD),
        skin().bg0,
        Stroke::new(1.0, skin().border_soft),
        StrokeKind::Inside,
    );
    let mut x = rect.left() + 3.0;
    for ((v, label), w) in options.iter().zip(widths) {
        let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(w, rect.height() - 6.0));
        let id = resp.id.with(label);
        let item = ui.interact(r, id, Sense::click());
        let selected = *value == *v;
        let t = anim(ui.ctx(), id.with("sel"), selected, 0.16);
        let h = hover_t(ui, &item);
        let p = ui.painter();
        if t > 0.0 {
            p.rect_filled(r, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(t));
        }
        let color = lerp_color(lerp_color(skin().text_dim, skin().text, h), accent_hi(), t);
        p.text(r.center(), Align2::CENTER_CENTER, *label, font.clone(), color);
        if item.clicked() && !selected {
            *value = *v;
            resp.mark_changed();
        }
        x += w;
    }
    resp
}

/// Switch with a label on the right.
pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), regular(13.5), skin().text);
    let size = vec2(34.0 + 10.0 + galley.size().x, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = anim(ui.ctx(), resp.id, *on, 0.16);
    let h = hover_t(ui, &resp);
    let enabled = ui.is_enabled();
    let p = ui.painter();
    let track = Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), vec2(34.0, 18.0));
    p.rect_filled(track, CornerRadius::same(9), lerp_color(skin().bg4, skin().border, h));
    if t > 0.0 {
        if enabled {
            glow(p, track, 9, accent(), 0.35 * t);
        }
        gradient_rect(p, track, 9, t * if enabled { 1.0 } else { 0.4 });
    }
    let knob_x = track.left() + 9.0 + t * 16.0;
    p.circle_filled(
        pos2(knob_x, track.center().y),
        6.5,
        lerp_color(skin().text_dim, Color32::WHITE, t),
    );
    let fg = if enabled { skin().text } else { skin().text_faint };
    p.galley(
        pos2(track.right() + 10.0, rect.center().y - galley.size().y / 2.0),
        galley,
        fg,
    );
    resp
}

// ---------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------

/// Vector icons (no icon font: everything is painted, so it scales cleanly).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Coin,
    Shield,
    Hammer,
    Gear,
    Doc,
    Info,
    Pin,
    Close,
    Refresh,
    External,
    Chart,
    /// Dashboard: four tiles, one of them lit.
    Grid,
    /// Expedition: a compass.
    Compass,
}

pub fn paint_icon(p: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) / 2.0;
    let st = Stroke::new(1.5, color);
    let pt = |x: f32, y: f32| pos2(c.x + x * s, c.y + y * s);
    match icon {
        Icon::Grid => {
            let r = s * 0.36;
            for (i, (x, y)) in [(-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45)]
                .into_iter()
                .enumerate()
            {
                let cell = Rect::from_center_size(pt(x, y), vec2(r * 2.0, r * 2.0));
                if i == 0 {
                    p.rect_filled(cell, CornerRadius::same(2), color);
                } else {
                    p.rect_stroke(cell, CornerRadius::same(2), st, StrokeKind::Middle);
                }
            }
        }
        Icon::Compass => {
            p.circle_stroke(c, s * 0.9, st);
            p.add(egui::Shape::convex_polygon(
                vec![pt(0.5, -0.5), pt(0.16, 0.16), pt(-0.5, 0.5), pt(-0.16, -0.16)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Chart => {
            // Rising line over a baseline.
            p.line_segment([pt(-0.85, 0.8), pt(0.85, 0.8)], st);
            p.add(egui::Shape::line(
                vec![pt(-0.75, 0.35), pt(-0.25, -0.1), pt(0.1, 0.2), pt(0.75, -0.6)],
                st,
            ));
            p.circle_filled(pt(0.75, -0.6), 1.6, color);
        }
        Icon::Coin => {
            p.circle_stroke(c, s * 0.82, st);
            p.add(egui::Shape::closed_line(
                vec![pt(0.0, -0.4), pt(0.32, 0.0), pt(0.0, 0.4), pt(-0.32, 0.0)],
                st,
            ));
        }
        Icon::Shield => {
            let pts = vec![
                pt(0.0, -0.85),
                pt(0.75, -0.55),
                pt(0.65, 0.25),
                pt(0.0, 0.9),
                pt(-0.65, 0.25),
                pt(-0.75, -0.55),
            ];
            p.add(egui::Shape::closed_line(pts, st));
        }
        Icon::Hammer => {
            p.line_segment([pt(-0.55, 0.75), pt(0.25, -0.05)], Stroke::new(1.8, color));
            p.add(egui::Shape::closed_line(
                vec![pt(-0.05, -0.55), pt(0.35, -0.85), pt(0.85, -0.35), pt(0.55, 0.05)],
                st,
            ));
        }
        Icon::Gear => {
            p.circle_stroke(c, s * 0.45, st);
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * i as f32;
                p.line_segment(
                    [pt(0.6 * a.cos(), 0.6 * a.sin()), pt(0.88 * a.cos(), 0.88 * a.sin())],
                    Stroke::new(2.0, color),
                );
            }
        }
        Icon::Doc => {
            p.rect_stroke(
                Rect::from_min_max(pt(-0.6, -0.8), pt(0.6, 0.8)),
                CornerRadius::same(2),
                st,
                StrokeKind::Middle,
            );
            for y in [-0.35, 0.0, 0.35] {
                p.line_segment([pt(-0.3, y), pt(0.3, y)], Stroke::new(1.1, color));
            }
        }
        Icon::Info => {
            p.circle_stroke(c, s * 0.82, st);
            p.circle_filled(pt(0.0, -0.38), 1.3, color);
            p.line_segment([pt(0.0, -0.1), pt(0.0, 0.45)], Stroke::new(1.6, color));
        }
        Icon::Pin => {
            p.circle_stroke(pt(0.0, -0.35), s * 0.38, st);
            p.line_segment([pt(0.0, 0.03), pt(0.0, 0.9)], Stroke::new(1.6, color));
        }
        Icon::Close => {
            p.line_segment([pt(-0.5, -0.5), pt(0.5, 0.5)], Stroke::new(1.6, color));
            p.line_segment([pt(-0.5, 0.5), pt(0.5, -0.5)], Stroke::new(1.6, color));
        }
        Icon::Refresh => {
            let pts: Vec<_> = (0..=20)
                .map(|i| {
                    let a = -0.3 + 4.9 * i as f32 / 20.0;
                    pt(0.65 * a.cos(), 0.65 * a.sin())
                })
                .collect();
            let end = *pts.last().unwrap_or(&c);
            p.add(egui::Shape::line(pts, st));
            p.add(egui::Shape::convex_polygon(
                vec![
                    end,
                    pos2(end.x + s * 0.45, end.y - s * 0.05),
                    pos2(end.x + s * 0.1, end.y + s * 0.4),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::External => {
            p.line_segment([pt(-0.5, 0.5), pt(0.6, -0.6)], st);
            p.line_segment([pt(0.0, -0.6), pt(0.6, -0.6)], st);
            p.line_segment([pt(0.6, -0.6), pt(0.6, 0.0)], st);
        }
    }
}

/// Chevron rotated by `openness` (0 = pointing right, 1 = pointing down).
fn paint_chevron(p: &egui::Painter, center: egui::Pos2, size: f32, openness: f32, color: Color32) {
    let a = openness * std::f32::consts::FRAC_PI_2;
    let (sn, cs) = a.sin_cos();
    let rot = |x: f32, y: f32| pos2(center.x + (x * cs - y * sn) * size, center.y + (x * sn + y * cs) * size);
    p.add(egui::Shape::line(
        vec![rot(-0.25, -0.5), rot(0.3, 0.0), rot(-0.25, 0.5)],
        Stroke::new(1.6, color),
    ));
}

/// Currency icon: the game's own art when loaded (see `assets/currency`), otherwise
/// a painted stand-in in the currency's colour.
pub fn currency_icon(p: &egui::Painter, rect: Rect, cur: Currency) {
    if let Some(tex) = currency_texture(cur) {
        // Game icons have transparent padding: draw slightly larger than the slot.
        let r = rect.expand(rect.width() * 0.12);
        p.image(
            tex,
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }
    let c = rect.center();
    let r = rect.width().min(rect.height()) / 2.0;
    let col = currency_color(cur);
    p.circle_filled(c, r, col.gamma_multiply(0.16));
    p.circle_stroke(c, r - 0.6, Stroke::new(1.2, col.gamma_multiply(0.85)));
    let pt = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let diamond = |w: f32, h: f32| vec![pt(0.0, -h), pt(w, 0.0), pt(0.0, h), pt(-w, 0.0)];
    match cur {
        Currency::Exalted => {
            p.add(egui::Shape::convex_polygon(diamond(0.24, 0.58), col, Stroke::NONE));
        }
        Currency::Divine => {
            // Four-point star as two crossing diamonds.
            p.add(egui::Shape::convex_polygon(diamond(0.17, 0.62), col, Stroke::NONE));
            p.add(egui::Shape::convex_polygon(diamond(0.62, 0.17), col, Stroke::NONE));
        }
        Currency::Chaos => {
            let pts: Vec<_> = (0..=24)
                .map(|i| {
                    let t = i as f32 / 24.0;
                    let a = t * std::f32::consts::TAU * 1.15;
                    let rr = 0.12 + 0.45 * t;
                    pt(rr * a.cos(), rr * a.sin())
                })
                .collect();
            p.add(egui::Shape::line(pts, Stroke::new(1.4, col)));
        }
        _ => {
            p.circle_filled(c, r * 0.3, col);
        }
    }
}

// ---------------------------------------------------------------------------
// Text & numbers
// ---------------------------------------------------------------------------

/// Small uppercase caption with tracking.
pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(
        sb(text.to_uppercase(), 11.0)
            .color(skin().text_faint)
            .extra_letter_spacing(1.0),
    );
}

/// Formats an exalted value in the most readable currency.
pub fn price_parts(rates: &Rates, ex: f64, forced: Option<Currency>) -> (String, Currency) {
    match forced {
        Some(c) => (format_amount(rates.from_exalted(ex, c)), c),
        None => {
            let p = rates.display(ex);
            (format_amount(p.amount), p.currency)
        }
    }
}

/// Amount, the currency's game icon and optionally its name in dim text
/// (`3500 [icon] Divine Orb`). The name is always available on hover.
pub fn money(ui: &mut Ui, amount: &str, cur: Currency, size: f32, color: Color32, name: Option<&str>) -> Response {
    let font = if size >= 16.0 { semibold(size) } else { regular(size) };
    let galley = ui.painter().layout_no_wrap(amount.to_owned(), font, color);
    let icon = (size * 0.9).clamp(16.0, 34.0);
    let label = name.map(|n| {
        ui.painter()
            .layout_no_wrap(n.to_owned(), regular((size * 0.42).clamp(11.0, 15.0)), skin().text_dim)
    });
    let label_w = label.as_ref().map_or(0.0, |g| g.size().x + 6.0);
    let gap = (size * 0.15).max(4.0);
    let size_v = vec2(galley.size().x + gap + icon + label_w, galley.size().y.max(icon));
    let (rect, resp) = ui.allocate_exact_size(size_v, Sense::hover());
    let p = ui.painter();
    let gw = galley.size().x;
    p.galley(
        pos2(rect.left(), rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    let ir = Rect::from_center_size(
        pos2(rect.left() + gw + gap + icon / 2.0, rect.center().y),
        vec2(icon, icon),
    );
    currency_icon(p, ir, cur);
    if let Some(g) = label {
        p.galley(
            pos2(ir.right() + 6.0, rect.center().y - g.size().y / 2.0),
            g,
            skin().text_dim,
        );
    }
    resp
}

/// Single-widget "label value" text (wraps as a unit inside wrapping layouts).
pub fn label_value(ui: &mut Ui, label: &str, value: &str) -> Response {
    let font = regular(12.0);
    let mut job = LayoutJob::default();
    if !label.is_empty() {
        job.append(label, 0.0, TextFormat::simple(font.clone(), skin().text_faint));
        job.append(" ", 0.0, TextFormat::simple(font, skin().text_faint));
    }
    job.append(value, 0.0, TextFormat::simple(semibold(12.0), skin().text));
    ui.add(egui::Label::new(job).extend())
}

// ---------------------------------------------------------------------------
// Data viz
// ---------------------------------------------------------------------------

/// Estimate range: glowing band, median tick, bright marker for the estimate.
pub fn range_bar(ui: &mut Ui, low: f64, mid: f64, high: f64, median: Option<f64>, accent: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
    let cy = rect.center().y;
    let track = Rect::from_min_max(pos2(rect.left(), cy - 1.5), pos2(rect.right(), cy + 1.5));

    let span = (high - low).max(mid.abs() * 0.05).max(1e-9);
    let lo_d = (low - span * 0.35).min(median.unwrap_or(low));
    let hi_d = (high + span * 0.35).max(median.unwrap_or(high));
    let x = |v: f64| -> f32 {
        let t = ((v - lo_d) / (hi_d - lo_d)).clamp(0.0, 1.0) as f32;
        rect.left() + t * rect.width()
    };
    // The band grows out of the estimate when a new result arrives.
    let grow = grow_in(ui, ui.make_persistent_id(("range-grow", mid.to_bits())), 0.35);
    let p = ui.painter();
    p.rect_filled(track, CornerRadius::same(2), skin().bg4);
    let mx = x(mid);
    let (bl, br) = (mx + (x(low) - mx) * grow, mx + (x(high) - mx) * grow);
    let band = Rect::from_min_max(pos2(bl, cy - 3.0), pos2(br, cy + 3.0));
    glow(p, band, 3, accent, 0.7);
    p.rect_filled(band, CornerRadius::same(3), accent.gamma_multiply(0.75));
    if let Some(m) = median {
        let x = x(m);
        p.line_segment(
            [pos2(x, rect.top() + 2.0), pos2(x, rect.bottom() - 2.0)],
            Stroke::new(1.5, skin().text_dim),
        );
    }
    let c = pos2(mx, cy);
    p.circle_filled(c, 9.0, accent.gamma_multiply(0.18));
    p.circle_filled(c, 5.5, Color32::WHITE);
    p.circle_stroke(c, 5.5, Stroke::new(2.0, accent));
}

/// 0 → 1 over `secs` the first time `id` is seen (entrance animations).
pub fn grow_in(ui: &Ui, id: Id, secs: f32) -> f32 {
    let ctx = ui.ctx();
    let seen = ctx.data(|d| d.get_temp::<bool>(id).is_some());
    if !seen {
        ctx.data_mut(|d| d.insert_temp(id, true));
        ctx.animate_value_with_time(id, 0.0, secs);
    }
    egui::emath::easing::cubic_out(ctx.animate_value_with_time(id, 1.0, secs))
}

/// Score colour on the shared similarity scale.
pub fn score_color(score: f32) -> Color32 {
    if score >= 0.8 {
        OK
    } else if score >= 0.6 {
        WARN
    } else if score >= 0.4 {
        ORANGE
    } else {
        NEUTRAL
    }
}

/// Tiny roll-quality meter (where the roll sits inside its tier range).
pub fn roll_meter(ui: &mut Ui, quality: f64) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(26.0, 6.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(3), skin().bg4);
    let q = quality.clamp(0.0, 1.0) as f32;
    let mut fill = rect;
    fill.set_width((rect.width() * q).max(4.0));
    gradient_rect(p, fill, 3, 0.35 + 0.65 * q);
    resp
}

/// Collapsible section with an animated chevron and body. Returns the body result.
/// Opens (or closes) a [`section`] from outside, e.g. when new content arrives.
pub fn set_section_open(ui: &Ui, id: &str, open: bool) {
    let id = ui.make_persistent_id(id);
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open);
    state.set_open(open);
    state.store(ui.ctx());
}

pub fn section<R>(
    ui: &mut Ui,
    id: &str,
    title: &str,
    badge: Option<String>,
    default_open: bool,
    body: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let id = ui.make_persistent_id(id);
    let default_open = default_open || crate::devshot::expand_all();
    let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, default_open);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    if resp.clicked() {
        state.toggle(ui);
    }
    let openness = state.openness(ui.ctx());
    let h = hover_t(ui, &resp);
    let p = ui.painter();
    p.line_segment(
        [pos2(rect.left(), rect.top()), pos2(rect.right(), rect.top())],
        Stroke::new(1.0, skin().border_soft),
    );
    if h > 0.0 {
        p.rect_filled(
            rect.shrink2(vec2(0.0, 2.0)),
            CornerRadius::same(R_SM),
            skin().bg3.gamma_multiply(h * 0.8),
        );
    }
    paint_chevron(
        p,
        pos2(rect.left() + 10.0, rect.center().y),
        9.0,
        openness,
        lerp_color(skin().text_dim, accent(), openness.max(h)),
    );
    p.text(
        pos2(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        semibold(13.0),
        lerp_color(skin().text, accent_hi(), h),
    );
    if let Some(b) = badge {
        p.text(
            pos2(rect.right() - 8.0, rect.center().y),
            Align2::RIGHT_CENTER,
            b,
            regular(12.0),
            skin().text_faint,
        );
    }
    state.store(ui.ctx());
    state.show_body_unindented(ui, body).map(|r| r.inner)
}

/// Shimmering placeholder while a result loads.
pub fn skeleton(ui: &mut Ui, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg3);
    let t = (ui.input(|i| i.time) as f32 * 0.9).fract();
    let w = rect.width() * 0.35;
    let x = rect.left() - w + t * (rect.width() + w);
    let shine = Rect::from_min_max(
        pos2(x.max(rect.left()), rect.top()),
        pos2((x + w).min(rect.right()), rect.bottom()),
    );
    if shine.width() > 0.0 {
        p.rect_filled(shine, CornerRadius::same(R_SM), skin().bg4.gamma_multiply(0.9));
    }
    ui.ctx().request_repaint();
}

// ---------------------------------------------------------------------------
// Smooth popups
// ---------------------------------------------------------------------------

/// Tooltip attached to a row / widget instead of the cursor: it appears after a short
/// hover (so sweeping over a list does not flash tooltips), fades and settles in below
/// the widget — or above it when there is no room — and fades out when left.
pub fn smooth_tooltip(ui: &Ui, resp: &Response, max_width: f32, add: impl FnOnce(&mut Ui)) {
    const DELAY: f64 = 0.08;
    let ctx = ui.ctx();
    let id = resp.id.with("smooth-tip");
    let since_id = id.with("since");
    let hovering = resp.hovered() && !resp.is_pointer_button_down_on();
    let now = ctx.input(|i| i.time);
    let since = if hovering {
        let s = ctx.data(|d| d.get_temp::<f64>(since_id)).unwrap_or(now);
        ctx.data_mut(|d| d.insert_temp(since_id, s));
        Some(s)
    } else {
        ctx.data_mut(|d| d.remove::<f64>(since_id));
        None
    };
    let show = since.is_some_and(|s| now - s >= DELAY);
    if let Some(s) = since.filter(|_| !show) {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64((DELAY - (now - s)).max(0.0)));
    }
    // Gentle ease-out with no first-frame pop (quadratic), long enough to read as a glide.
    let t = ctx.animate_bool_with_time_and_easing(id, show, 0.12, egui::emath::easing::quadratic_out);

    // The popup's size is unknown until it has been laid out once. Lay it out invisibly
    // while the hover delay runs so the first visible frame is already in its final place.
    let area_id = id.with("area");
    let side_id = id.with("side");
    let last = ctx.memory(|m| m.area_rect(area_id));
    let measuring = since.is_some() && last.is_none();
    if t <= 0.001 && !measuring {
        ctx.data_mut(|d| d.remove::<bool>(side_id));
        return;
    }

    // Anchor: under the widget, shifted right a little; above when it would not fit.
    // The side is decided once per appearance so the popup never flips mid-fade.
    let screen = ctx.content_rect();
    let rect = resp.rect;
    let below = match ctx.data(|d| d.get_temp::<bool>(side_id)) {
        Some(b) => b,
        None => {
            let h = last.map_or(160.0, |r| r.height());
            let b = rect.bottom() + 6.0 + h <= screen.bottom() - 4.0;
            if last.is_some() {
                ctx.data_mut(|d| d.insert_temp(side_id, b));
            }
            b
        }
    };
    if measuring {
        ctx.request_repaint();
    }
    let slide = 8.0 * (1.0 - t);
    let (pos, pivot) = if below {
        (pos2(rect.left() + 28.0, rect.bottom() + 4.0 + slide), Align2::LEFT_TOP)
    } else {
        (pos2(rect.left() + 28.0, rect.top() - 4.0 - slide), Align2::LEFT_BOTTOM)
    };
    egui::Area::new(area_id)
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .pivot(pivot)
        .interactable(false)
        .fade_in(false)
        .constrain(true)
        .show(ctx, |ui| {
            ui.multiply_opacity(t);
            Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(max_width);
                add(ui);
            });
        });
}

/// Drop-down select with an eased open / close (fade + short slide) and a rotating
/// chevron. Replaces `egui::ComboBox`, whose popup appears and vanishes instantly.
pub fn dropdown<T: PartialEq + Clone>(
    ui: &mut Ui,
    id_salt: &str,
    width: f32,
    value: &mut T,
    options: &[(T, String)],
) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let ctx = ui.ctx().clone();
    let mut open = ctx.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let height = ui.spacing().interact_size.y;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if resp.clicked() {
        open = !open;
    }
    let t = anim(&ctx, id.with("t"), open, 0.16);
    let h = hover_t(ui, &resp);

    // Button.
    let selected = options
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, l)| l.as_str())
        .unwrap_or("—");
    {
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(control_radius()),
            lerp_color(skin().bg3, skin().bg4, h),
            Stroke::new(
                1.0,
                lerp_color(skin().border_soft, accent().gamma_multiply(0.6), (h * 0.6).max(t)),
            ),
            StrokeKind::Inside,
        );
        let mut job = LayoutJob::single_section(
            selected.to_owned(),
            TextFormat {
                font_id: regular(13.0),
                color: skin().text,
                ..Default::default()
            },
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(width - 34.0);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        p.galley(
            pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0),
            g,
            skin().text,
        );
        paint_chevron(
            p,
            pos2(rect.right() - 13.0, rect.center().y),
            7.0,
            1.0 + 2.0 * t,
            lerp_color(skin().text_dim, accent_hi(), t.max(h * 0.5)),
        );
    }

    // Popup list (kept while fading out).
    let mut changed = false;
    if t > 0.001 {
        let area = egui::Area::new(id.with("popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.left_bottom() + vec2(0.0, 4.0 - 6.0 * (1.0 - t)))
            .fade_in(false)
            .constrain(true)
            .interactable(open)
            .show(&ctx, |ui| {
                ui.multiply_opacity(t);
                Frame::new()
                    .fill(skin().bg2)
                    .stroke(Stroke::new(1.0, skin().border))
                    .corner_radius(CornerRadius::same(control_radius()))
                    .inner_margin(Margin::same(4))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 22,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(150),
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let w = (width - 8.0).max(ui.available_width().min(width * 1.6));
                        for (i, (v, label)) in options.iter().enumerate() {
                            let (r, ir) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
                            let hh = anim(ui.ctx(), ir.id.with(("h", i)), ir.hovered(), 0.1);
                            let sel = v == value;
                            let p = ui.painter();
                            if hh > 0.0 {
                                p.rect_filled(r, CornerRadius::same(R_SM), skin().bg4.gamma_multiply(hh));
                            }
                            if sel {
                                let bar = Rect::from_min_size(pos2(r.left() + 2.0, r.top() + 7.0), vec2(2.0, 12.0));
                                gradient_rect(p, bar, 1, 1.0);
                            }
                            p.text(
                                pos2(r.left() + 12.0, r.center().y),
                                Align2::LEFT_CENTER,
                                label,
                                regular(13.0),
                                if sel {
                                    accent_hi()
                                } else {
                                    lerp_color(skin().text_dim, skin().text, hh)
                                },
                            );
                            if open && ir.clicked() {
                                if !sel {
                                    *value = v.clone();
                                    changed = true;
                                }
                                open = false;
                            }
                        }
                    });
            });
        if open {
            let pressed_at = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
            if let Some(p) = pressed_at
                && !rect.contains(p)
                && !area.response.rect.contains(p)
            {
                open = false;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                open = false;
            }
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, open));
    if changed {
        resp.mark_changed();
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Right-click menu of a text field with "Paste" in it. The text arrives as an ordinary
/// paste on the next frame, so the field reports `changed()` just like after Ctrl+V.
pub fn paste_menu(field: &egui::Response, label: &str) {
    field.context_menu(|ui| {
        if ui.button(label).clicked() {
            field.request_focus();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ui.close();
        }
    });
}

/// Whether something was pasted during this frame.
pub fn pasted(ui: &Ui) -> bool {
    ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))
}

/// Button for a place without a text field: returns the trimmed clipboard text when
/// clicked (the clipboard is read only on that click). Text fields have [`paste_menu`].
pub fn paste_button(ui: &mut Ui, label: &str) -> Option<String> {
    if ghost_button(ui, label).clicked() {
        valtrix_platform::capture::read_clipboard_text().map(|s| s.trim().to_owned())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2, ViewportCommand};

    /// Right click, "Paste", then the text the window system answers with.
    #[test]
    fn right_click_menu_pastes_into_the_field() {
        let ctx = egui::Context::default();
        let mut text = String::new();
        let mut frame = |events: Vec<Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0))),
                events,
                ..Default::default()
            };
            let out = ctx.run_ui(input, |ui| {
                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(200.0));
                paste_menu(&r, "Paste");
            });
            let label = out.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Paste" => Some(t.visual_bounding_rect().center()),
                _ => None,
            });
            let asked = out
                .viewport_output
                .values()
                .any(|v| v.commands.contains(&ViewportCommand::RequestPaste));
            out.drop_without_applying_deltas();
            (label, asked)
        };
        let click = |pos, button| {
            [true, false].map(|pressed| Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Default::default(),
            })
        };
        let field = Pos2::new(50.0, 10.0);
        frame(vec![]);
        frame(vec![Event::PointerMoved(field)]);
        for e in click(field, PointerButton::Secondary) {
            frame(vec![e]);
        }
        frame(vec![]);
        let item = frame(vec![]).0.expect("the menu is open");
        frame(vec![Event::PointerMoved(item)]);
        let mut asked = false;
        for e in click(item, PointerButton::Primary) {
            asked |= frame(vec![e]).1;
        }
        assert!(asked);
        frame(vec![Event::Paste("Name#1234".into())]);
        assert_eq!(text, "Name#1234");
    }
}
