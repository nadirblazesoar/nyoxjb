// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Quest rewards of a Path of Building build: the permanent bonuses its
//! configuration lists, the choices first (as poe.ninja's character page shows them).

use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use valtrix_build::Character;

use super::strings::Bt;
use super::*;
use crate::game_text as gt;

/// The card; nothing when the build says nothing about quests.
pub(super) fn quests_card(ui: &mut Ui, s: &Bt, ch: &Character) {
    if ch.quests.is_empty() {
        return;
    }
    let id = ui.make_persistent_id("build-quests-all");
    let mut all = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let chosen = ch.quests.iter().filter(|q| q.choice && !q.stats.is_empty()).count();
    let choices = ch.quests.iter().filter(|q| q.choice).count();
    ui.add_space(12.0);
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        let badge = format!("{chosen} / {choices}");
        section(ui, "build-quests", s.quests_title, Some(badge), false, |ui| {
            ui.add_space(6.0);
            segmented(ui, &mut all, &[(false, s.quests_choices), (true, s.quests_all)]);
            ui.add_space(8.0);
            let gap = 8.0;
            let cols = ((ui.available_width() + gap) / (250.0 + gap)).floor().max(1.0);
            let w = ((ui.available_width() + gap) / cols - gap).floor();
            let shown: Vec<_> = ch.quests.iter().filter(|q| all || q.choice).collect();
            for row in shown.chunks(cols as usize) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for q in row {
                        Frame::new()
                            .fill(skin().bg2)
                            .stroke(Stroke::new(1.0, skin().border_soft))
                            .corner_radius(CornerRadius::same(R_MD))
                            .inner_margin(Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(w - 20.0);
                                ui.set_min_height(54.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    let head = format!("{} · {}", q.act, q.area);
                                    ui.label(RichText::new(head).size(11.0).color(skin().text_faint));
                                    ui.label(sb(&q.info, 12.5).color(skin().text));
                                    if q.stats.is_empty() {
                                        let text = if q.choice { s.quest_none } else { s.quest_off };
                                        ui.label(RichText::new(text).size(12.0).color(WARN));
                                    }
                                    for line in &q.stats {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(gt::stat(line)).size(12.0).color(MOD_EXPLICIT),
                                            )
                                            .wrap(),
                                        );
                                    }
                                });
                            });
                    }
                });
                ui.add_space(gap - ui.spacing().item_spacing.y);
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(id, all));
}
