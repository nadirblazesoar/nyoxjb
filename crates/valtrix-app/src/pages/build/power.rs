// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Passives tab: what the next points are worth, from the embedded Path of Building
//! engine. Every unallocated passive near the tree is allocated on its own (heat map
//! on the tree) and with the whole path to it ("best next points", by damage and by
//! effective hit pool per point).

use std::collections::HashSet;
use std::sync::Arc;

use egui::{Align, CornerRadius, Frame, Layout, Margin, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_pobcalc::{Anoints, NodeAction, NodeGain, NodePower, Stats, TreeWhatIf};

use super::engine::{gain_color, pct_change, signed_pct};
use super::strings::Bt;
use super::tree::{TreeOverlay, take_color};
use super::*;
use crate::engine::{EngineService, Poll};
use crate::game_text as gt;
use crate::icons::Icons;

/// What the heat map shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Heat {
    #[default]
    Damage,
    Defence,
    Off,
}

#[derive(Default)]
pub(super) struct PowerView {
    pub(super) heat: Heat,
    /// Target node of the path pinned on the tree.
    pub(super) plan: Option<u32>,
    /// Target node of the path under the pointer (this frame).
    hover: Option<u32>,
    /// "What if": clicks on the tree take and refund passives.
    pub(super) what_if: bool,
    /// The passives taken and refunded so far, in order.
    actions: Vec<NodeAction>,
    /// The last calculated "what if" (shown while the next one is calculated).
    last: Option<(Vec<NodeAction>, Arc<TreeWhatIf>)>,
}

/// Damage and effective hit pool change of `n` in percent.
fn gains(n: &NodeGain, base: &valtrix_pobcalc::Stats) -> (f64, f64) {
    (
        pct_change(n.stats.dps, base.dps).unwrap_or(0.0),
        pct_change(n.stats.ehp, base.ehp).unwrap_or(0.0),
    )
}

/// The best paths by `key` (gain per point), skipping a path that only extends (or is
/// part of) one already listed.
fn best(p: &NodePower, key: impl Fn(&NodeGain) -> f64, n: usize) -> Vec<&NodeGain> {
    let mut all: Vec<&NodeGain> = p.paths.iter().filter(|g| key(g) > 0.01).collect();
    all.sort_by(|a, b| key(b).total_cmp(&key(a)));
    let mut out: Vec<&NodeGain> = Vec::new();
    for g in all {
        let set: HashSet<u32> = g.nodes.iter().copied().collect();
        let nested = out.iter().any(|o| {
            let os: HashSet<u32> = o.nodes.iter().copied().collect();
            os.is_subset(&set) || set.is_subset(&os)
        });
        if !nested {
            out.push(g);
        }
        if out.len() == n {
            break;
        }
    }
    out
}

impl PowerView {
    /// Another build is shown: nothing of the last one stays.
    pub(super) fn reset(&mut self) {
        self.plan = None;
        self.actions.clear();
        self.last = None;
    }

    /// The "what if" for the current list of changes, once calculated.
    fn result(&mut self, svc: &EngineService, xml: &Arc<str>) -> Poll<Arc<TreeWhatIf>> {
        let poll = svc.tree_whatif(xml, &self.actions);
        if let Poll::Ready(r) = &poll {
            self.last = Some((self.actions.clone(), r.clone()));
        }
        poll
    }

    /// A passive was clicked on the tree: taken when it is not allocated (after the
    /// changes so far), refunded when it is. Clicking the last change again undoes it.
    pub(super) fn click(&mut self, id: u32, allocated: &[u32]) {
        if !self.what_if {
            return;
        }
        let now = match &self.last {
            Some((_, r)) if !self.actions.is_empty() => r.nodes.contains(&id),
            _ => allocated.contains(&id),
        };
        let action = NodeAction { id, alloc: !now };
        match self.actions.last() {
            Some(l) if l.id == id && l.alloc != action.alloc => {
                self.actions.pop();
            }
            _ => self.actions.push(action),
        }
    }

