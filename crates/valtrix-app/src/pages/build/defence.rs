//! Defence tab: the build's defences from the embedded Path of Building engine (with
//! the calculation options of the Conditions tab): effective hit pool, the biggest hit
//! survived per damage type with the weak spot, how damage is reduced, resistances
//! against the cap, recovery, and the passives that add the most effective hit pool.

use std::sync::Arc;

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_core::config::Language;

use super::power::running;
use super::strings::Bt;
use super::*;
use crate::engine::{EngineService, Poll};
use crate::icons::Icons;

/// Resistance cap without extra maximum resistance.
const RES_CAP: f64 = 75.0;

/// Returns the passive clicked in "what adds the most defence" (to show its path on
/// the Passives tab).
pub(super) fn show(
    ui: &mut Ui,
    s: &Bt,
    lang: Language,
    icons: &Icons,
    svc: &EngineService,
    xml: &Arc<str>,
) -> Option<u32> {
    let d = match svc.defence(xml) {
        Poll::Ready(d) => d,
        Poll::Waiting => {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                running(ui, s.def_running);
            });
            return None;
        }
        Poll::Failed(e) => {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
            });
            return None;
        }
    };
    let int = |v: f64| group_int(v, lang);
    let names = [s.physical, s.fire, s.cold, s.lightning, s.chaos];
    let colors = [PHYSICAL, FIRE, COLD, LIGHTNING, CHAOS];
    let weakest = (0..5)
        .filter(|&i| d.max_hit[i] > 0.0)
        .min_by(|&a, &b| d.max_hit[a].total_cmp(&d.max_hit[b]));

    // Headline numbers.
    let gap = 12.0;
    let w = ((ui.available_width() - gap * 2.0) / 3.0).max(160.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        tile(ui, w, s.ehp, &int(d.stats.ehp), s.def_ehp_tip, EVASION);
        let (weak_v, weak_c) = weakest.map_or(("—".to_owned(), skin().text), |i| {
            (format!("{} · {}", names[i], int(d.max_hit[i])), colors[i])
        });
        tile(ui, w, s.def_weak_spot, &weak_v, s.def_weak_tip, weak_c);
        let pool = d.stats.life + d.stats.es;
        let pool_text = if d.stats.es > 0.0 {
            format!("{} + {}", int(d.stats.life), int(d.stats.es))
        } else {
            int(pool)
        };
        tile(ui, w, s.def_pool, &pool_text, s.def_pool_tip, LIFE);
    });
    ui.add_space(gap);

    let wide = ui.available_width() > 760.0;
    let cw = if wide {
        (ui.available_width() - gap) / 2.0
    } else {
        ui.available_width()
    };
    // Cards side by side end at the same height.
    let pair = |name: &str, slot: usize| wide.then(|| Pair::new(name, slot));
    let hits = |ui: &mut Ui| {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().top();
            caption(ui, s.grp_max_hit);
            ui.label(RichText::new(s.def_max_hit_hint).size(12.0).color(skin().text_faint));
            ui.add_space(6.0);
            let max = d.max_hit.iter().copied().fold(1.0_f64, f64::max);
            for i in 0..5 {
                let weak = weakest == Some(i);
                let row = Bar {
                    label: names[i],
                    note: if weak { s.def_weak_spot } else { "" },
                    value: &int(d.max_hit[i]),
                    frac: d.max_hit[i] / max,
                    color: colors[i],
                    bad: weak,
                    tip: weak.then_some(s.def_weak_tip),
                };
                row.show(ui);
            }
            pad_to_pair(ui, pair("def-top", 0), top);
        });
    };
    let resists = |ui: &mut Ui| {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().top();
            caption(ui, s.grp_res);
            ui.add_space(6.0);
            let res = [d.stats.fire, d.stats.cold, d.stats.lightning, d.stats.chaos];
            for i in 0..4 {
                let v = res[i];
                let over = d.resist_over[i];
                let note = if over > 0.0 {
                    fmt1(s.overcap_fmt, num1(over))
                } else {
                    String::new()
                };
                let low = if i == 3 { v < 0.0 } else { v < RES_CAP };
                let row = Bar {
                    label: names[i + 1],
                    note: &note,
                    value: &format!("{}%", num1(v)),
                    frac: v / RES_CAP,
                    color: colors[i + 1],
                    bad: low,
                    tip: low.then_some(s.def_flag_tip),
                };
                row.show(ui);
            }
            pad_to_pair(ui, pair("def-top", 1), top);
        });
    };
    let mitigation = |ui: &mut Ui| {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().top();
            caption(ui, s.def_mitigation);
            ui.add_space(6.0);
            let rows = [
                (s.def_phys_reduction, d.phys_reduction, ARMOUR),
                (s.def_evade, d.evade, EVASION),
                (s.deflect, d.deflect, EVASION),
                (s.block, d.stats.block, skin().text),
                (s.def_spell_block, d.spell_block, skin().text),
            ];
            // Zero rows only for armour and evasion (the two every build has).
            for (i, (label, v, color)) in rows.into_iter().enumerate() {
                if i < 2 || v > 0.0 {
                    let row = Bar {
                        label,
                        note: "",
                        value: &format!("{}%", num1(v)),
                        frac: v / 100.0,
                        color,
                        bad: false,
                        tip: None,
                    };
                    row.show(ui);
                }
            }
            ui.add_space(12.0);
            caption(ui, s.grp_recovery);
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            for (label, v, c) in [
                (s.life_regen, d.life_regen, LIFE),
                (s.es_regen, d.es_regen, ES),
                (s.def_net_regen, d.net_regen, skin().text),
            ] {
                if v.abs() > 0.05 {
                    plain_row(ui, label, &fmt1(s.per_sec_fmt, num1(v)), c);
                }
            }
            for (label, v, c) in [
                (s.life, d.life_unreserved, LIFE),
                (s.mana, d.mana_unreserved, MANA),
                (s.spirit, d.spirit_unreserved, SPIRIT),
            ] {
                if v > 0.0 {
                    plain_row(ui, &fmt1(s.def_free_fmt, label), &int(v), c);
                }
            }
            pad_to_pair(ui, pair("def-bottom", 0), top);
        });
    };
    let mut picked = None;
    if wide {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            column(ui, cw, hits);
            column(ui, cw, resists);
        });
        ui.add_space(gap - ui.spacing().item_spacing.y);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            column(ui, cw, mitigation);
            column(ui, cw, |ui| {
                picked = improve_card(ui, s, icons, svc, xml, pair("def-bottom", 1));
            });
        });
    } else {
        hits(ui);
        ui.add_space(gap);
        resists(ui);
        ui.add_space(gap);
        mitigation(ui);
        ui.add_space(gap);
        picked = improve_card(ui, s, icons, svc, xml, None);
    }
    picked
}

