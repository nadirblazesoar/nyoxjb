// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Conditions tab: Path of Building's calculation options for the build (is the enemy a
//! boss, charges, Onslaught, enemy ailments…) as switches. A change recalculates the
//! skills, defences and passives with the embedded engine; the build file is not
//! changed and the changes last for the session. The common options have names in the
//! interface language; the others are listed with Path of Building's (English) labels.

use std::sync::Arc;

use egui::{Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_core::config::Language;
use valtrix_pobcalc::{ConfigOption, ConfigValue};

use super::engine::{gain_color, pct_change, signed_pct};
use super::power::running;
use super::strings::Bt;
use super::*;
use crate::engine::{EngineService, Poll};

/// The common options, in this order, with their names.
fn common(s: &Bt) -> [(&'static str, &'static str); 17] {
    [
        ("enemyIsBoss", s.cond_boss),
        ("usePowerCharges", s.cond_power),
        ("useFrenzyCharges", s.cond_frenzy),
        ("useEnduranceCharges", s.cond_endurance),
        ("buffOnslaught", s.cond_onslaught),
        ("conditionFullLife", s.cond_full_life),
        ("conditionLowLife", s.cond_low_life),
        ("conditionEnemyShocked", s.cond_shocked),
        ("conditionEnemyElectrocuted", s.cond_electrocuted),
        ("conditionEnemyIgnited", s.cond_ignited),
        ("conditionEnemyChilled", s.cond_chilled),
        ("conditionEnemyFrozen", s.cond_frozen),
        ("conditionEnemyPoisoned", s.cond_poisoned),
        ("conditionEnemyBleeding", s.cond_bleeding),
        ("conditionEnemyArmourBroken", s.cond_armour_broken),
        ("conditionEnemyHeavyStunned", s.cond_heavy_stunned),
        ("conditionEnemyDazed", s.cond_dazed),
    ]
}

/// Names of the boss list's values.
fn boss_label(s: &Bt, val: &str) -> Option<&'static str> {
    Some(match val {
        "None" => s.boss_none,
        "Boss" => s.boss_standard,
        "Pinnacle" => s.boss_pinnacle,
        "Uber" => s.boss_uber,
        _ => return None,
    })
}

pub(super) fn show(ui: &mut Ui, s: &Bt, lang: Language, svc: &EngineService, xml: &Arc<str>) {
    let changes = svc.config_changes(xml);
    // What the changes do to the main skill and the defences.
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            caption(ui, s.cond_title);
            if !changes.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ghost_button(ui, s.cond_reset).clicked() {
                        svc.reset_config(xml);
                    }
                });
            }
        });
        ui.label(RichText::new(s.cond_hint).size(12.0).color(skin().text_faint));
        ui.add_space(8.0);
        match (svc.defence_plain(xml), svc.defence(xml)) {
            (Poll::Ready(a), Poll::Ready(b)) => {
                let w = (ui.available_width() - 12.0) / 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    effect(
                        ui,
                        w,
                        accent_hi(),
                        s.cond_main_dps,
                        compact(b.stats.dps),
                        pct_change(b.stats.dps, a.stats.dps),
                    );
                    effect(
                        ui,
                        w,
                        EVASION,
                        s.ehp,
                        group_int(b.stats.ehp, lang),
                        pct_change(b.stats.ehp, a.stats.ehp),
                    );
                });
            }
            (Poll::Failed(e), _) | (_, Poll::Failed(e)) => {
                ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
            }
            _ => running(ui, s.cond_running),
        }
    });
    ui.add_space(12.0);

    let options = match svc.config(xml) {
        Poll::Ready(o) => o,
        Poll::Waiting => {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                running(ui, s.cond_running);
            });
            return;
        }
        Poll::Failed(e) => {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(fmt1(s.engine_failed_fmt, e)).size(12.0).color(DANGER));
            });
            return;
        }
    };
    let common = common(s);
    let changed = |var: &str| changes.iter().any(|(v, _)| v == var);

    let list: Vec<(&ConfigOption, &str)> = common
        .iter()
        .filter_map(|(var, label)| options.iter().find(|o| o.var == *var).map(|o| (o, *label)))
        .collect();
    // The character's own state and the enemy's, side by side.
    let (enemy, own): (Vec<_>, Vec<_>) = list
        .into_iter()
        .partition(|(o, _)| o.var.to_ascii_lowercase().contains("enemy"));
    let groups: Vec<(&str, Vec<(&ConfigOption, &str)>)> = [(s.cond_you, own), (s.cond_enemy, enemy)]
        .into_iter()
        .filter(|(_, l)| !l.is_empty())
        .collect();
    if groups.is_empty() {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            caption(ui, s.cond_common);
            ui.label(RichText::new(s.cond_none).size(12.0).color(skin().text_faint));
        });
    } else {
        let gap = 12.0;
        let cols = if ui.available_width() > 640.0 { groups.len() } else { 1 };
        let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
        ui.spacing_mut().item_spacing.y = gap;
        for line in groups.chunks(cols) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (slot, (title, list)) in line.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        card(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let top = ui.cursor().top();
                            ui.spacing_mut().item_spacing.y = 4.0;
                            caption(ui, title);
                            ui.add_space(4.0);
                            for (o, label) in list {
                                option(ui, s, svc, xml, o, label, changed(&o.var));
                            }
                            pad_to_pair(ui, (cols == 2).then(|| Pair::new("cond-cards", slot)), top);
                        });
                    });
                }
            });
        }
    }

    let others: Vec<&ConfigOption> = options
        .iter()
        .filter(|o| !common.iter().any(|(v, _)| *v == o.var))
        .collect();
    if !others.is_empty() {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            section(
                ui,
                "build-cond-others",
                s.cond_others,
                Some(others.len().to_string()),
                false,
                |ui| {
                    ui.label(RichText::new(s.cond_others_hint).size(12.0).color(skin().text_faint));
                    ui.add_space(6.0);
                    let mut last = "";
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for o in others {
                        if o.section != last {
                            last = &o.section;
                            ui.add_space(6.0);
                            ui.label(sb(o.section.to_uppercase(), 11.0).color(skin().text_faint));
                        }

                        option(ui, s, svc, xml, o, &o.label, changed(&o.var));
                    }
                },
            );
        });
    }
}