    /// The heat map, the tooltip lines and the shown path for the tree.
    pub(super) fn overlay(&mut self, s: &Bt, svc: &EngineService, xml: &Arc<str>) -> Option<TreeOverlay> {
        let what_if = if self.what_if && !self.actions.is_empty() {
            let _ = self.result(svc, xml);
            self.last.as_ref().map(|(_, r)| r.nodes.iter().copied().collect())
        } else {
            None
        };
        let Some(p) = svc.nodes(xml).ready().cloned() else {
            return what_if.map(|w| TreeOverlay {
                what_if: Some(w),
                ..Default::default()
            });
        };
        let mut o = TreeOverlay {
            heat_color: match self.heat {
                Heat::Defence => LIFE,
                _ => take_color(),
            },
            what_if,
            ..Default::default()
        };
        let pick = |n: &NodeGain| {
            let (d, e) = gains(n, &p.base);
            match self.heat {
                Heat::Damage => d,
                Heat::Defence => e,
                Heat::Off => 0.0,
            }
        };
        let max = p.nodes.iter().map(&pick).fold(0.0_f64, f64::max);
        for n in &p.nodes {
            let (d, e) = gains(n, &p.base);
            if d.abs() > 0.05 || e.abs() > 0.05 {
                o.notes
                    .insert(n.id, fmt2(s.power_note_fmt, signed_pct(d), signed_pct(e)));
            }
            let v = pick(n);
            if max > 0.0 && v > 0.0 {
                o.heat.insert(n.id, (v / max).sqrt() as f32);
            }
        }
        if let Some(id) = self.hover.or(self.plan) {
            o.plan = p
                .paths
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.nodes.iter().copied().collect());
        }
        Some(o)
    }
}

/// A line of changes between two calculations: damage, effective hit pool and what
/// else moved.
pub(super) fn delta_chips(ui: &mut Ui, s: &Bt, new: &Stats, base: &Stats) {
    let mut chips: Vec<(String, f64)> = Vec::new();
    if let Some(d) = pct_change(new.dps, base.dps).filter(|d| d.abs() >= 0.05) {
        chips.push((format!("{} {}", signed_pct(d), s.power_dmg), d));
    }
    if let Some(e) = pct_change(new.ehp, base.ehp).filter(|e| e.abs() >= 0.05) {
        chips.push((format!("{} {}", signed_pct(e), s.power_ehp), e));
    }
    for (label, a, b) in [
        (s.life, new.life, base.life),
        (s.energy_shield, new.es, base.es),
        (s.mana, new.mana, base.mana),
        (s.spirit, new.spirit, base.spirit),
        (s.armour, new.armour, base.armour),
        (s.evasion, new.evasion, base.evasion),
        (s.strength, new.str, base.str),
        (s.dexterity, new.dex, base.dex),
        (s.intelligence, new.int, base.int),
    ] {
        let d = a - b;
        if d.abs() >= 0.5 {
            chips.push((format!("{d:+.0} {label}").replace('-', "−"), d));
        }
    }
    for (label, a, b) in [
        (s.fire, new.fire, base.fire),
        (s.cold, new.cold, base.cold),
        (s.lightning, new.lightning, base.lightning),
        (s.chaos, new.chaos, base.chaos),
    ] {
        let d = a - b;
        if d.abs() >= 0.5 {
            chips.push((format!("{d:+.0}% {label}").replace('-', "−"), d));
        }
    }
    if chips.is_empty() {
        ui.label(RichText::new(s.whatif_same).size(12.0).color(skin().text_faint));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        for (text, d) in chips {
            let c = gain_color(d);
            super::pill(
                ui,
                &text,
                semibold(12.0),
                c,
                c.gamma_multiply(0.10),
                c.gamma_multiply(0.35),
                vec2(8.0, 3.0),
            );
        }
    });
}

