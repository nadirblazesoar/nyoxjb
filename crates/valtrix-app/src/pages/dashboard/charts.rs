// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Small painted charts for the dashboard: stacked day bars, an area line chart, a
//! donut, a sparkline and mini bars. Colours come from the active theme (surfaces,
//! accent); glows only where the theme has neon on ([`glow`] checks `flat()`).
//! Nothing here animates continuously: bars grow in once, hover fades are short.

use egui::{
    Align2, Color32, CornerRadius, FontId, Id, Mesh, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, pos2, vec2,
};

use crate::theme::*;
use crate::widgets::grow_in;

/// One day column: seconds per series (bottom first).
pub struct Bar {
    pub stack: [f32; 4],
    /// Label under the column.
    pub label: String,
    /// Today: label lit, column marked.
    pub today: bool,
}

/// Stacked bars over a quiet grid. `tick` formats a y value for the axis; the
/// returned response is the hovered column's (for a tooltip).
pub fn stacked_bars(
    ui: &mut Ui,
    rect: Rect,
    bars: &[Bar],
    colors: [Color32; 4],
    step: f32,
    tick: impl Fn(f32) -> String,
    id: Id,
) -> Option<(usize, Response)> {
    if bars.is_empty() {
        return None;
    }
    let axis_w = 30.0;
    let label_h = 18.0;
    let plot = Rect::from_min_max(
        pos2(rect.left() + axis_w, rect.top() + 6.0),
        pos2(rect.right(), rect.bottom() - label_h),
    );
    let max = bars.iter().map(|b| b.stack.iter().sum::<f32>()).fold(0.0_f32, f32::max);
    let top = ((max / step).ceil().max(1.0)) * step;
    let col_w = plot.width() / bars.len() as f32;
    let bar_w = (col_w * 0.56).clamp(4.0, 26.0);

    // Hover first, so the highlight is painted below the bars.
    let mut hovered = None;
    for i in 0..bars.len() {
        let col = Rect::from_min_max(
            pos2(plot.left() + col_w * i as f32, plot.top()),
            pos2(plot.left() + col_w * (i + 1) as f32, rect.bottom()),
        );
        let resp = ui.interact(col, id.with(("col", i)), Sense::hover());
        if resp.hovered() {
            hovered = Some((i, resp));
        }
    }
    let any = anim(ui.ctx(), id.with("any"), hovered.is_some(), 0.14);
    let grow = grow_in(ui, id.with("grow"), 0.55);
    let p = ui.painter();

    // Grid: baseline plus a line per step, labels on the left.
    let y_of = |v: f32| plot.bottom() - plot.height() * (v / top);
    let mut v = 0.0;
    while v <= top + 0.5 {
        let y = y_of(v);
        let c = if v == 0.0 { skin().border } else { skin().border_soft };
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, c));
        if v > 0.0 {
            p.text(
                pos2(rect.left(), y),
                Align2::LEFT_CENTER,
                tick(v),
                FontId::proportional(11.0),
                skin().text_faint,
            );
        }
        v += step;
    }

    for (i, bar) in bars.iter().enumerate() {
        let cx = plot.left() + col_w * (i as f32 + 0.5);
        let is_hover = hovered.as_ref().is_some_and(|(h, _)| *h == i);
        if is_hover {
            let band = Rect::from_center_size(
                pos2(cx, (plot.top() + rect.bottom()) / 2.0),
                vec2((bar_w + 12.0).min(col_w), rect.bottom() - plot.top()),
            );
            p.rect_filled(band, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(0.7));
        }
        let fade = if is_hover { 1.0 } else { 1.0 - 0.45 * any };
        let total: f32 = bar.stack.iter().sum();
        if total <= 0.0 {
            p.circle_filled(pos2(cx, plot.bottom() - 2.0), 1.6, skin().border);
        } else {
            let mut y = plot.bottom();
            let last = bar.stack.iter().rposition(|s| *s > 0.0).unwrap_or(0);
            for (k, s) in bar.stack.iter().enumerate() {
                if *s <= 0.0 {
                    continue;
                }
                let h = (plot.height() * (s / top) * grow).max(1.0);
                let r = Rect::from_min_max(pos2(cx - bar_w / 2.0, y - h), pos2(cx + bar_w / 2.0, y));
                let corner = if k == last {
                    CornerRadius {
                        nw: 3,
                        ne: 3,
                        sw: 0,
                        se: 0,
                    }
                } else {
                    CornerRadius::ZERO
                };
                // A 1 px gap between segments keeps the stack readable without outlines.
                let r = if k == last { r } else { r.with_min_y(r.top() + 1.0) };
                p.rect_filled(r, corner, colors[k].gamma_multiply(fade));
                y -= h;
            }
            if bar.today {
                glow(
                    p,
                    Rect::from_min_max(pos2(cx - bar_w / 2.0, y), pos2(cx + bar_w / 2.0, plot.bottom())),
                    3,
                    colors[0],
                    0.35,
                );
            }
        }
        let (font, color) = if bar.today {
            (semibold(11.0), accent_hi())
        } else if is_hover {
            (FontId::proportional(11.0), skin().text)
        } else {
            (FontId::proportional(11.0), skin().text_faint)
        };
        p.text(
            pos2(cx, rect.bottom() - 1.0),
            Align2::CENTER_BOTTOM,
            &bar.label,
            font,
            color,
        );
    }
    hovered
}

