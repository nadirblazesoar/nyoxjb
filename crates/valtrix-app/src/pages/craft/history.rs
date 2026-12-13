//! Right column: the history log with undo / redo / reset / seed, and the currency
//! spent with poe.ninja prices.

use std::sync::Arc;

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_craft::craft::{Event, VaalOutcome};
use valtrix_craft::pool::base_pool;
use valtrix_craft::rng::Rng;
use valtrix_craft::{ItemStats, RolledMod, Simulator};
use valtrix_economy::Overview;
use valtrix_pricecheck::currency::{Currency, format_amount};

use super::card::{rarity_color, rarity_name, signed, tier_color};
use super::strings::Ct;
use crate::game_text as gt;
use crate::i18n::fmt1;
use crate::theme::*;
use crate::widgets::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Undo,
    Redo,
}

/// A click on a shortcut in the card's title row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyAction {
    /// Record a new combination for it.
    Record(Shortcut),
    /// Back to the default (right click).
    Reset(Shortcut),
}

/// `keys`: the undo and redo combinations; `recording`: the one waiting for keys.
pub fn history_card(
    ui: &mut Ui,
    s: &Ct,
    sim: Option<&mut Simulator>,
    keys: [&str; 2],
    recording: Option<Shortcut>,
) -> Option<KeyAction> {
    let mut action = None;
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(sb(s.history, 15.0).color(skin().text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(which) = recording {
                    let name = if which == Shortcut::Undo { s.undo } else { s.redo };
                    ui.label(
                        RichText::new(format!("{name}: {}", s.key_press))
                            .size(11.0)
                            .color(accent_hi()),
                    );
                    return;
                }
                // Right to left: redo, separator, undo.
                for (which, key, tip) in [
                    (Shortcut::Redo, keys[1], s.key_redo_tip),
                    (Shortcut::Undo, keys[0], s.key_undo_tip),
                ] {
                    if let Some(a) = shortcut_chip(ui, which, key, tip) {
                        action = Some(a);
                    }
                    if which == Shortcut::Redo {
                        ui.label(RichText::new("/").size(11.0).color(skin().text_faint));
                    }
                }
            });
        });
        ui.add_space(8.0);
        let Some(sim) = sim else {
            ui.label(RichText::new(s.no_history).size(12.0).color(skin().text_faint));
            return;
        };
        // Two short rows so the Russian labels fit a narrow column.
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if ui
                .add_enabled_ui(sim.can_undo(), |ui| ghost_button(ui, s.undo))
                .inner
                .clicked()
            {
                sim.undo();
            }
            if ui
                .add_enabled_ui(sim.can_redo(), |ui| ghost_button(ui, s.redo))
                .inner
                .clicked()
            {
                sim.redo();
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if ui
                .add_enabled_ui(sim.can_undo(), |ui| ghost_button(ui, s.reset))
                .inner
                .clicked()
            {
                sim.reset();
            }
            if icon_text_button(ui, Icon::Refresh, s.new_seed, false)
                .on_hover_text(s.seed_tip)
                .clicked()
            {
                sim.reseed(Rng::time_seed());
            }
            ui.add(
                egui::Label::new(
                    RichText::new(fmt1(s.seed_fmt, format!("{:08x}", sim.seed() as u32)))
                        .monospace()
                        .size(11.0)
                        .color(skin().text_faint),
                )
                .wrap_mode(egui::TextWrapMode::Extend),
            )
            .on_hover_text(s.seed_tip);
        });
        ui.add_space(8.0);
        let mut jump = None;
        egui::ScrollArea::vertical()
            .id_salt("craft-history")
            .max_height(380.0)
            .auto_shrink([false, true])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                let cursor = sim.cursor();
                let mut before = None;
                for (i, step) in sim.steps().iter().enumerate() {
                    let score = ItemStats::of(&step.item);
                    let score = score.metric().map(|_| score.score());
                    let row = step_row(ui, s, i, step, (score, before), i == cursor, i > cursor);
                    before = score;
                    if row.clicked() {
                        jump = Some(i);
                    }
                }
            });
        if let Some(i) = jump {
            sim.goto(i);
        }
    });
    action
}