/// The "what if" strip: what the changes made on the tree do to the build.
fn what_if_panel(ui: &mut Ui, s: &Bt, svc: &EngineService, xml: &Arc<str>, view: &mut PowerView) {
    Frame::new()
        .fill(take_color().gamma_multiply(0.05))
        .stroke(Stroke::new(1.0, take_color().gamma_multiply(0.3)))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if view.actions.is_empty() {
                ui.label(RichText::new(s.whatif_hint).size(12.0).color(skin().text_dim));
                return;
            }
            let poll = view.result(svc, xml);
            ui.horizontal(|ui| {
                let (taken, refunded) = (
                    view.actions.iter().filter(|a| a.alloc).count(),
                    view.actions.iter().filter(|a| !a.alloc).count(),
                );
                ui.label(sb(fmt2(s.whatif_changes_fmt, taken, refunded), 13.0).color(skin().text));
                if let Some((_, r)) = &view.last {
                    ui.label(
                        RichText::new(fmt2(s.whatif_points_fmt, r.used_before, r.used))
                            .size(12.0)
                            .color(skin().text_faint),
                    );
                }
                if matches!(poll, Poll::Waiting) {
                    ui.add(egui::Spinner::new().size(13.0).color(accent()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, s.whatif_reset).clicked() {
                        view.actions.clear();
                    }
                    if ghost_button(ui, s.whatif_undo).clicked() {
                        view.actions.pop();
                    }
                });
            });
            ui.add_space(6.0);
            match (&poll, &view.last) {
                (Poll::Failed(e), _) => {
                    ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
                }
                (_, Some((_, r))) => delta_chips(ui, s, &r.stats, &r.base),
                _ => running(ui, s.power_running),
            }
        });
}

/// The best amulet anoints, by damage and by effective hit pool.
fn anoint_card(ui: &mut Ui, s: &Bt, icons: &Icons, svc: &EngineService, xml: &Arc<str>) {
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        caption(ui, s.anoint_title);
        ui.label(RichText::new(s.anoint_hint).size(12.0).color(skin().text_faint));
        ui.add_space(8.0);
        let a: Arc<Anoints> = match svc.anoints(xml) {
            Poll::Waiting => return running(ui, s.anoint_running),
            Poll::Failed(e) => {
                ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
                return;
            }
            Poll::Ready(a) => a,
        };
        let gain = |st: &Stats| {
            (
                pct_change(st.dps, a.base.dps).unwrap_or(0.0),
                pct_change(st.ehp, a.base.ehp).unwrap_or(0.0),
            )
        };
        if let Some(cur) = &a.current {
            let (d, e) = gain(&a.with_current);
            ui.label(
                RichText::new(fmt2(
                    s.anoint_now_fmt,
                    gt::passive(cur),
                    format!("{} {} · {} {}", signed_pct(d), s.power_dmg, signed_pct(e), s.power_ehp),
                ))
                .size(12.0)
                .color(skin().text_dim),
            );
            ui.add_space(6.0);
        } else if !a.amulet {
            ui.label(RichText::new(s.anoint_no_amulet).size(12.0).color(skin().text_faint));
            ui.add_space(6.0);
        }
        let top = |damage: bool| -> Vec<(u32, &str, f64, f64)> {
            let mut v: Vec<(u32, &str, f64, f64)> = a
                .nodes
                .iter()
                .map(|n| {
                    let (d, e) = gain(&n.stats);
                    if damage {
                        (n.id, n.name.as_str(), d, e)
                    } else {
                        (n.id, n.name.as_str(), e, d)
                    }
                })
                .filter(|r| r.2 > 0.05)
                .collect();
            v.sort_by(|x, y| y.2.total_cmp(&x.2));
            v.truncate(6);
            v
        };
        let gap = 12.0;
        let wide = ui.available_width() > 720.0;
        let w = if wide {
            (ui.available_width() - gap) / 2.0
        } else {
            ui.available_width()
        };
        let column = |ui: &mut Ui, title: &str, rows: &[(u32, &str, f64, f64)], other: &str| {
            ui.vertical(|ui| {
                ui.set_width(w);
                ui.label(sb(title.to_uppercase(), 11.0).color(skin().text_faint));
                ui.add_space(4.0);
                if rows.is_empty() {
                    ui.label(RichText::new(s.power_none).size(12.0).color(skin().text_faint));
                }
                ui.spacing_mut().item_spacing.y = 3.0;
                let best = rows.first().map_or(0.0, |r| r.2);
                for &(id, name, main, second) in rows {
                    anoint_row(ui, icons, id, name, main, second, other, best);
                }
            });
        };
        let (dmg, def) = (top(true), top(false));
        if wide {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                column(ui, s.power_by_damage, &dmg, s.power_ehp);
                column(ui, s.power_by_defence, &def, s.power_dmg);
            });
        } else {
            column(ui, s.power_by_damage, &dmg, s.power_ehp);
            ui.add_space(gap);
            column(ui, s.power_by_defence, &def, s.power_dmg);
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(fmt1(s.anoint_checked_fmt, a.nodes.len()))
                .size(11.0)
                .color(skin().text_faint),
        );
    });
}