/// Area line chart: `pts` are `(x, y)` pairs sorted by x. Returns the hovered point
/// and its column's response.
pub fn area_chart(
    ui: &mut Ui,
    rect: Rect,
    pts: &[(f64, f64)],
    color: Color32,
    tick: impl Fn(f64) -> String,
    id: Id,
) -> Option<(usize, Response)> {
    if pts.is_empty() {
        return None;
    }
    let axis_w = 26.0;
    let plot = Rect::from_min_max(
        pos2(rect.left() + axis_w, rect.top() + 8.0),
        pos2(rect.right() - 8.0, rect.bottom() - 4.0),
    );
    let (x0, x1) = (pts[0].0, pts[pts.len() - 1].0);
    let (lo, hi) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), (_, y)| (lo.min(*y), hi.max(*y)));
    let pad = ((hi - lo) * 0.15).max(1.0);
    let (lo, hi) = ((lo - pad).floor(), (hi + pad * 0.5).ceil());
    let xs = |x: f64| {
        if x1 > x0 {
            plot.left() + plot.width() * ((x - x0) / (x1 - x0)) as f32
        } else {
            plot.center().x
        }
    };
    let ys = |y: f64| plot.bottom() - plot.height() * ((y - lo) / (hi - lo).max(1e-9)) as f32;
    let line: Vec<Pos2> = pts.iter().map(|(x, y)| pos2(xs(*x), ys(*y))).collect();

    // Columns between midpoints: hovering anywhere picks the nearest point.
    let mut hovered = None;
    for i in 0..line.len() {
        let l = if i == 0 {
            plot.left()
        } else {
            (line[i - 1].x + line[i].x) / 2.0
        };
        let r = if i + 1 == line.len() {
            plot.right()
        } else {
            (line[i].x + line[i + 1].x) / 2.0
        };
        if r - l < 0.5 {
            continue;
        }
        let col = Rect::from_min_max(pos2(l, rect.top()), pos2(r, rect.bottom()));
        let resp = ui.interact(col, id.with(("pt", i)), Sense::hover());
        if resp.hovered() {
            hovered = Some((i, resp));
        }
    }
    let grow = grow_in(ui, id.with("grow"), 0.6);
    let p = ui.painter();

    // Three quiet grid lines with values.
    for k in 0..3 {
        let v = lo + (hi - lo) * k as f64 / 2.0;
        let y = ys(v);
        let c = if k == 0 { skin().border } else { skin().border_soft };
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, c));
        p.text(
            pos2(rect.left(), y),
            Align2::LEFT_CENTER,
            tick(v),
            FontId::proportional(11.0),
            skin().text_faint,
        );
    }

    // Revealed left to right on first show.
    let reveal_x = plot.left() + (plot.width() + 2.0) * grow;
    let shown: Vec<Pos2> = line.iter().copied().filter(|q| q.x <= reveal_x).collect();
    if shown.len() >= 2 {
        let mut fill = Mesh::default();
        for q in &shown {
            fill.colored_vertex(*q, color.gamma_multiply(0.20));
            fill.colored_vertex(pos2(q.x, plot.bottom()), Color32::TRANSPARENT);
        }
        for i in 0..shown.len() as u32 - 1 {
            let (a, b) = (i * 2, (i + 1) * 2);
            fill.add_triangle(a, b, b + 1);
            fill.add_triangle(a, b + 1, a + 1);
        }
        p.add(fill);
        p.add(Shape::line(shown.clone(), Stroke::new(2.0, color)));
    }
    if let Some(last) = shown.last() {
        if !flat() {
            p.circle_filled(*last, 7.0, color.gamma_multiply(0.18 * glow_k()));
        }
        p.circle_filled(*last, 3.5, color);
    }
    if let Some((i, _)) = &hovered {
        let q = line[*i];
        p.line_segment(
            [pos2(q.x, plot.top()), pos2(q.x, plot.bottom())],
            Stroke::new(1.0, skin().border),
        );
        p.circle_filled(q, 5.0, skin().bg2);
        p.circle_stroke(q, 4.5, Stroke::new(2.0, color));
    }
    hovered
}

/// Ring split into `slices` (value, colour), starting at 12 o'clock, clockwise.
/// `lit` is drawn slightly thicker.
pub fn donut(
    p: &egui::Painter,
    center: Pos2,
    radius: f32,
    width: f32,
    slices: &[(f32, Color32)],
    lit: Option<usize>,
    grow: f32,
) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let total: f32 = slices.iter().map(|s| s.0).sum();
    if total <= 0.0 {
        ring(p, center, radius, width, -FRAC_PI_2, TAU - FRAC_PI_2, skin().bg3);
        return;
    }
    let present = slices.iter().filter(|s| s.0 > 0.0).count();
    let gap = if present > 1 { 0.045 } else { 0.0 };
    let mut a = -FRAC_PI_2;
    let sweep = TAU * grow.clamp(0.0, 1.0);
    for (i, (v, c)) in slices.iter().enumerate() {
        if *v <= 0.0 {
            continue;
        }
        let span = sweep * v / total;
        let (a0, a1) = (a + gap / 2.0, a + span - gap / 2.0);
        if a1 > a0 {
            let w = if lit == Some(i) { width + 4.0 } else { width };
            ring(p, center, radius + (w - width) / 2.0, w, a0, a1, *c);
        }
        a += span;
    }
}

