// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Item database: pick a class and a base to see its properties, implicits and
//! requirements, then its full modifier pool at an item level — prefixes and
//! suffixes grouped by modifier family with every tier, and the equal-weight share.

use std::collections::HashSet;

use egui::{Align, Align2, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_core::config::Language;
use valtrix_craft::data::data;
use valtrix_craft::pool::{Family, base_pool};
use valtrix_craft::{Side, rules};

use super::card::{prop_lines, req_text, tier_color};
use super::palette::{family_label, pct};
use super::picker::{self, Picker};
use super::strings::{Ct, class_label, tag_label};
use crate::game_text as gt;
use crate::i18n::{fmt1, fmt2};
use crate::icons::Icons;
use crate::theme::*;
use crate::widgets::*;

pub struct DbState {
    pub pick: Picker,
    pub ilvl: u32,
    filter: String,
    /// Expanded families (`<side>:<family key>`).
    open: HashSet<String>,
}

impl DbState {
    pub fn new() -> Self {
        let pick = Picker::new("Body Armour");
        Self {
            pick,
            ilvl: 82,
            filter: String::new(),
            open: HashSet::new(),
        }
    }
}

/// Draws the tab; returns a base when "Craft this base" was clicked.
pub fn show(ui: &mut Ui, s: &Ct, lang: Language, icons: &Icons, st: &mut DbState) -> Option<usize> {
    if st.pick.base.is_none() {
        st.pick.base = data()
            .class_index(&st.pick.class)
            .and_then(|c| data().bases_of(c).map(|(i, _)| i).last());
    }
    let mut craft = None;
    let avail = ui.available_width();
    let gap = 12.0;
    let left_w = (avail * 0.3).clamp(220.0, 280.0);
    let left = |ui: &mut Ui, st: &mut DbState| {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(b) = picker::picker(ui, s, lang, icons, &mut st.pick, 520.0) {
                st.pick.base = Some(b);
            }
        });
    };
    let mut right = |ui: &mut Ui, st: &mut DbState| {
        if let Some(b) = st.pick.base {
            if base_card(ui, s, lang, icons, b, st.ilvl) {
                craft = Some(b);
            }
            ui.add_space(12.0);
            pool_card(ui, s, lang, b, st);
        }
    };
    if avail >= 720.0 {
        super::fixed_columns(ui, &[left_w, avail - left_w - gap], gap, |i, ui| {
            if i == 0 {
                left(ui, st);
            } else {
                right(ui, st);
            }
        });
    } else {
        left(ui, st);
        ui.add_space(gap);
        right(ui, st);
    }
    craft
}

fn base_card(ui: &mut Ui, s: &Ct, lang: Language, icons: &Icons, b: usize, ilvl: u32) -> bool {
    let d = data();
    let base = &d.bases[b];
    let mut craft = false;
    hero_card(ui, accent(), |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
            if !flat() {
                glow(ui.painter(), r.shrink(18.0), 14, accent(), 0.3);
            }
            picker::art(ui, icons, &base.name, r);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.label(sb(gt::name(&base.name), 20.0).color(skin().text));
                ui.label(
                    RichText::new(format!(
                        "{}  ·  {}",
                        class_label(d.class_of(b), lang),
                        fmt1(s.db_drop_fmt, base.drop_level)
                    ))
                    .size(12.5)
                    .color(accent_hi()),
                );
                let req = req_text(s, base.req);
                if !req.is_empty() {
                    ui.label(
                        RichText::new(format!("{} {req}", s.requires))
                            .size(12.0)
                            .color(skin().text_dim),
                    );
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if primary_button(ui, s.db_craft_this).clicked() {
                    craft = true;
                }
                ui.label(
                    RichText::new(fmt1(s.ilvl_fmt, ilvl))
                        .size(12.0)
                        .color(skin().text_faint),
                );
            });
        });
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            caption(ui, s.db_props);
            let props = prop_lines(s, &base.props);
            if props.is_empty() {
                ui.label(RichText::new(s.db_none).size(12.0).color(skin().text_faint));
            }
            for (k, v) in props {
                label_value(ui, &format!("{k}:"), &v);
            }
            let ui = &mut cols[1];
            caption(ui, s.db_implicits);
            if base.implicits.is_empty() {
                ui.label(RichText::new(s.db_none).size(12.0).color(skin().text_faint));
            }
            for &m in &base.implicits {
                let text = gt::stat_string(d.m(m).render(&[]));
                let text = if text.is_empty() { d.m(m).id.clone() } else { text };
                ui.add(egui::Label::new(RichText::new(text).size(12.5).color(MOD_IMPLICIT)).wrap());
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            ui.label(RichText::new(s.db_tags).size(11.0).color(skin().text_faint));
            for t in &base.tags {
                let tag = &d.tags[*t as usize];
                if tag != "default" {
                    chip(ui, tag, skin().text_dim, skin().bg3);
                }
            }
        });
    });
    craft
}