/// One notable to anoint: picture, name, the gain it is ranked by and the other one.
#[allow(clippy::too_many_arguments)]
fn anoint_row(ui: &mut Ui, icons: &Icons, id: u32, name: &str, main: f64, second: f64, other: &str, best: f64) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let painter = ui.painter();
    painter.rect(
        rect.shrink2(vec2(0.0, 1.0)),
        CornerRadius::same(R_SM),
        lerp_color(skin().bg1, skin().bg3, h * 0.7),
        Stroke::new(1.0, skin().border_soft),
        StrokeKind::Inside,
    );
    if best > 0.0 {
        let line = egui::Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.bottom() - 4.0),
            vec2((rect.width() - 16.0) * (main / best).clamp(0.0, 1.0) as f32, 2.0),
        );
        painter.rect_filled(line, CornerRadius::same(1), gain_color(main).gamma_multiply(0.55));
    }
    let pic = egui::Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y - 1.0), vec2(28.0, 28.0));
    if !super::tree::node_art(ui, pic, icons, id) {
        ui.painter().circle(
            pic.center(),
            7.0,
            accent().gamma_multiply(0.15),
            Stroke::new(1.2, accent().gamma_multiply(0.7)),
        );
    }
    let painter = ui.painter();
    let main_g = painter.layout_no_wrap(signed_pct(main), semibold(13.5), gain_color(main));
    let right = rect.right() - 10.0;
    let mut left_of = right - main_g.size().x;
    painter.galley(
        pos2(left_of, rect.center().y - main_g.size().y / 2.0 - 1.0),
        main_g,
        gain_color(main),
    );
    if second.abs() >= 0.05 {
        let g = painter.layout_no_wrap(
            format!("{} {other}", signed_pct(second)),
            egui::FontId::proportional(11.0),
            gain_color(second).gamma_multiply(0.85),
        );
        left_of -= g.size().x + 10.0;
        painter.galley(pos2(left_of, rect.center().y - g.size().y / 2.0), g, gain_color(second));
    }
    let x = rect.left() + 42.0;
    let name_g = truncated(ui, gt::passive(name), semibold(12.5), accent_hi(), left_of - 8.0 - x);
    ui.painter().galley(
        pos2(x, rect.center().y - name_g.size().y / 2.0 - 1.0),
        name_g,
        accent_hi(),
    );
    let tree = valtrix_build::data::passive_tree();
    if let Some(n) = tree.node(id) {
        resp.on_hover_ui(|ui| {
            ui.set_max_width(320.0);
            ui.label(sb(gt::passive(tree.name(n)), 13.0).color(accent_hi()));
            for line in tree.stats(n) {
                ui.add(egui::Label::new(RichText::new(gt::stat(line)).size(12.0).color(skin().text_dim)).wrap());
            }
        });
    }
}