/// A number with its change against the build's own options.
fn effect(ui: &mut Ui, w: f32, color: Color32, label: &str, value: String, change: Option<f64>) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
    let p = ui.painter();
    p.rect(
        r,
        CornerRadius::same(R_MD),
        lerp_color(skin().bg1, color, 0.07),
        Stroke::new(1.0, lerp_color(skin().border_soft, color, 0.3)),
        StrokeKind::Inside,
    );
    p.text(
        pos2(r.left() + 14.0, r.top() + 10.0),
        Align2::LEFT_TOP,
        label.to_uppercase(),
        semibold(11.0),
        skin().text_faint,
    );
    let v = p.text(
        pos2(r.left() + 14.0, r.bottom() - 7.0),
        Align2::LEFT_BOTTOM,
        value,
        semibold(21.0),
        lerp_color(color, skin().text, 0.25),
    );
    if let Some(c) = change.filter(|c| c.abs() >= 0.05) {
        p.text(
            pos2(v.right() + 10.0, r.bottom() - 10.0),
            Align2::LEFT_BOTTOM,
            signed_pct(c),
            semibold(13.5),
            gain_color(c),
        );
    }
}

/// One option as a row: the name on the left, its switch or list on the right. A
/// switch flips on a click anywhere in the row; an option changed here has a dot.
fn option(ui: &mut Ui, s: &Bt, svc: &EngineService, xml: &Arc<str>, o: &ConfigOption, label: &str, changed: bool) {
    let w = ui.available_width();
    let check = o.kind == "check";
    let sense = if check { Sense::click() } else { Sense::hover() };
    let (rect, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
    let resp = ui.interact(rect, ui.make_persistent_id(("cond-row", &o.var)), sense);
    let h = anim(ui.ctx(), resp.id.with("h"), ui.rect_contains_pointer(rect), 0.12);
    let on = anim(ui.ctx(), resp.id.with("on"), check && o.on, 0.16);
    ui.painter().rect(
        rect,
        CornerRadius::same(R_SM),
        lerp_color(
            lerp_color(skin().bg1, skin().bg3, h * 0.5),
            lerp_color(skin().bg1, accent(), 0.14),
            on,
        ),
        Stroke::new(1.0, lerp_color(skin().border_soft, accent().gamma_multiply(0.5), on)),
        StrokeKind::Inside,
    );
    let control_w = if check { 34.0 } else { (w * 0.45).clamp(120.0, 200.0) };
    let control = Rect::from_min_max(
        pos2(rect.right() - 10.0 - control_w, rect.top() + 4.0),
        pos2(rect.right() - 10.0, rect.bottom() - 4.0),
    );
    let color = lerp_color(skin().text_dim, skin().text, on.max(h));
    let room = control.left() - rect.left() - 34.0;
    let g = truncated(ui, label, FontId::proportional(13.0), color, room);
    let (lw, cut) = (g.size().x, g.elided);
    let p = ui.painter();
    p.galley(pos2(rect.left() + 12.0, rect.center().y - g.size().y / 2.0), g, color);
    if changed {
        p.circle_filled(pos2(rect.left() + 22.0 + lw, rect.center().y), 3.0, WARN);
    }
    if check {
        // Painted over the row, which takes the click.
        let mut v = o.on;
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("cond-switch", &o.var))
                .max_rect(control)
                .layout(Layout::left_to_right(Align::Center)),
        );
        if toggle(&mut child, &mut v, "").changed() || resp.clicked() {
            svc.set_config(xml, &o.var, Some(ConfigValue::Check(!o.on)));
        }
    } else {
        let shown = |val: &str| -> String {
            if o.var == "enemyIsBoss"
                && let Some(l) = boss_label(s, val)
            {
                return l.to_owned();
            }
            o.options
                .iter()
                .find(|c| c.val == val)
                .map_or_else(|| val.to_owned(), |c| c.label.clone())
        };
        let mut value = o.value.clone();
        let choices: Vec<(String, String)> = o.options.iter().map(|c| (c.val.clone(), shown(&c.val))).collect();
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("cond-list", &o.var))
                .max_rect(control)
                .layout(Layout::left_to_right(Align::Center)),
        );
        dropdown(&mut child, &o.var, control_w, &mut value, &choices);
        if value != o.value {
            svc.set_config(xml, &o.var, Some(ConfigValue::List(value)));
        }
    }
    let resp = if check {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    match (cut, changed) {
        (true, true) => resp.on_hover_text(format!("{label}\n{}", s.cond_changed_one)),
        (true, false) => resp.on_hover_text(label),
        (false, true) => resp.on_hover_text(s.cond_changed_one),
        (false, false) => resp,
    };
}