pub fn matches(f: &Family, needle: &str, lang: Language) -> bool {
    if needle.is_empty() {
        return true;
    }
    let d = data();
    family_label(f).to_lowercase().contains(needle)
        || f.tags()
            .iter()
            .any(|t| t.contains(needle) || tag_label(t, lang).to_lowercase().contains(needle))
        || f.mods.iter().any(|&m| {
            let def = d.m(m);
            def.name.to_lowercase().contains(needle)
                || def.text.to_lowercase().contains(needle)
                || (gt::lang() != valtrix_poe_data::trade_data::Lang::En
                    && gt::stat(&def.text).to_lowercase().contains(needle))
        })
}

fn pool_card(ui: &mut Ui, s: &Ct, lang: Language, b: usize, st: &mut DbState) {
    let pool = base_pool(b);
    let ilvl = st.ilvl;
    let total: usize = pool.families.iter().map(|f| f.at_ilvl(ilvl).count()).sum();
    let groups = pool
        .families
        .iter()
        .filter(|f| f.at_ilvl(ilvl).next().is_some())
        .count();
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(sb(s.db_pool_title, 15.0).color(skin().text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add(egui::DragValue::new(&mut st.ilvl).range(1..=100).speed(0.3));
                ui.label(RichText::new(s.ilvl).size(12.0).color(skin().text_dim));
                ui.add_space(8.0);
                ui.spacing_mut().slider_width = (ui.available_width() - 24.0).clamp(80.0, 260.0);
                ui.add(egui::Slider::new(&mut st.ilvl, 1..=100).show_value(false));
            });
        });
        ui.label(
            RichText::new(fmt1(&fmt2(s.db_pool_fmt, groups, total), st.ilvl))
                .size(12.0)
                .color(skin().text_faint),
        );
        ui.add_space(6.0);
        ui.add(
            egui::TextEdit::singleline(&mut st.filter)
                .hint_text(s.db_filter_hint)
                .desired_width(ui.available_width())
                .margin(vec2(8.0, 5.0)),
        );
        ui.add_space(8.0);
        let needle = st.filter.trim().to_lowercase();
        let mut any = false;
        for (side, label) in [(Side::Prefix, s.db_prefixes), (Side::Suffix, s.db_suffixes)] {
            let fams: Vec<&Family> = pool
                .families
                .iter()
                .filter(|f| f.side == side && matches(f, &needle, lang))
                .collect();
            if fams.is_empty() {
                continue;
            }
            any = true;
            caption(ui, &format!("{label} · {}", fams.len()));
            ui.add_space(2.0);
            for f in fams {
                family_row(ui, s, lang, f, ilvl, total, &mut st.open, true);
            }
            ui.add_space(8.0);
        }
        if !any {
            ui.label(RichText::new(s.db_no_match).size(12.0).color(skin().text_faint));
        }
        let des: Vec<&Family> = pool.desecrated.iter().filter(|f| matches(f, &needle, lang)).collect();
        if !des.is_empty() {
            section(
                ui,
                "craft-db-desecrated",
                s.db_desecrated,
                Some(des.len().to_string()),
                false,
                |ui| {
                    ui.label(RichText::new(s.db_desecrated_note).size(12.0).color(skin().text_faint));
                    ui.add_space(4.0);
                    for f in des {
                        family_row(ui, s, lang, f, ilvl, total, &mut st.open, false);
                    }
                },
            );
        }
        ui.add_space(8.0);
        ui.label(RichText::new(s.odds_note).size(11.0).color(WARN.gamma_multiply(0.85)));
        section(ui, "craft-db-unknowns", s.unknowns_title, None, false, |ui| {
            for u in &rules().unknowns {
                ui.add(egui::Label::new(RichText::new(format!("• {u}")).size(12.0).color(skin().text_dim)).wrap());
            }
            ui.add_space(4.0);
            ui.label(RichText::new(s.later_note).size(12.0).color(skin().text_faint));
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn family_row(
    ui: &mut Ui,
    s: &Ct,
    lang: Language,
    f: &Family,
    ilvl: u32,
    total: usize,
    open: &mut HashSet<String>,
    with_share: bool,
) {
    let key = format!("{:?}:{}:{}", f.side, f.desecrated, f.key);
    let is_open = open.contains(&key);
    let avail_tiers = f.at_ilvl(ilvl).count();
    let n = f.mods.len();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let o = anim(ui.ctx(), resp.id.with("o"), is_open, 0.16);
    let locked = avail_tiers == 0;
    let p = ui.painter();
    if h > 0.0 || o > 0.0 {
        p.rect_filled(
            rect,
            CornerRadius::same(R_SM),
            skin().bg3.gamma_multiply(h.max(o * 0.5)),
        );
    }
    // Chevron.
    let c = pos2(rect.left() + 10.0, rect.center().y);
    let dir = if is_open { vec2(0.0, 1.0) } else { vec2(1.0, 0.0) };
    let perp = vec2(-dir.y, dir.x);
    p.add(egui::Shape::line(
        vec![c - dir * 2.5 + perp * 4.0, c + dir * 2.5, c - dir * 2.5 - perp * 4.0],
        Stroke::new(1.4, lerp_color(skin().text_faint, accent(), o.max(h))),
    ));
    let label_color = if locked {
        skin().text_faint
    } else if f.desecrated {
        MOD_DESECRATED
    } else {
        MOD_EXPLICIT
    };
    let right_w = if with_share { 166.0 } else { 76.0 };
    let mut job = egui::text::LayoutJob::single_section(
        family_label(f),
        egui::TextFormat::simple(FontId::proportional(12.5), label_color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 24.0 - right_w);
    let g = ui.fonts_mut(|fo| fo.layout_job(job));
    let p = ui.painter();
    p.galley(
        pos2(rect.left() + 22.0, rect.center().y - g.size().y / 2.0),
        g,
        label_color,
    );
    let tiers = fmt2(s.db_tiers_fmt, avail_tiers, n);
    // Right-aligned against the share bar, so longer (Russian) labels grow leftwards.
    let tiers_x = if with_share {
        rect.right() - 90.0
    } else {
        rect.right() - 4.0
    };
    p.text(
        pos2(tiers_x, rect.center().y),
        Align2::RIGHT_CENTER,
        tiers,
        FontId::proportional(11.0),
        skin().text_faint,
    );
    if with_share && total > 0 && !locked {
        let share = avail_tiers as f64 / total as f64;
        let bar = Rect::from_min_max(
            pos2(rect.right() - 82.0, rect.center().y - 2.0),
            pos2(rect.right() - 42.0, rect.center().y + 2.0),
        );
        p.rect_filled(bar, CornerRadius::same(2), skin().bg4);
        let mut fill = bar;
        fill.set_width((bar.width() * (share * 4.0).min(1.0) as f32).max(2.0));
        gradient_rect(p, fill, 2, 0.9);
        p.text(
            pos2(rect.right() - 4.0, rect.center().y),
            Align2::RIGHT_CENTER,
            pct(share),
            semibold(11.0),
            skin().text,
        );
    }
    let resp = if with_share {
        resp.on_hover_text(s.db_share_tip)
    } else {
        resp
    };
    if resp.clicked() {
        if is_open {
            open.remove(&key);
        } else {
            open.insert(key.clone());
        }
    }
    if is_open || crate::devshot::expand_all() {
        egui::Frame::new()
            .fill(skin().bg1)
            .corner_radius(CornerRadius::same(R_SM))
            .inner_margin(egui::Margin {
                left: 22,
                right: 6,
                top: 4,
                bottom: 4,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 1.0;
                let tags: Vec<&str> = f.tags().iter().map(|t| tag_label(t, lang)).collect();
                if !tags.is_empty() || !f.groups().is_empty() {
                    ui.label(
                        RichText::new(format!("{} · {}", f.groups().join(", "), tags.join(", ")))
                            .size(11.0)
                            .color(skin().text_faint),
                    );
                }
                for (i, &m) in f.mods.iter().enumerate() {
                    tier_row(ui, s, m, i as u32 + 1, n as u32, ilvl, total, with_share);
                }
            });
        ui.add_space(2.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn tier_row(ui: &mut Ui, s: &Ct, m: u32, tier: u32, of: u32, ilvl: u32, total: usize, with_share: bool) {
    let def = data().m(m);
    let locked = def.level > ilvl;
    let alpha = if locked { 0.45 } else { 1.0 };
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (r, _) = ui.allocate_exact_size(vec2(26.0, 16.0), Sense::hover());
        let c = tier_color(tier, of).gamma_multiply(alpha);
        ui.painter()
            .text(r.center(), Align2::CENTER_CENTER, format!("T{tier}"), semibold(11.0), c);
        let (lr, _) = ui.allocate_exact_size(vec2(44.0, 16.0), Sense::hover());
        ui.painter().text(
            lr.left_center(),
            Align2::LEFT_CENTER,
            fmt1(s.lvl_fmt, def.level),
            FontId::proportional(11.0),
            skin().text_dim.gamma_multiply(alpha),
        );
        let share_w = if with_share { 48.0 } else { 0.0 };
        let w = (ui.available_width() - share_w).max(80.0);
        ui.allocate_ui_with_layout(vec2(w, 16.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(w);
            let name = if def.name.is_empty() {
                def.id.as_str()
            } else {
                def.name.as_str()
            };
            ui.label(
                RichText::new(name)
                    .size(11.0)
                    .color(skin().text_faint.gamma_multiply(alpha)),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(gt::stat_string(def.render(&[])))
                        .size(12.0)
                        .color(MOD_EXPLICIT.gamma_multiply(alpha)),
                )
                .wrap(),
            );
        });
        if with_share {
            let txt = if locked {
                fmt1(s.db_locked_fmt, def.level)
            } else if total > 0 {
                pct(1.0 / total as f64)
            } else {
                String::new()
            };
            ui.label(RichText::new(txt).size(11.0).color(skin().text_faint))
                .on_hover_text(s.db_tier_share_tip);
        }
    });
}