pub(super) fn show(ui: &mut Ui, s: &Bt, icons: &Icons, svc: &EngineService, xml: &Arc<str>, view: &mut PowerView) {
    view.hover = None;
    anoint_card(ui, s, icons, svc, xml);
    ui.add_space(14.0);
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            caption(ui, s.power_title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                segmented(
                    ui,
                    &mut view.heat,
                    &[
                        (Heat::Damage, s.heat_damage),
                        (Heat::Defence, s.heat_defence),
                        (Heat::Off, s.heat_off),
                    ],
                );
                ui.add_space(6.0);
                ui.label(RichText::new(s.heat_label).size(12.0).color(skin().text_faint));
                ui.add_space(14.0);
                crate::widgets::toggle(ui, &mut view.what_if, s.whatif_toggle).on_hover_text(s.whatif_tip);
            });
        });
        ui.label(RichText::new(s.power_hint).size(12.0).color(skin().text_faint));
        ui.add_space(10.0);
        if view.what_if {
            what_if_panel(ui, s, svc, xml, view);
            ui.add_space(10.0);
        }
        match svc.nodes(xml) {
            Poll::Waiting => running(ui, s.power_running),
            Poll::Failed(e) => {
                ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
            }
            Poll::Ready(p) => {
                let dmg = best(&p, |g| gains(g, &p.base).0 / g.dist.max(1) as f64, 5);
                let def = best(&p, |g| gains(g, &p.base).1 / g.dist.max(1) as f64, 5);
                let gap = 12.0;
                let wide = ui.available_width() > 720.0;
                let w = if wide {
                    (ui.available_width() - gap) / 2.0
                } else {
                    ui.available_width()
                };
                let mut column = |ui: &mut Ui, title: &str, list: &[&NodeGain], damage: bool| {
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.label(sb(title.to_uppercase(), 11.0).color(skin().text_faint));
                        ui.add_space(4.0);
                        if list.is_empty() {
                            ui.label(RichText::new(s.power_none).size(12.0).color(skin().text_faint));
                        }
                        let top = best_per_point(list, &p, damage);
                        ui.spacing_mut().item_spacing.y = 3.0;
                        for g in list {
                            let r = path_row(ui, s, icons, g, &p, damage, top, view.plan == Some(g.id));
                            if r.hovered() {
                                view.hover = Some(g.id);
                            }
                            if r.clicked() {
                                view.plan = if view.plan == Some(g.id) { None } else { Some(g.id) };
                            }
                        }
                    });
                };
                if wide {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;
                        column(ui, s.power_by_damage, &dmg, true);
                        column(ui, s.power_by_defence, &def, false);
                    });
                } else {
                    column(ui, s.power_by_damage, &dmg, true);
                    ui.add_space(gap);
                    column(ui, s.power_by_defence, &def, false);
                }
            }
        }
    });
}

/// A spinner with a line of text.
pub(super) fn running(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(14.0).color(accent()));
        ui.label(RichText::new(text).size(12.0).color(skin().text_dim));
    });
}

/// The list's biggest gain per point: the full length of the rows' bars.
pub(super) fn best_per_point(list: &[&NodeGain], p: &NodePower, damage: bool) -> f64 {
    list.iter()
        .map(|g| {
            let (d, e) = gains(g, &p.base);
            (if damage { d } else { e }) / g.dist.max(1) as f64
        })
        .fold(0.0, f64::max)
}

