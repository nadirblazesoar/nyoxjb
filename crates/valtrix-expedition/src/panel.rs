// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Finds the reward rows of the panel on a picture of the game window.
//!
//! Every reward is written on a strip of light parchment, right-aligned to a common edge,
//! with the rune tiles at its left end (or above it, for long recipes). So: light strips
//! of the right height are looked for anywhere on the picture, and the text is the run of
//! ink at the right end of a strip. Anything else that looks like a strip is dropped
//! later, when its text is not a reward.

use crate::gray::Gray;

/// All sizes below are for a window 1080 px high; the picture is scaled to that first.
pub const BASE_H: f32 = 1080.0;

/// One line of text: `x0..x1`, `y0..y1` around the letters, and the strip's right edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub edge: f32,
}

/// A light area: rows `y0..y1`, columns `x0..x1`.
#[derive(Debug, Clone, Copy)]
struct Strip {
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

/// How far the middle of the letters is above the lower edge of a strip.
const TEXT_UP: usize = 18;
const MIN_STRIP_W: usize = 110;
/// Width of a whole strip.
const PANEL_W: usize = 494;
const STRIP_H: std::ops::RangeInclusive<usize> = 18..=110;
/// Width of the window the share of light pixels is measured in.
const WINDOW: usize = 48;

/// Reward-like lines on `g` (already about [`BASE_H`] high), for parchment lighter than
/// `light`.
pub fn lines(g: &Gray, light: u8) -> Vec<Line> {
    lines_with(g, light, EDGE_DRIFT, MIN_TEXT_STRIP)
}

/// [`lines`] looked for less strictly, for a picture no reward was read on. A panel with
/// a single reward has no second row to give its edge away, and the page beside the strip
/// is light too, so the strip's right end wanders from row to row and the usual look
/// cuts it into pieces. This way one of the pieces still shows where the text ends.
pub fn lines_loose(g: &Gray, light: u8) -> Vec<Line> {
    lines_with(g, light, EDGE_DRIFT_LOOSE, STRIP_H_MIN)
}

/// How far the right end of a strip may move from one pixel row to the next, and how
/// tall a strip has to be for its text to be looked for; the looser pair is for
/// [`lines_loose`].
const EDGE_DRIFT: usize = 26;
const EDGE_DRIFT_LOOSE: usize = 48;
const MIN_TEXT_STRIP: usize = 26;
const STRIP_H_MIN: usize = 18;

fn lines_with(g: &Gray, light: u8, drift: usize, min_h: usize) -> Vec<Line> {
    let rough: Vec<Line> = strips(g, light, drift)
        .into_iter()
        .filter_map(|s| text_of(g, s, min_h))
        .collect();
    // All strips of a panel end at one edge. Knowing it, their rows are found exactly
    // (the first look also saw what is beside the panel).
    let mut edges: Vec<(usize, usize)> = Vec::new();
    for l in &rough {
        let e = l.edge as usize;
        match edges.iter_mut().find(|(at, _)| at.abs_diff(e) <= 6) {
            Some((_, n)) => *n += 1,
            None => edges.push((e, 1)),
        }
    }
    edges.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let mut found: Vec<Line> = Vec::new();
    for (edge, _) in edges.into_iter().take(4) {
        let exact = strips_at(g, light, edge)
            .into_iter()
            .filter_map(|s| text_of(g, s, MIN_TEXT_STRIP));
        let mut here: Vec<Line> = exact.collect();
        for l in rough
            .iter()
            .filter(|l| l.edge.max(edge as f32) - l.edge.min(edge as f32) <= 6.0)
        {
            if !here.iter().any(|h| (h.y0 - l.y0).abs() < 14.0) {
                here.push(*l);
            }
        }
        found.append(&mut here);
    }
    found.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    found
}

/// The strips that end at `edge`: runs of rows that are light just left of it.
fn strips_at(g: &Gray, light: u8, edge: usize) -> Vec<Strip> {
    let x1 = (edge + 4).min(g.w);
    let Some(x0) = edge.checked_sub(MIN_STRIP_W) else {
        return Vec::new();
    };
    let mut out: Vec<Strip> = Vec::new();
    for y in 0..g.h {
        let near = near_light(&g.px[y * g.w..(y + 1) * g.w], light);
        let n = near[x0..edge].iter().filter(|&&v| v).count();
        if n * 100 < (edge - x0) * 80 {
            continue;
        }
        match out.last_mut() {
            // The word "Unique" is underlined: a dark line of two or three rows.
            Some(s) if y - s.y1 < 4 => s.y1 = y + 1,
            _ => out.push(Strip {
                x0: edge.saturating_sub(PANEL_W),
                x1,
                y0: y,
                y1: y + 1,
            }),
        }
    }
    out.retain(|s| STRIP_H.contains(&(s.y1 - s.y0)));
    out
}

/// Light pixels and their neighbours. Letters do not break a strip then: their strokes are
/// thin, so light paper is close by.
fn near_light(row: &[u8], light: u8) -> Vec<bool> {
    const STROKE: usize = 4;
    let mut near = vec![false; row.len()];
    for x in (0..row.len()).filter(|&x| row[x] >= light) {
        near[x.saturating_sub(STROKE)..(x + STROKE + 1).min(row.len())].fill(true);
    }
    near
}

/// For every pixel row: the runs where most pixels are light.
fn runs(g: &Gray, y: usize, light: u8) -> Vec<(usize, usize)> {
    let row = &g.px[y * g.w..(y + 1) * g.w];
    let mut out = Vec::new();
    if g.w <= WINDOW {
        return out;
    }
    let near = near_light(row, light);
    let is = |x: usize| usize::from(near[x]);
    let mut sum: usize = (0..WINDOW).map(is).sum();
    let need = WINDOW * 80 / 100;
    let mut start = None;
    for x in 0..=g.w - WINDOW {
        if x > 0 {
            sum = sum + is(x + WINDOW - 1) - is(x - 1);
        }
        match (sum >= need, start) {
            (true, None) => start = Some(x),
            (false, Some(s)) => {
                out.push((s, x + WINDOW - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, g.w));
    }
    out.retain(|(a, b)| b - a >= MIN_STRIP_W);
    out
}

fn strips(g: &Gray, light: u8, drift: usize) -> Vec<Strip> {
    let mut open: Vec<Strip> = Vec::new();
    let mut done = Vec::new();
    for y in 0..g.h {
        let mut next: Vec<Strip> = Vec::new();
        for (a, b) in runs(g, y, light) {
            // Continues a strip above it with about the same right edge.
            let above = open
                .iter()
                .position(|s| s.x1.abs_diff(b) <= drift && s.x0 < b && a < s.x1);
            match above {
                Some(i) => {
                    let s = open.swap_remove(i);
                    next.push(Strip {
                        x0: s.x0.min(a),
                        x1: s.x1.max(b),
                        y0: s.y0,
                        y1: y + 1,
                    });
                }
                None => next.push(Strip {
                    x0: a,
                    x1: b,
                    y0: y,
                    y1: y + 1,
                }),
            }
        }
        // A strip may miss a row or two (a line of ink right across).
        for s in open.drain(..) {
            if y - s.y1 < 2 {
                next.push(s);
            } else {
                done.push(s);
            }
        }
        open = next;
    }
    done.append(&mut open);
    done.retain(|s| STRIP_H.contains(&(s.y1 - s.y0)));
    done
}

/// The text at the right end of a strip. The layout is always the same: the letters'
/// middle is [`TEXT_UP`] above the strip's lower edge.
fn text_of(g: &Gray, s: Strip, min_h: usize) -> Option<Line> {
    let (w, h) = (s.x1 - s.x0, s.y1 - s.y0);
    let middle = s.y1.checked_sub(TEXT_UP)?;
    let (top, bottom) = (middle.saturating_sub(10).max(s.y0), (middle + 10).min(s.y1));
    if bottom < top + 12 {
        return None;
    }
    // Ink: much darker than the parchment around it.
    let mut sample: Vec<u8> = (top..bottom)
        .flat_map(|y| (s.x1.saturating_sub(160).max(s.x0)..s.x1).map(move |x| (x, y)))
        .map(|(x, y)| g.at(x, y))
        .collect();
    sample.sort_unstable();
    let paper = f32::from(*sample.get(sample.len() * 6 / 10)?);
    let ink = |x: usize, y: usize| f32::from(g.at(x, y)) < paper * 0.69;

    let column = |x: usize| (top..bottom).filter(|&y| ink(x, y)).count();

    let (a, b) = (s.y1.saturating_sub(33).max(s.y0), s.y1 - 6);
    let tall = |x: usize| (a..b).filter(|&y| ink(x, y)).count() * 100 >= (b - a) * 85;

    // Right of the text there is clean paper, then the uneven dark frame of the strip and
    // what is behind it (a scroll bar, the page): go left from there until text is found.
    let stop = s.x0 + w / 2;
    let mut right = s.x1;
    while h >= min_h && right > stop.max(s.x1.saturating_sub(130)) {
        let mut clean = 0;
        while clean < 4 {
            right = right.checked_sub(1).filter(|&x| x > stop)?;
            clean = if column(right) == 0 { clean + 1 } else { 0 };
        }
        let edge = right + 4;
        while column(right) == 0 {
            right = right.checked_sub(1).filter(|&x| x > stop)?;
        }
        let x1 = right + 1;
        if tall(right) {
            continue;
        }
        // Columns from the right: the text ends at a wide gap or at the frame of a tile.
        let mut x0 = right;
        let mut blank = 0;
        for x in (s.x0.saturating_sub(8)..x1).rev() {
            if tall(x) {
                break;
            }
            if column(x) > 0 {
                x0 = x;
                blank = 0;
            } else {
                blank += 1;
                if blank > 18 {
                    break;
                }
            }
        }
        if x1 - x0 >= 28 {
            return Some(Line {
                x0: x0 as f32,
                y0: middle as f32 - 9.0,
                x1: x1 as f32,
                y1: middle as f32 + 9.0,
                edge: edge as f32,
            });
        }
        right = x0;
    }
    None
}