fn column(ui: &mut Ui, w: f32, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.set_width(w);
        add(ui);
    });
}

/// "What adds the most effective hit pool": the best passive paths by EHP per point;
/// returns the clicked one.
fn improve_card(
    ui: &mut Ui,
    s: &Bt,
    icons: &Icons,
    svc: &EngineService,
    xml: &Arc<str>,
    pair: Option<Pair>,
) -> Option<u32> {
    let mut picked = None;
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        let top = ui.cursor().top();
        caption(ui, s.def_improve);
        ui.label(RichText::new(s.def_improve_hint).size(12.0).color(skin().text_faint));
        ui.add_space(4.0);
        match svc.nodes(xml) {
            Poll::Waiting => running(ui, s.power_running),
            Poll::Failed(e) => {
                ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
            }
            Poll::Ready(p) => {
                let list = super::power::best_defence(&p, 5);
                if list.is_empty() {
                    ui.label(RichText::new(s.power_none).size(12.0).color(skin().text_faint));
                }
                ui.spacing_mut().item_spacing.y = 3.0;
                let most = super::power::best_per_point(&list, &p, false);
                for g in list {
                    if super::power::path_row(ui, s, icons, g, &p, false, most, false).clicked() {
                        picked = Some(g.id);
                    }
                }
            }
        }
        pad_to_pair(ui, pair, top);
    });
    picked
}

/// A headline number in a small tinted tile.
fn tile(ui: &mut Ui, w: f32, label: &str, value: &str, tip: &str, color: Color32) {
    let (r, resp) = ui.allocate_exact_size(vec2(w, 66.0), Sense::hover());
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(R_LG),
        lerp_color(skin().bg2, color, 0.06),
        Stroke::new(1.0, lerp_color(skin().border_soft, color, 0.28)),
        StrokeKind::Inside,
    );
    p.text(
        pos2(r.left() + 16.0, r.top() + 12.0),
        Align2::LEFT_TOP,
        label.to_uppercase(),
        semibold(11.0),
        skin().text_faint,
    );
    p.text(
        pos2(r.left() + 16.0, r.bottom() - 9.0),
        Align2::LEFT_BOTTOM,
        value,
        semibold(22.0),
        lerp_color(color, skin().text, 0.15),
    );
    resp.on_hover_text(tip);
}

/// A row with a label, a quiet note, the value and a bar under them.
struct Bar<'a> {
    label: &'a str,
    note: &'a str,
    value: &'a str,
    /// Filled part of the bar, 0..1.
    frac: f64,
    color: Color32,
    /// The value in the danger colour.
    bad: bool,
    tip: Option<&'a str>,
}

impl Bar<'_> {
    fn show(&self, ui: &mut Ui) {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let p = ui.painter();
        let y = rect.top() + 10.0;
        p.text(
            pos2(rect.left(), y),
            Align2::LEFT_CENTER,
            self.label,
            FontId::proportional(12.5),
            skin().text_dim,
        );
        let value_color = if self.bad {
            DANGER
        } else {
            lerp_color(self.color, skin().text, 0.35)
        };
        let v = p.text(
            pos2(rect.right(), y),
            Align2::RIGHT_CENTER,
            self.value,
            semibold(13.5),
            value_color,
        );
        if !self.note.is_empty() {
            p.text(
                pos2(v.left() - 8.0, y + 0.5),
                Align2::RIGHT_CENTER,
                self.note,
                FontId::proportional(11.0),
                if self.bad {
                    DANGER.gamma_multiply(0.8)
                } else {
                    skin().text_faint
                },
            );
        }
        let track = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 9.0), vec2(rect.width(), 6.0));
        p.rect_filled(track, CornerRadius::same(3), skin().bg0);
        let frac = self.frac.clamp(0.0, 1.0) as f32;
        if frac > 0.0 {
            let fill = Rect::from_min_size(track.min, vec2((track.width() * frac).max(6.0), 6.0));
            p.rect_filled(fill, CornerRadius::same(3), self.color.gamma_multiply(0.85));
        }
        if let Some(tip) = self.tip {
            resp.on_hover_text(tip);
        }
    }
}

fn plain_row(ui: &mut Ui, label: &str, value: &str, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    let p = ui.painter();
    p.circle_filled(pos2(r.left() + 3.0, r.center().y), 2.6, color);
    p.text(
        pos2(r.left() + 12.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(12.5),
        skin().text_dim,
    );
    p.text(
        r.right_center(),
        Align2::RIGHT_CENTER,
        value,
        semibold(13.0),
        lerp_color(color, skin().text, 0.35),
    );
}