/// One path: the passive's picture and name, points, the gain it is ranked by (and per
/// point, also as a bar against `top`), the other gain.
#[allow(clippy::too_many_arguments)]
pub(super) fn path_row(
    ui: &mut Ui,
    s: &Bt,
    icons: &Icons,
    g: &NodeGain,
    p: &NodePower,
    damage: bool,
    top: f64,
    pinned: bool,
) -> egui::Response {
    let (d, e) = gains(g, &p.base);
    let (main, other, other_label) = if damage {
        (d, e, s.power_ehp)
    } else {
        (e, d, s.power_dmg)
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 47.0), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered() || pinned, 0.12);
    let col = if damage { take_color() } else { LIFE };
    let painter = ui.painter();
    painter.rect(
        rect.shrink2(vec2(0.0, 1.5)),
        CornerRadius::same(R_SM),
        lerp_color(skin().bg1, skin().bg3, h * 0.7),
        Stroke::new(1.0, lerp_color(skin().border_soft, col.gamma_multiply(0.7), h)),
        StrokeKind::Inside,
    );
    // Gain per point against the best row: a line along the bottom edge.
    if top > 0.0 {
        let k = ((main / g.dist.max(1) as f64) / top).clamp(0.0, 1.0) as f32;
        let line = egui::Rect::from_min_size(
            pos2(rect.left() + 8.0, rect.bottom() - 5.0),
            vec2((rect.width() - 16.0) * k, 2.0),
        );
        painter.rect_filled(
            line,
            CornerRadius::same(1),
            gain_color(main).gamma_multiply(0.5 + 0.3 * h),
        );
    }
    let pic = egui::Rect::from_center_size(pos2(rect.left() + 23.0, rect.center().y - 1.0), vec2(32.0, 32.0));
    if !super::tree::node_art(ui, pic, icons, g.id) {
        ui.painter().circle(
            pic.center(),
            8.0,
            col.gamma_multiply(0.15),
            Stroke::new(1.2, col.gamma_multiply(0.7)),
        );
    }
    let painter = ui.painter();
    let name_color = match g.kind.as_str() {
        "Keystone" => accent2(),
        "Notable" => accent_hi(),
        _ => skin().text,
    };
    // Gain on the right.
    let main_g = painter.layout_no_wrap(signed_pct(main), semibold(14.0), gain_color(main));
    let per = fmt1(s.per_point_fmt, signed_pct(main / g.dist.max(1) as f64));
    let per_g = painter.layout_no_wrap(per, egui::FontId::proportional(11.0), skin().text_faint);
    let right = rect.right() - 10.0;
    let col_w = main_g.size().x.max(per_g.size().x);
    painter.galley(
        pos2(right - main_g.size().x, rect.top() + 5.0),
        main_g.clone(),
        gain_color(main),
    );
    painter.galley(
        pos2(right - per_g.size().x, rect.bottom() - 9.0 - per_g.size().y),
        per_g,
        skin().text_faint,
    );
    let x = rect.left() + 46.0;
    let room = right - col_w - 10.0 - x;
    let name = truncated(ui, gt::passive(&g.name), semibold(12.5), name_color, room);
    let painter = ui.painter();
    painter.galley(pos2(x, rect.top() + 5.0), name, name_color);
    let font = egui::FontId::proportional(11.0);
    let cost = painter.text(
        pos2(x, rect.bottom() - 9.0),
        egui::Align2::LEFT_BOTTOM,
        fmt1(s.points_cost_fmt, g.dist),
        font.clone(),
        skin().text_faint,
    );
    if other.abs() >= 0.05 {
        painter.text(
            pos2(cost.right(), rect.bottom() - 9.0),
            egui::Align2::LEFT_BOTTOM,
            format!("  ·  {} {other_label}", signed_pct(other)),
            font,
            gain_color(other).gamma_multiply(0.85),
        );
    }
    resp.on_hover_text(s.power_row_tip)
}

/// The best paths for defence, for the Defence tab.
pub(super) fn best_defence(p: &NodePower, n: usize) -> Vec<&NodeGain> {
    best(p, |g| gains(g, &p.base).1 / g.dist.max(1) as f64, n)
}
