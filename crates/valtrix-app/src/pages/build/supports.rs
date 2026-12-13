// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Supports tab: for one skill, what each socketed support gem adds (the skill without
//! it) and what each compatible support would add, from the embedded Path of
//! Building engine. A skill takes up to five supports; when all five are there, the
//! candidates are shown against the weakest one.

use std::sync::Arc;

use egui::{CornerRadius, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_build::{Character, Gem, SkillGroup};
use valtrix_pobcalc::SupportRank;

use super::engine::{gain_color, pct_change, signed_pct};
use super::power::running;
use super::strings::Bt;
use super::*;
use crate::engine::{EngineService, Poll};
use crate::icons::Icons;

/// Supports a skill can hold.
const MAX_SUPPORTS: usize = 5;
/// Candidates listed.
const SHOWN: usize = 12;

/// The skill's name: its active gem, else the group's label.
fn skill_name(g: &SkillGroup) -> String {
    g.gems
        .iter()
        .find(|x| !x.support)
        .map(|x| crate::game_text::gem(&x.name).to_owned())
        .unwrap_or_else(|| g.label.clone())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut Ui,
    s: &Bt,
    icons: &Icons,
    svc: &EngineService,
    xml: &Arc<str>,
    ch: &Character,
    selected: &mut Option<usize>,
) {
    // Skills with an active gem, the strongest first.
    let mut groups: Vec<&SkillGroup> = ch
        .skills
        .iter()
        .filter(|g| g.pob_index > 0 && g.gems.iter().any(|x| !x.support))
        .collect();
    groups.sort_by(|a, b| {
        let d = |g: &SkillGroup| super::gems::total_dps(g).unwrap_or(0.0);
        d(b).total_cmp(&d(a))
    });
    if groups.is_empty() {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(s.sup_no_skills).size(12.0).color(skin().text_faint));
        });
        return;
    }
    if selected.is_none_or(|i| !groups.iter().any(|g| g.pob_index == i)) {
        *selected = Some(groups[0].pob_index);
    }
    let sel = selected.unwrap_or(groups[0].pob_index);

    let gap = 12.0;
    let wide = ui.available_width() > 760.0;
    let list_w = if wide { 240.0 } else { ui.available_width() };
    let pick = |ui: &mut Ui, selected: &mut Option<usize>| {
        ui.set_width(list_w);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            caption(ui, s.sup_skills);
            ui.add_space(6.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            for g in &groups {
                let dps = super::gems::total_dps(g);
                if skill_row(ui, icons, g, dps, g.pob_index == sel).clicked() {
                    *selected = Some(g.pob_index);
                }
            }
        });
    };
    let group = groups.iter().find(|g| g.pob_index == sel).copied();
    let body = |ui: &mut Ui| {
        ui.set_width(if wide { ui.available_width() } else { list_w });
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let name = group.map(skill_name).unwrap_or_default();
            caption(ui, &fmt1(s.sup_title_fmt, name));
            ui.label(RichText::new(s.sup_hint).size(12.0).color(skin().text_faint));
            ui.add_space(10.0);
            match svc.supports(xml, sel) {
                Poll::Waiting => running(ui, s.sup_running),
                Poll::Failed(e) => {
                    ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
                }
                Poll::Ready(r) => ranking(ui, s, icons, &r),
            }
        });
    };
    if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            ui.vertical(|ui| pick(ui, selected));
            ui.vertical(body);
        });
    } else {
        pick(ui, selected);
        ui.add_space(gap);
        body(ui);
    }
}