/// A shortcut in the title row: click to record a new one, right click for the default.
fn shortcut_chip(ui: &mut Ui, which: Shortcut, key: &str, tip: &str) -> Option<KeyAction> {
    let id = ui.scope_id().with(("shortcut", which as u8));
    let hovered = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let color = if hovered { accent_hi() } else { skin().text_faint };
    let resp = ui
        .add(egui::Label::new(RichText::new(key).size(11.0).color(color)).sense(Sense::click()))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip);
    ui.ctx().data_mut(|d| d.insert_temp(id, resp.hovered()));
    if resp.clicked() {
        Some(KeyAction::Record(which))
    } else if resp.secondary_clicked() {
        Some(KeyAction::Reset(which))
    } else {
        None
    }
}

fn step_row(
    ui: &mut Ui,
    s: &Ct,
    i: usize,
    step: &valtrix_craft::sim::Step,
    (score, before): (Option<f64>, Option<f64>),
    current: bool,
    undone: bool,
) -> egui::Response {
    let bg = ui.painter().add(egui::Shape::Noop);
    let alpha = if undone { 0.45 } else { 1.0 };
    let inner = ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        ui.add_space(3.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            let title = match step.action {
                Some(a) if step.times > 1 => format!("{} × {}", gt::name(a.name()), step.times),
                Some(a) => gt::name(a.name()).to_owned(),
                None => s.hist_start.to_owned(),
            };
            // The item's DPS / defence after the step and the change stay on the right.
            let mut right = LayoutJob::default();
            if let Some(v) = score {
                if let Some((d, c)) = before.and_then(|b| signed(v - b)) {
                    right.append(&d, 0.0, TextFormat::simple(semibold(11.0), c.gamma_multiply(alpha)));
                }
                let c = skin().text_dim.gamma_multiply(alpha);
                right.append(&format!("{v:.0}"), 6.0, TextFormat::simple(semibold(12.0), c));
            }
            let right = ui.fonts_mut(|f| f.layout_job(right));
            let row = ui.available_rect_before_wrap();
            let w = ui.available_width() - right.size().x - 14.0;
            let color = if current { accent_hi() } else { skin().text }.gamma_multiply(alpha);
            let resp = ui
                .allocate_ui_with_layout(vec2(w, 16.0), Layout::left_to_right(Align::Min), |ui| {
                    ui.add(egui::Label::new(sb(format!("{i}. {title}"), 12.0).color(color)).wrap());
                })
                .response;
            let at = pos2(row.right() - 8.0 - right.size().x, resp.rect.top() + 1.0);
            ui.painter().galley(at, right, color);
        });
        for e in &step.events {
            if let Some((text, color)) = event_line(s, &step.item, e) {
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.add(egui::Label::new(RichText::new(text).size(11.0).color(color.gamma_multiply(alpha))).wrap());
                });
            }
        }
        if step.action.is_none() {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                ui.label(
                    RichText::new(format!(
                        "{} · {}",
                        gt::name(step.item.base_name()),
                        rarity_name(s, step.item.rarity)
                    ))
                    .size(11.0)
                    .color(rarity_color(step.item.rarity).gamma_multiply(alpha)),
                );
            });
        }
        ui.add_space(3.0);
    });
    let rect = inner.response.rect;
    let resp = ui.interact(rect, ui.scope_id().with(("hist", i)), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    if current {
        p.set(
            bg,
            egui::Shape::rect_filled(rect, CornerRadius::same(R_SM), accent_lo().gamma_multiply(0.45)),
        );
        let bar = Rect::from_min_size(
            pos2(rect.left() + 1.0, rect.top() + 5.0),
            vec2(2.5, rect.height() - 10.0),
        );
        gradient_rect(p, bar, 1, 1.0);
    } else if h > 0.0 {
        p.set(
            bg,
            egui::Shape::rect_filled(rect, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h)),
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn mod_short(item: &valtrix_craft::CraftItem, m: &RolledMod) -> (String, egui::Color32) {
    let tier = m.id.and_then(|i| base_pool(item.base).tier(i));
    let text = gt::stat_string(m.text()).replace('\n', " / ");
    match tier {
        Some((t, n)) => (format!("T{t} {text}"), tier_color(t, n)),
        None => (text, skin().text_dim),
    }
}

fn event_line(s: &Ct, item: &valtrix_craft::CraftItem, e: &Event) -> Option<(String, egui::Color32)> {
    Some(match e {
        Event::Rarity(r) => (fmt1(s.ev_rarity_fmt, rarity_name(s, *r)), rarity_color(*r)),
        Event::Added(m) => {
            let (t, c) = mod_short(item, m);
            (format!("+ {t}"), lerp_color(c, OK, 0.25))
        }
        Event::Removed(m) => {
            let (t, _) = mod_short(item, m);
            (format!("− {t}"), DANGER.gamma_multiply(0.85))
        }
        Event::Rerolled(n) => (fmt1(s.ev_rerolled_fmt, n), skin().text_dim),
        Event::Fractured(m) => (
            format!("{}: {}", s.ev_fractured, gt::stat_string(m.text()).replace('\n', " / ")),
            MOD_FRACTURED,
        ),
        Event::Corrupted(o) => {
            let what = match o {
                VaalOutcome::NoChange => s.vaal_no_change,
                VaalOutcome::Enchant => s.vaal_enchant,
                VaalOutcome::Socket => s.vaal_socket,
                VaalOutcome::RerollAffixes => s.vaal_reroll,
            };
            (format!("{} — {what}", s.ev_corrupted), DANGER)
        }
        Event::Enchanted(m) => (format!("+ {}", gt::stat_string(m.text())), MOD_ENCHANT),
        Event::Socket => return None,
    })
}

/// Price of one item in exalted orbs, by its official name.
pub fn price_ex(prices: &[Arc<Overview>], name: &str) -> Option<f64> {
    if name == "Exalted Orb" {
        return Some(1.0);
    }
    prices.iter().find_map(|o| {
        let i = o.items.iter().find(|i| i.name == name)?;
        Some(i.value_div * o.ex_per_div)
    })
}

pub fn cost_card(ui: &mut Ui, s: &Ct, sim: Option<&Simulator>, prices: &[Arc<Overview>], loading: bool, league: &str) {
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(sb(s.spent, 15.0).color(skin().text));
        ui.add_space(8.0);
        let spent = sim.map(Simulator::spent).unwrap_or_default();
        if spent.is_empty() {
            ui.label(RichText::new(s.nothing_spent).size(12.0).color(skin().text_faint));
            return;
        }
        let mut total = 0.0;
        let mut missing = false;
        for (name, n) in &spent {
            let each = price_ex(prices, name);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
            let p = ui.painter();
            let left = format!("{n}× {}", gt::name(name));
            let right = match each {
                Some(v) => {
                    total += v * f64::from(*n);
                    format!("{} ex", format_amount(v * f64::from(*n)))
                }
                None => {
                    missing = true;
                    s.no_price.to_owned()
                }
            };
            let rg = p.layout_no_wrap(right, FontId::proportional(12.0), skin().text_dim);
            let mut job = egui::text::LayoutJob::single_section(
                left,
                egui::TextFormat::simple(FontId::proportional(12.0), skin().text),
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - rg.size().x - 8.0);
            let lg = ui.fonts_mut(|f| f.layout_job(job));
            let p = ui.painter();
            p.galley(pos2(rect.left(), rect.center().y - lg.size().y / 2.0), lg, skin().text);
            p.galley(
                pos2(rect.right() - rg.size().x, rect.center().y - rg.size().y / 2.0),
                rg,
                skin().text_dim,
            );
        }
        ui.add_space(4.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().line_segment(
            [r.left_center(), r.right_center()],
            Stroke::new(1.0, skin().border_soft),
        );
        ui.add_space(4.0);
        if prices.is_empty() {
            ui.label(RichText::new(s.prices_none).size(12.0).color(skin().text_faint));
            return;
        }
        let ex_per_div = prices.first().map_or(0.0, |o| o.ex_per_div);
        ui.horizontal(|ui| {
            ui.label(sb(s.total, 13.0).color(skin().text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                money(ui, &format_amount(total), Currency::Exalted, 15.0, skin().text, None);
            });
        });
        if ex_per_div > 0.0 {
            // A fixed-height row: a bare right-to-left layout would take all the height.
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 18.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                    money(
                        ui,
                        &format_amount(total / ex_per_div),
                        Currency::Divine,
                        12.5,
                        skin().text_dim,
                        None,
                    );
                },
            );
        }
        ui.add_space(4.0);
        let mut note = fmt1(s.prices_fmt, league);
        if loading {
            note = format!("{note} {}", s.prices_loading);
        } else if missing {
            note = format!("{note} {}", s.no_price_some);
        }
        ui.label(RichText::new(note).size(11.0).color(skin().text_faint));
    });
}
