//! The wanted modifiers: what the craft is for. They mark the item's rows, give every
//! currency a chance to reach them and can stop a repeated Chaos Orb.

use egui::{Align2, CornerRadius, FontId, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use valtrix_core::config::Language;
use valtrix_craft::data::data;
use valtrix_craft::plan::{self, Goal, Repeated};
use valtrix_craft::pool::{Family, base_pool};
use valtrix_craft::{CraftItem, Side};

use super::database::matches;
use super::palette::family_label;
use super::strings::Ct;
use crate::game_text as gt;
use crate::i18n::{fmt1, fmt2};
use crate::theme::*;
use crate::widgets::*;

/// Uses after which a repeated currency gives up.
pub const MAX_REPEAT: u32 = 5000;

#[derive(Default)]
pub struct GoalState {
    pub goals: Vec<Goal>,
    /// Chaos Orbs repeat until one more goal is on the item.
    pub repeat: bool,
    pub last: Option<Repeated>,
    search: String,
}

impl GoalState {
    /// Drops what cannot roll on a new base.
    pub fn keep_for(&mut self, base: usize) {
        self.goals.retain(|g| g.family(base).is_some());
        self.last = None;
    }

    /// Adds a family with its best three tiers.
    pub fn add(&mut self, f: &Family) {
        if !self.goals.iter().any(|g| g.family == f.key && g.side == f.side) {
            self.goals.push(Goal {
                family: f.key.clone(),
                side: f.side,
                max_tier: 3.min(f.mods.len() as u32),
            });
        }
    }
}

/// `repeat`: with the "Chaos until goal" switch (the simulator's).
pub fn goal_card(ui: &mut Ui, s: &Ct, lang: Language, item: &CraftItem, st: &mut GoalState, repeat: bool) {
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(sb(s.goal_title, 15.0).color(skin().text));
            if !st.goals.is_empty() {
                let met = plan::goals_met(item, &st.goals);
                let color = if met == st.goals.len() { OK } else { skin().text_dim };
                ui.label(sb(format!("{met}/{}", st.goals.len()), 13.0).color(color));
            }
        });
        ui.add_space(4.0);
        if st.goals.is_empty() {
            ui.label(RichText::new(s.goal_hint).size(12.0).color(skin().text_faint));
            ui.add_space(4.0);
        }
        let mut remove = None;
        for (i, g) in st.goals.iter_mut().enumerate() {
            ui.push_id(("goal", i), |ui| {
                if goal_row(ui, s, item, g) {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            st.goals.remove(i);
        }
        if repeat && !st.goals.is_empty() {
            ui.add_space(4.0);
            toggle(ui, &mut st.repeat, s.goal_repeat).on_hover_text(fmt1(s.goal_repeat_tip_fmt, MAX_REPEAT));
            if let Some(r) = &st.last {
                let (text, color) = if r.reached {
                    (fmt1(s.goal_reached_fmt, r.uses), OK)
                } else {
                    (fmt1(s.goal_stopped_fmt, r.uses), WARN)
                };
                ui.label(RichText::new(text).size(12.0).color(color));
            }
            ui.add_space(4.0);
        }
        ui.add(
            egui::TextEdit::singleline(&mut st.search)
                .hint_text(s.goal_search)
                .desired_width(ui.available_width())
                .margin(vec2(8.0, 5.0)),
        );
        ui.add_space(4.0);
        let needle = st.search.trim().to_lowercase();
        let mut add = None;
        let list = base_pool(item.base).families.iter().filter(|f| {
            f.at_ilvl(item.ilvl).next().is_some()
                && !st.goals.iter().any(|g| g.family == f.key && g.side == f.side)
                && matches(f, &needle, lang)
        });
        ScrollArea::vertical()
            .id_salt("craft-goal-pool")
            .max_height(260.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut any = false;
                for f in list {
                    any = true;
                    if pool_row(ui, s, f) {
                        add = Some(f);
                    }
                }
                if !any {
                    ui.label(RichText::new(s.db_no_match).size(12.0).color(skin().text_faint));
                }
            });
        if let Some(f) = add {
            st.add(f);
        }
    });
}

/// One wanted modifier; true when its cross was clicked.
fn goal_row(ui: &mut Ui, s: &Ct, item: &CraftItem, g: &mut Goal) -> bool {
    let Some(f) = g.family(item.base) else {
        return true;
    };
    let met = g.met(item);
    let w = ui.available_width();
    let label = family_label(f);
    let galley = ui.painter().layout(
        label,
        FontId::proportional(12.0),
        if met { OK } else { skin().text },
        w - 18.0,
    );
    let (r, _) = ui.allocate_exact_size(vec2(w, galley.size().y + 2.0), Sense::hover());
    let p = ui.painter();
    let c = pos2(r.left() + 5.0, r.top() + 8.0);
    if met {
        p.circle_filled(c, 4.0, OK);
    } else {
        p.circle_stroke(c, 3.5, egui::Stroke::new(1.2, skin().text_faint));
    }
    p.galley(pos2(r.left() + 16.0, r.top()), galley, skin().text);
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let n = f.mods.len() as u32;
        let options: Vec<(u32, String)> = (1..=n)
            .map(|t| {
                let text = if t == 1 {
                    "T1".to_owned()
                } else {
                    fmt1(s.goal_tier_fmt, t)
                };
                (t, text)
            })
            .collect();
        dropdown(ui, "tier", w - 60.0, &mut g.max_tier, &options);
        remove = icon_button(ui, Icon::Close, false)
            .on_hover_text(s.goal_remove)
            .clicked();
    });
    ui.add_space(4.0);
    remove
}

fn pool_row(ui: &mut Ui, s: &Ct, f: &Family) -> bool {
    let label = family_label(f);
    let w = ui.available_width();
    let g = ui.painter().layout(
        label.clone(),
        FontId::proportional(12.0),
        egui::Color32::PLACEHOLDER,
        w - 30.0,
    );
    let (r, resp) = ui.allocate_exact_size(vec2(w, g.size().y + 8.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let color = lerp_color(skin().text_dim, skin().text, h);
    let p = ui.painter();
    if h > 0.0 {
        p.rect_filled(r, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
    }
    let side = Rect::from_center_size(pos2(r.left() + 11.0, r.center().y), vec2(15.0, 15.0));
    p.rect_filled(side, CornerRadius::same(4), skin().bg4);
    let mark = if f.side == Side::Prefix { "P" } else { "S" };
    p.text(side.center(), Align2::CENTER_CENTER, mark, semibold(11.0), accent_hi());
    p.galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, color);
    let best = gt::stat_string(data().m(f.mods[0]).render(&[]));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(fmt2(s.goal_add_tip_fmt, label, best))
        .clicked()
}