fn ranking(ui: &mut Ui, s: &Bt, icons: &Icons, r: &SupportRank) {
    if r.base.dps <= 0.0 {
        ui.label(RichText::new(s.sup_no_damage).size(12.0).color(skin().text_faint));
        return;
    }
    // What each socketed support adds: the skill's damage over the damage without it.
    let mut current: Vec<(String, f64)> = r
        .current
        .iter()
        .map(|c| {
            let without = c.stats.dps;
            let adds = if without > 0.0 {
                (r.base.dps / without - 1.0) * 100.0
            } else {
                100.0
            };
            (c.name.clone(), adds)
        })
        .collect();
    current.sort_by(|a, b| b.1.total_cmp(&a.1));
    let full = r.supports >= MAX_SUPPORTS;
    let weakest = current.last().cloned();

    // The skill gem itself, improved.
    if let Some(g) = &r.gem {
        let mut ups: Vec<(String, f64)> = Vec::new();
        if let Some(p) = g.level_up.and_then(|x| pct_change(x.dps, r.base.dps)) {
            ups.push((fmt2(s.gem_level_fmt, g.level, g.level + 1), p));
        }
        if let Some(p) = g.quality_max.and_then(|x| pct_change(x.dps, r.base.dps)) {
            ups.push((fmt2(s.gem_quality_fmt, g.quality, 20), p));
        }
        if !ups.is_empty() {
            ui.label(sb(s.gem_up_title.to_uppercase(), 11.0).color(skin().text_faint));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                for (label, p) in ups {
                    let c = gain_color(p);
                    super::pill(
                        ui,
                        &format!("{label}:  {}", signed_pct(p)),
                        semibold(12.5),
                        lerp_color(c, skin().text, 0.3),
                        skin().bg1,
                        c.gamma_multiply(0.4),
                        vec2(10.0, 6.0),
                    )
                    .on_hover_text(s.gem_up_tip);
                }
            });
            ui.add_space(14.0);
        }
    }

    ui.label(sb(fmt2(s.sup_now_fmt, r.supports, MAX_SUPPORTS).to_uppercase(), 11.0).color(skin().text_faint));
    ui.add_space(4.0);
    if current.is_empty() {
        ui.label(RichText::new(s.sup_none_socketed).size(12.0).color(skin().text_faint));
    }
    let rows: Vec<GemRow> = current
        .iter()
        .enumerate()
        .map(|(i, (name, adds))| GemRow {
            name: name.clone(),
            gain: *adds,
            note: (full && i + 1 == current.len()).then(|| s.sup_weakest.to_owned()),
        })
        .collect();
    gem_grid(ui, s, icons, &rows, "cur");
    ui.add_space(14.0);
    ui.label(sb(s.sup_best.to_uppercase(), 11.0).color(skin().text_faint));
    ui.add_space(4.0);
    let mut cands: Vec<(String, f64)> = r
        .candidates
        .iter()
        .filter_map(|c| pct_change(c.stats.dps, r.base.dps).map(|p| (c.name.clone(), p)))
        .filter(|(_, p)| *p > 0.05)
        .collect();
    cands.sort_by(|a, b| b.1.total_cmp(&a.1));
    if cands.is_empty() {
        ui.label(RichText::new(s.sup_no_better).size(12.0).color(skin().text_faint));
    }
    let rows: Vec<GemRow> = cands
        .iter()
        .take(SHOWN)
        .map(|(name, gain)| GemRow {
            name: name.clone(),
            gain: *gain,
            // With five supports a new one replaces the weakest: about the gain over it.
            note: match (&weakest, full) {
                (Some((w, w_adds)), true) => {
                    let net = ((1.0 + gain / 100.0) / (1.0 + w_adds / 100.0) - 1.0) * 100.0;
                    Some(fmt2(s.sup_instead_fmt, crate::game_text::gem(w), signed_pct(net)))
                }
                _ => None,
            },
        })
        .collect();
    gem_grid(ui, s, icons, &rows, "cand");
    ui.add_space(6.0);
    ui.label(
        RichText::new(fmt1(s.sup_checked_fmt, r.candidates.len()))
            .size(11.0)
            .color(skin().text_faint),
    );
}

/// A support in the ranking: its damage change and a second line.
struct GemRow {
    name: String,
    gain: f64,
    note: Option<String>,
}

/// Rows best first, down the first column and then the second (one column when narrow).
fn gem_grid(ui: &mut Ui, s: &Bt, icons: &Icons, rows: &[GemRow], id: &str) {
    if rows.is_empty() {
        return;
    }
    let gap = 8.0;
    let cols = if ui.available_width() > 480.0 { 2 } else { 1 };
    let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
    let per = rows.len().div_ceil(cols);
    let top = rows.iter().map(|r| r.gain).fold(0.0, f64::max);
    let h = if rows.iter().any(|r| r.note.is_some()) {
        46.0
    } else {
        38.0
    };
    ui.spacing_mut().item_spacing.y = 4.0;
    for line in 0..per {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for c in 0..cols {
                if let Some(r) = rows.get(c * per + line) {
                    gem_row(ui, s, icons, r, vec2(w, h), top, (id, c * per + line));
                }
            }
        });
    }
}