/// Which slice of a [`donut`] is under `pos`.
pub fn donut_hit(center: Pos2, radius: f32, width: f32, slices: &[(f32, Color32)], pos: Pos2) -> Option<usize> {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let d = pos - center;
    let r = d.length();
    if r < radius - width - 4.0 || r > radius + 4.0 {
        return None;
    }
    let total: f32 = slices.iter().map(|s| s.0).sum();
    if total <= 0.0 {
        return None;
    }
    let ang = (d.y.atan2(d.x) + FRAC_PI_2).rem_euclid(TAU);
    let mut a = 0.0;
    for (i, (v, _)) in slices.iter().enumerate() {
        let span = TAU * v / total;
        if ang >= a && ang < a + span {
            return Some(i);
        }
        a += span;
    }
    None
}

/// Arc band between `radius - width` and `radius`, angles in radians. Drawn as a thick
/// stroked arc: egui feathers stroke edges, so the curve is anti-aliased (a raw mesh
/// would show stair steps).
fn ring(p: &egui::Painter, c: Pos2, radius: f32, width: f32, a0: f32, a1: f32, color: Color32) {
    let mid = radius - width / 2.0;
    let steps = (((a1 - a0) * radius / 2.0).ceil() as usize).clamp(2, 240);
    let pts: Vec<Pos2> = (0..=steps)
        .map(|k| {
            let a = a0 + (a1 - a0) * k as f32 / steps as f32;
            let (s, co) = a.sin_cos();
            pos2(c.x + co * mid, c.y + s * mid)
        })
        .collect();
    // A full turn is closed, so the seam has no cut.
    let closed = (a1 - a0) >= std::f32::consts::TAU - 1e-3;
    let stroke = Stroke::new(width, color);
    let shape = if closed {
        egui::epaint::PathShape::closed_line(pts[..steps].to_vec(), stroke)
    } else {
        egui::epaint::PathShape::line(pts, stroke)
    };
    p.add(shape);
}

/// Line with a soft fill below it (for small trend hints). Values may be `None` (gap).
pub fn sparkline(p: &egui::Painter, rect: Rect, values: &[Option<f64>], color: Color32) {
    let pts: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|v| (i, v)))
        .collect();
    if pts.len() < 2 {
        p.line_segment(
            [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
            Stroke::new(1.0, skin().border),
        );
        return;
    }
    let (lo, hi) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), (_, v)| (lo.min(*v), hi.max(*v)));
    let span = (hi - lo).max(1e-9);
    let n = (values.len().max(2) - 1) as f32;
    let line: Vec<Pos2> = pts
        .iter()
        .map(|(i, v)| {
            pos2(
                rect.left() + rect.width() * *i as f32 / n,
                rect.bottom() - 2.0 - (rect.height() - 4.0) * ((v - lo) / span) as f32,
            )
        })
        .collect();
    let mut fill = Mesh::default();
    for q in &line {
        fill.colored_vertex(*q, color.gamma_multiply(0.18));
        fill.colored_vertex(pos2(q.x, rect.bottom()), Color32::TRANSPARENT);
    }
    for i in 0..line.len() as u32 - 1 {
        let (a, b) = (i * 2, (i + 1) * 2);
        fill.add_triangle(a, b, b + 1);
        fill.add_triangle(a, b + 1, a + 1);
    }
    p.add(fill);
    let last = *line.last().unwrap_or(&rect.center());
    p.add(Shape::line(line, Stroke::new(1.6, color)));
    p.circle_filled(last, 2.6, color);
}

/// Tiny day bars (oldest first); the last one is lit.
pub fn mini_bars(p: &egui::Painter, rect: Rect, values: &[f32], color: Color32) {
    if values.is_empty() {
        return;
    }
    let max = values.iter().copied().fold(0.0_f32, f32::max).max(1e-6);
    let n = values.len() as f32;
    let col = rect.width() / n;
    let w = (col * 0.6).max(2.0);
    for (i, v) in values.iter().enumerate() {
        let cx = rect.left() + col * (i as f32 + 0.5);
        let last = i + 1 == values.len();
        let h = (rect.height() * v / max).max(2.0);
        let r = Rect::from_min_max(pos2(cx - w / 2.0, rect.bottom() - h), pos2(cx + w / 2.0, rect.bottom()));
        let c = if *v <= 0.0 {
            skin().border
        } else if last {
            color
        } else {
            color.gamma_multiply(0.32)
        };
        p.rect_filled(r, CornerRadius::same(2), c);
    }
}