/// A support gem with its picture, name, damage change and a bar against the best one.
fn gem_row(ui: &mut Ui, s: &Bt, icons: &Icons, row: &GemRow, size: egui::Vec2, top: f64, id: (&str, usize)) {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let resp = ui.interact(rect, ui.make_persistent_id(id), Sense::hover()).union(resp);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let (name, gain) = (row.name.as_str(), row.gain);
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let color = gain_color(gain);
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_SM),
        lerp_color(skin().bg1, skin().bg3, h * 0.6),
        Stroke::new(1.0, skin().border_soft),
        StrokeKind::Inside,
    );
    if top > 0.0 && gain > 0.0 {
        let full = rect.width() - 16.0;
        let line = egui::Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.bottom() - 4.0),
            vec2(full * (gain / top).clamp(0.0, 1.0) as f32, 2.0),
        );
        p.rect_filled(line, CornerRadius::same(1), color.gamma_multiply(0.6));
    }
    let gem = Gem {
        name: name.to_owned(),
        gem_id: String::new(),
        skill_id: String::new(),
        level: None,
        quality: None,
        support: true,
        icon: None,
    };
    let info = valtrix_build::data::gems().find("", "", name);
    let cy = rect.center().y - 1.0;
    let ir = egui::Rect::from_center_size(pos2(rect.left() + 21.0, cy), vec2(26.0, 26.0));
    super::gems::gem_picture(ui, ir, icons, &gem, info, false);
    let value = ui.painter().layout_no_wrap(signed_pct(gain), semibold(13.5), color);
    let vx = rect.right() - 10.0 - value.size().x;
    let x = ir.right() + 9.0;
    let room = (vx - 10.0 - x).max(40.0);
    let name_g = truncated(ui, crate::game_text::gem(name), semibold(12.5), skin().text, room);
    let note_g = row
        .note
        .as_ref()
        .map(|n| truncated(ui, n, egui::FontId::proportional(11.0), skin().text_faint, room));
    let nh = name_g.size().y;
    let total = nh + note_g.as_ref().map_or(0.0, |g| g.size().y);
    let y = cy - total / 2.0;
    let p = ui.painter();
    p.galley(pos2(x, y), name_g, skin().text);
    if let Some(g) = note_g {
        p.galley(pos2(x, y + nh), g, skin().text_faint);
    }
    p.galley(pos2(vx, cy - value.size().y / 2.0), value, color);
    super::gems::gem_tooltip(ui, s, icons, &gem, info, &resp);
}

/// A skill in the list: picture, name and damage.
fn skill_row(ui: &mut Ui, icons: &Icons, g: &SkillGroup, dps: Option<f64>, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let t = anim(ui.ctx(), resp.id.with("sel"), selected, 0.16);
    let p = ui.painter();
    p.rect(
        rect,
        CornerRadius::same(R_SM),
        lerp_color(
            lerp_color(skin().bg2, skin().bg3, h),
            lerp_color(skin().bg2, accent(), 0.16),
            t,
        ),
        Stroke::new(1.0, lerp_color(skin().bg2, accent().gamma_multiply(0.6), t)),
        StrokeKind::Inside,
    );
    let pic = egui::Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), vec2(26.0, 26.0));
    if let Some(gem) = g.main() {
        let info = valtrix_build::data::gems().find(&gem.gem_id, &gem.skill_id, &gem.name);
        super::gems::gem_picture(ui, pic, icons, gem, info, false);
    }
    let color = lerp_color(skin().text_dim, skin().text, t.max(h));
    let dps_text = dps.filter(|v| *v > 0.0).map(compact).unwrap_or_else(|| "—".into());
    let dps_color = lerp_color(skin().text_faint, accent_hi(), t);
    let dg = ui.painter().layout_no_wrap(dps_text, semibold(12.0), dps_color);
    let vx = rect.right() - 9.0 - dg.size().x;
    let x = pic.right() + 8.0;
    let name_g = truncated(ui, &skill_name(g), semibold(12.5), color, vx - 8.0 - x);
    let p = ui.painter();
    p.galley(pos2(x, rect.center().y - name_g.size().y / 2.0), name_g, color);
    p.galley(pos2(vx, rect.center().y - dg.size().y / 2.0), dg, dps_color);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
