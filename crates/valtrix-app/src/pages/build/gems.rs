// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Skills: the main skill as a wide card, the others as compact cards (damaging skills
//! first). Each shows the active gem with its picture and level; its damage (Path of
//! Building's export for the main skill, the embedded Path of Building engine for every
//! skill — see `engine.rs`); the damage types it deals with their share of the hit (from
//! the engine; before it has run, `valtrix_build::damage`'s types from gem tags, supports,
//! ailments and the build's conversions); a bar of the types under the number with the
//! detail on hover; the weapon sets it is enabled in (I / II tabs like the paper doll's;
//! dimmed when off in the doll's set); supports as small gems with names. Tags and the
//! description are in the gem tooltip.

use egui::{Color32, CornerRadius, FontId, Frame, Margin, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use valtrix_build::damage::{Element, ElementTag, Source, skill_elements};
use valtrix_build::data::{GemInfo, gems};
use valtrix_build::{Character, EngineCalc, Gem, SkillGroup, WeaponSets};

use super::engine::Status;
use super::strings::Bt;
use super::*;
use crate::icons::{Icons, gem_keys};

/// `doll_set`: the weapon set shown on the paper doll; skills not enabled in it are dimmed.
///
/// Layout: the main skill (or the one with the most damage) first, as a wide card with
/// its damage; the others as compact cards, damaging skills before buffs. Descriptions
/// and gem tags are in the hover tooltip only.
#[allow(clippy::too_many_arguments)]
pub(super) fn skills_section(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    lang: Language,
    icons: &Icons,
    ch: &Character,
    doll_set: u8,
    calc: Status,
) {
    section_title(ui, s.skills_title, Some(ch.skills.len().to_string()));
    if calc == Status::Running {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add(egui::Spinner::new().size(11.0).color(accent()));
            ui.label(RichText::new(s.calc_running).size(12.0).color(skin().text_faint));
        });
    }
    ui.add_space(8.0);
    let shown: Vec<usize> = (0..ch.skills.len())
        .filter(|&i| ch.skills[i].main().is_some())
        .collect();
    if shown.is_empty() {
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(s.no_skills).size(12.5).color(skin().text_dim));
        });
        return;
    }
    let top = ch.top_dps().map(|(i, _)| i);
    // Weapon set badges once the build uses its second set (a swap weapon or a skill
    // limited to one set); skills off in the doll's set are dimmed.
    let has_swap = ch.equipment.iter().any(|i| i.slot == "Weapon2" || i.slot == "Offhand2");
    let show_sets = has_swap || ch.skills.iter().any(|g| !g.weapon_sets.all_of(2));
    let set_of = |g: &SkillGroup| {
        show_sets.then(|| SetsShown {
            sets: g.weapon_sets,
            off: (!g.weapon_sets.contains(doll_set)).then_some(doll_set),
        })
    };
    let elements: Vec<Vec<ElementTag>> = ch.skills.iter().map(|g| skill_elements(ch, g)).collect();

    // Order: main skill, then by damage, then damaging skills without numbers, then the rest.
    let lead = shown
        .iter()
        .copied()
        .find(|&i| ch.skills[i].main_skill)
        .or(top.filter(|i| shown.contains(i)));
    let rank = |i: usize| -> (u8, f64) {
        let g = &ch.skills[i];
        match total_dps(g) {
            Some(v) => (0, -v),
            None if !elements[i].is_empty() => (1, 0.0),
            None => (2, 0.0),
        }
    };
    let mut rest: Vec<usize> = shown.iter().copied().filter(|&i| Some(i) != lead).collect();
    rest.sort_by(|&a, &b| {
        let (ka, va) = rank(a);
        let (kb, vb) = rank(b);
        ka.cmp(&kb).then(va.total_cmp(&vb))
    });

    if let Some(i) = lead {
        let g = &ch.skills[i];
        ui.push_id(("lead", i), |ui| {
            dimmed(ui, set_of(g), |ui| {
                skill_card_body(ui, t, s, lang, icons, g, true, set_of(g), &elements[i], calc, None);
            });
        });
        ui.add_space(12.0);
    }

    let gap = 12.0;
    let cols = if ui.available_width() > 760.0 { 2 } else { 1 };
    let w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
    // An even grid in reading order: rows of `cols` cards, the cards of a row equally tall.
    ui.spacing_mut().item_spacing.y = gap;
    for (r, row) in rest.chunks(cols).enumerate() {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (slot, &i) in row.iter().enumerate() {
                let g = &ch.skills[i];
                let pair = (row.len() > 1).then(|| Pair::new(&format!("skill-row-{r}"), slot));
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.push_id(i, |ui| {
                        dimmed(ui, set_of(g), |ui| {
                            skill_card_body(ui, t, s, lang, icons, g, false, set_of(g), &elements[i], calc, pair);
                        });
                    });
                });
            }
        });
    }
}

#[cfg(test)]
thread_local! {
    /// Damage numbers drawn on this thread (tests).
    pub(super) static DPS_RECTS: std::cell::RefCell<Vec<Rect>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Damage type chips drawn on this thread (tests).
    pub(super) static CHIP_RECTS: std::cell::RefCell<Vec<Rect>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Skill names drawn on this thread (tests).
    pub(super) static NAME_RECTS: std::cell::RefCell<Vec<Rect>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Draws a skill not enabled in the weapon set the doll shows quietly dimmed.
fn dimmed(ui: &mut Ui, set: Option<SetsShown>, add: impl FnOnce(&mut Ui)) {
    let off = set.and_then(|v| v.off);
    let dim = anim(ui.ctx(), ui.scope_id().with("set-dim"), off.is_some(), 0.2);
    ui.scope(|ui| {
        if dim > 0.0 {
            ui.multiply_opacity(1.0 - 0.45 * dim);
        }
        add(ui);
    });
}

/// The game's gem colours: Strength red, Dexterity green, Intelligence blue.
fn attr_color(info: Option<&GemInfo>) -> Color32 {
    match info.map(|g| g.attribute.as_str()) {
        Some("s") => STR,
        Some("d") => DEX,
        Some("i") => INT,
        _ => RARITY_GEM,
    }
}

/// A skill's weapon sets as shown on its card.
#[derive(Clone, Copy)]
struct SetsShown {
    sets: WeaponSets,
    /// The doll's weapon set, when the skill is not enabled in it.
    off: Option<u8>,
}

/// One skill. `lead`: the wide card on top (bigger picture, damage breakdown);
/// otherwise a compact card. The gem tooltip (tags, description) is on the head.
#[allow(clippy::too_many_arguments)]
fn skill_card_body(
    ui: &mut Ui,
    t: &Tr,
    s: &Bt,
    lang: Language,
    icons: &Icons,
    g: &SkillGroup,
    lead: bool,
    set: Option<SetsShown>,
    elements: &[ElementTag],
    calc: Status,
    pair: Option<Pair>,
) {
    let Some(main) = g.main() else {
        return;
    };
    let db = gems();
    let info = db.find(&main.gem_id, &main.skill_id, &main.name);
    let frame_color = if lead {
        accent().gamma_multiply(0.5)
    } else {
        skin().border_soft
    };
    let total = total_dps(g);
    // The engine's split of the hit by damage type, when it has run.
    let shares: Vec<(Element, f64)> = g.engine.as_ref().map(EngineCalc::shares).unwrap_or_default();
    // The damage number takes the colour of the skill's own damage type when there is one
    // (or one type makes most of the hit).
    let own: Vec<Element> = elements
        .iter()
        .filter(|e| e.source != Source::Build)
        .map(|e| e.element)
        .collect();
    let dps_color = match (shares.first(), own.as_slice()) {
        (Some(&(e, share)), _) if share >= 0.6 => lerp_color(element_color(e), skin().text, 0.2),
        (None, [e]) => lerp_color(element_color(*e), skin().text, 0.2),
        _ if lead => accent_hi(),
        _ => skin().text,
    };
    Frame::new()
        .fill(skin().bg2)
        .stroke(Stroke::new(1.0, frame_color))
        .corner_radius(CornerRadius::same(R_LG))
        .inner_margin(Margin::same(if lead { 16 } else { 12 }))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().top();
            ui.spacing_mut().item_spacing.y = 7.0;
            let pic = if lead { 52.0 } else { 38.0 };
            let dps_w = if lead { 120.0 } else { 78.0 };
            let head = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (r, pic_resp) = ui.allocate_exact_size(vec2(pic, pic), Sense::hover());
                gem_picture(ui, r, icons, main, info, lead);
                let mut title: Option<egui::Response> = None;
                ui.vertical(|ui| {
                    ui.set_width((ui.available_width() - dps_w).max(80.0));
                    ui.spacing_mut().item_spacing.y = 4.0;
                    // Name, level / quality, main skill, weapon sets.
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let name = ui.label(
                            sb(crate::game_text::gem(&main.name), if lead { 17.0 } else { 14.5 }).color(skin().text),
                        );
                        #[cfg(test)]
                        NAME_RECTS.with_borrow_mut(|v| v.push(name.rect));
                        // Selectable text takes the hover from the block around it.
                        title = Some(name);
                        let mut lvl = main.level.map(|l| fmt1(t.build_gem_level_fmt, l)).unwrap_or_default();
                        if let Some(q) = main.quality.filter(|q| *q > 0) {
                            lvl = format!("{lvl} · {q}%");
                        }
                        if !lvl.is_empty() {
                            let lvl = ui.label(RichText::new(lvl).size(12.0).color(skin().text_faint));
                            title = title.take().map(|n| n | lvl);
                        }
                        if g.main_skill {
                            chip(ui, s.main_skill, accent_hi(), accent().gamma_multiply(0.18));
                        }
                        if let Some(v) = set {
                            sets_badge(ui, s, v.sets, v.off);
                        }
                    });
                    // Kind and requirements, then the damage types.
                    let mut meta = Vec::new();
                    if let Some(i) = info {
                        if !i.kind.is_empty() {
                            meta.push(i.kind.clone());
                        }
                        if lead && let Some(req) = main.level.and_then(|l| db.level_req(i, l)).filter(|r| *r > 0) {
                            meta.push(fmt1(s.req_level_fmt, req));
                        }
                        if i.spirit > 0 {
                            meta.push(fmt1(s.spirit_cost_fmt, i.spirit));
                        }
                    }
                    if !g.slot.is_empty() {
                        meta.push(fmt1(s.from_slot_fmt, pob_slot_label(s, &g.slot)));
                    }
                    let meta = RichText::new(meta.join("  ·  ")).size(12.0).color(skin().text_faint);
                    if shares.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                            ui.label(meta);
                            for tag in elements {
                                let _chip = element_chip(ui, s, *tag);
                                #[cfg(test)]
                                CHIP_RECTS.with_borrow_mut(|v| v.push(_chip.rect));
                            }
                        });
                    } else {
                        share_chips_row(ui, s, meta, &shares);
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    ui.with_layout(Layout::top_down(Align::Max), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        match total {
                            Some(v) => {
                                ui.label(RichText::new("DPS").size(11.0).color(skin().text_faint));
                                let num = ui.label(sb(compact(v), if lead { 26.0 } else { 18.0 }).color(dps_color));
                                // The damage types under the number; the detail on hover.
                                let resp = if shares.is_empty() {
                                    num
                                } else {
                                    ui.add_space(3.0);
                                    let w = num.rect.width().max(if lead { 72.0 } else { 44.0 });
                                    num | type_bar(ui, &shares, w)
                                };
                                #[cfg(test)]
                                DPS_RECTS.with_borrow_mut(|v| v.push(resp.rect));
                                let facts = g.engine.as_ref().map(|e| e.facts);
                                smooth_tooltip(ui, &resp, 300.0, |ui| {
                                    dps_tooltip(ui, s, lang, v, &shares, facts.as_ref())
                                });
                            }
                            // A damaging skill without a number: say why.
                            None if !elements.is_empty() => {
                                let why = match calc {
                                    Status::Running => s.calc_running,
                                    Status::Done if g.engine.is_some() => s.no_dps_engine_tip,
                                    _ => s.no_dps_tip,
                                };
                                ui.label(RichText::new("DPS").size(11.0).color(skin().text_faint));
                                ui.label(sb("—", 18.0).color(skin().text_faint)).on_hover_text(why);
                            }
                            None => {}
                        }
                    });
                });
                match title {
                    Some(n) => {
                        // The gaps around the level and next to the picture count too.
                        let mut r = n.rect;
                        r.min.x = pic_resp.rect.right();
                        let gaps = ui.interact(r, ui.make_persistent_id("skill-title"), Sense::hover());
                        pic_resp.union(n).union(gaps)
                    }
                    None => pic_resp,
                }
            });
            // Only the picture and the title: the damage types and the number have their own.
            gem_tooltip(ui, s, icons, main, info, &head.inner);
            if lead {
                damage(ui, s, lang, g);
            }
            let supports: Vec<&Gem> = g.supports().collect();
            if !supports.is_empty() {
                ui.add_space(if lead { 12.0 } else { 8.0 });
                if lead {
                    ui.horizontal(|ui| {
                        ui.label(sb(s.supports.to_uppercase(), 11.0).color(skin().text_faint));
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                        ui.painter().line_segment(
                            [pos2(r.left() + 4.0, r.center().y), pos2(r.right(), r.center().y)],
                            Stroke::new(1.0, skin().border_soft),
                        );
                    });
                    ui.add_space(6.0);
                }
                support_grid(ui, t, s, icons, &supports, lead);
            }
            // Same height as the other card of the row.
            pad_to_pair(ui, pair, top);
        });
}

/// Supports in an even grid of equal cells (a skill has at most 5): one row of five on
/// the wide card (three per row when narrow), two per row on a compact card.
fn support_grid(ui: &mut Ui, t: &Tr, s: &Bt, icons: &Icons, supports: &[&Gem], lead: bool) {
    let gap = 6.0;
    let avail = ui.available_width();
    let cols: usize = match lead {
        true if avail >= 5.0 * 150.0 => 5,
        true => 3,
        false if avail >= 300.0 => 2,
        false => 1,
    };
    let cell = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
    ui.spacing_mut().item_spacing.y = gap;
    for (r, row) in supports.chunks(cols).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (c, sup) in row.iter().enumerate() {
                support_chip(ui, t, s, icons, sup, r * cols + c, cell);
            }
        });
    }
}

// ---------------------------------------------------------------------------
// Damage
// ---------------------------------------------------------------------------

pub(super) struct Part {
    pub(super) label: &'static str,
    pub(super) value: f64,
    pub(super) color: Color32,
}

/// The skill's damage parts from Path of Building / poe.ninja, facts (average hit,
/// speed, crit) and a note on where they come from. Path of Building's export has no
/// per-element numbers: only the main skill's hit DPS and its damage over time (own
/// DoT, ignite, bleed, poison), and a total per skill (Full DPS). Nothing is estimated.
pub(super) fn damage_parts(s: &Bt, g: &SkillGroup) -> Option<(Vec<Part>, Vec<String>, &'static str)> {
    let mut parts = Vec::new();
    let mut facts = Vec::new();
    let note;
    if let Some(c) = &g.calc {
        for (label, v, color) in [
            (s.dmg_hit, c.hit, accent_hi()),
            (s.dmg_dot, c.dot, accent2()),
            (s.dmg_ignite, c.ignite, FIRE),
            (s.dmg_bleed, c.bleed, PHYSICAL),
            (s.dmg_poison, c.poison, CHAOS),
        ] {
            if let Some(value) = v.filter(|v| *v > 0.0) {
                parts.push(Part { label, value, color });
            }
        }
        // PoB's combined number can include parts it does not list separately.
        if let Some(total) = c.combined {
            let sum: f64 = parts.iter().map(|p| p.value).sum();
            if sum > 0.0 && total - sum > total * 0.01 {
                parts.push(Part {
                    label: s.dmg_other,
                    value: total - sum,
                    color: skin().text_faint,
                });
            }
        }
        if let Some(v) = c.average_hit {
            facts.push(fmt1(s.avg_hit_fmt, compact(v)));
        }
        if let Some(v) = c.speed {
            facts.push(fmt1(s.uses_fmt, format!("{v:.2}")));
        }
        if let Some(v) = c.crit_chance {
            facts.push(fmt1(s.crit_fmt, num1(v)));
        }
        note = s.dmg_note_main;
    } else if let Some(e) = &g.engine {
        // The embedded Path of Building engine: the same parts for every skill.
        for (label, v, color) in [
            (s.dmg_hit, e.hit, accent_hi()),
            (s.dmg_dot, e.dot, accent2()),
            (s.dmg_ignite, e.ignite, FIRE),
            (s.dmg_bleed, e.bleed, PHYSICAL),
            (s.dmg_poison, e.poison, CHAOS),
        ] {
            if v.is_finite() && v > 0.0 {
                parts.push(Part { label, value: v, color });
            }
        }
        if parts.is_empty() {
            let value = e.dps()?;
            parts.push(Part {
                label: s.dmg_hit,
                value,
                color: accent_hi(),
            });
        }
        note = s.dmg_note_engine;
    } else {
        // poe.ninja: hit and damage over time; Path of Building's Full DPS: a total.
        let d = g.best_dps()?;
        match d.dot_dps {
            Some(dot) => {
                parts.push(Part {
                    label: s.dmg_hit,
                    value: d.dps,
                    color: accent_hi(),
                });
                parts.push(Part {
                    label: s.dmg_dot,
                    value: dot,
                    color: accent2(),
                });
                note = s.dmg_note_ninja;
            }
            None => note = s.dmg_note_full,
        }
    }
    Some((parts, facts, note))
}

/// The skill's total damage per second (Path of Building's combined number for the
/// main skill, else the embedded engine's, else its Full DPS / poe.ninja number).
pub(super) fn total_dps(g: &SkillGroup) -> Option<f64> {
    g.calc
        .as_ref()
        .and_then(|c| c.combined)
        .or(g.engine.as_ref().and_then(EngineCalc::dps))
        .or(g.best_dps().map(|d| d.dps))
}

/// A thin stacked bar of the damage types (largest first), `w` wide, right-aligned
/// under the DPS number.
fn type_bar(ui: &mut Ui, shares: &[(Element, f64)], w: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 4.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(2), skin().bg0);
        let mut x = rect.left();
        for &(e, share) in shares {
            let seg_w = share as f32 * rect.width();
            if seg_w < 0.5 {
                continue;
            }
            let seg = Rect::from_min_max(pos2(x, rect.top()), pos2((x + seg_w).min(rect.right()), rect.bottom()));
            p.rect_filled(seg, CornerRadius::ZERO, element_color(e));
            x += seg_w;
        }
        // Rounded ends over the segments.
        p.rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0, skin().bg2),
            StrokeKind::Outside,
        );
    }
    resp
}

/// `88%`, `<1%` for a share of the hit.
fn pct(share: f64) -> String {
    let v = share * 100.0;
    if v > 0.0 && v < 1.0 {
        "<1%".to_owned()
    } else {
        format!("{v:.0}%")
    }
}

/// The DPS number's tooltip: the exact number and, from the engine, each damage type's
/// share of the hit as a bar.
fn dps_tooltip(
    ui: &mut Ui,
    s: &Bt,
    lang: Language,
    dps: f64,
    shares: &[(Element, f64)],
    facts: Option<&valtrix_build::SkillFacts>,
) {
    ui.label(sb(format!("{} DPS", group_int(dps, lang)), 13.0).color(skin().text));
    let rows = facts.map(|f| fact_rows(s, lang, f)).unwrap_or_default();
    if !rows.is_empty() {
        ui.add_space(6.0);
        ui.label(sb(s.facts_title.to_uppercase(), 11.0).color(skin().text_faint));
        ui.add_space(2.0);
        egui::Grid::new("skill-facts")
            .num_columns(2)
            .spacing(vec2(18.0, 2.0))
            .show(ui, |ui| {
                for (label, value) in &rows {
                    ui.label(RichText::new(*label).size(12.0).color(skin().text_dim));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(sb(value, 12.0).color(skin().text));
                    });
                    ui.end_row();
                }
            });
    }
    if shares.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.label(sb(s.dmg_types_title.to_uppercase(), 11.0).color(skin().text_faint));
    ui.add_space(2.0);
    let name_w = shares
        .iter()
        .map(|(e, _)| {
            ui.painter()
                .layout_no_wrap(
                    element_name(s, *e).to_owned(),
                    FontId::proportional(12.0),
                    Color32::WHITE,
                )
                .size()
                .x
        })
        .fold(0.0, f32::max);
    for &(e, share) in shares {
        let c = element_color(e);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (dot, _) = ui.allocate_exact_size(vec2(8.0, 14.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 3.6, c);
            let (name_r, _) = ui.allocate_exact_size(vec2(name_w, 14.0), Sense::hover());
            ui.painter().text(
                name_r.left_center(),
                egui::Align2::LEFT_CENTER,
                element_name(s, e),
                FontId::proportional(12.0),
                lerp_color(c, skin().text, 0.35),
            );
            let (bar, _) = ui.allocate_exact_size(vec2(120.0, 6.0), Sense::hover());
            let (txt, _) = ui.allocate_exact_size(vec2(34.0, 14.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(bar, CornerRadius::same(3), skin().bg0);
            let fill = Rect::from_min_size(bar.min, vec2(bar.width() * share as f32, bar.height()));
            p.rect_filled(fill, CornerRadius::same(3), c);
            p.text(
                txt.right_center(),
                egui::Align2::RIGHT_CENTER,
                pct(share),
                semibold(12.0),
                skin().text,
            );
        });
    }
    ui.add_space(4.0);
    ui.set_max_width(name_w + 8.0 + 120.0 + 34.0 + 32.0);
    ui.label(RichText::new(s.dmg_types_note).size(11.0).color(skin().text_faint));
}

/// The skill's numbers besides its damage, those it has.
fn fact_rows(s: &Bt, lang: Language, f: &valtrix_build::SkillFacts) -> Vec<(&'static str, String)> {
    let pct1 = |v: f64| format!("{}%", num1(v));
    let secs = |v: f64| fmt1(s.seconds_fmt, format!("{v:.2}"));
    let mut out = Vec::new();
    let mut add = |label: &'static str, v: f64, text: &dyn Fn(f64) -> String| {
        if v.is_finite() && v > 0.0 {
            out.push((label, text(v)));
        }
    };
    add(s.fact_average, f.average, &|v| group_int(v, lang));
    add(s.speed, f.speed, &|v| fmt1(s.per_sec_fmt, format!("{v:.2}")));
    add(s.crit_chance, f.crit_chance, &pct1);
    if f.crit_chance > 0.0 {
        add(s.crit_multi, f.crit_multi, &|v| pct1(v * 100.0));
    }
    if f.hit_chance < 99.95 {
        add(s.hit_chance, f.hit_chance, &pct1);
    }
    add(s.fact_mana, f.mana_cost, &|v| group_int(v, lang));
    add(s.fact_life, f.life_cost, &|v| group_int(v, lang));
    add(s.fact_cooldown, f.cooldown, &secs);
    add(s.fact_duration, f.duration, &secs);
    add(s.fact_radius, f.radius, &|v| fmt1(s.metres_fmt, num1(v)));
    if f.projectiles > 1.0 {
        add(s.fact_projectiles, f.projectiles, &num1);
    }
    add(s.fact_ignite, f.ignite, &pct1);
    add(s.fact_bleed, f.bleed, &pct1);
    add(s.fact_poison, f.poison, &pct1);
    add(s.fact_shock, f.shock, &pct1);
    add(s.fact_freeze, f.freeze, &pct1);
    add(s.fact_electrocute, f.electrocute, &pct1);
    out
}

fn damage(ui: &mut Ui, s: &Bt, lang: Language, g: &SkillGroup) {
    let Some((parts, facts, note)) = damage_parts(s, g) else {
        return;
    };
    ui.add_space(12.0);
    // A bar only when there is something to split (hits and damage over time, ...).
    if parts.len() >= 2 {
        damage_bar(ui, &parts, lang);
        ui.add_space(5.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 2.0);
            for p in &parts {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let (r, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(2), p.color);
                    ui.label(RichText::new(p.label).size(12.0).color(skin().text_dim));
                    ui.label(sb(compact(p.value), 12.0).color(lerp_color(p.color, skin().text, 0.25)));
                });
            }
        });
        ui.add_space(4.0);
    }
    // Facts in one line; where the numbers come from on hover.
    let mut line = facts;
    if parts.len() == 1 {
        line.insert(0, format!("{} {}", parts[0].label, compact(parts[0].value)));
    }
    if !line.is_empty() {
        ui.label(RichText::new(line.join("  ·  ")).size(12.0).color(skin().text_dim))
            .on_hover_text(note);
    }
}

/// Stacked bar of the damage parts; each part's share and number on hover.
pub(super) fn damage_bar(ui: &mut Ui, parts: &[Part], lang: Language) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let total: f64 = parts.iter().map(|p| p.value).sum();
    if total <= 0.0 {
        return;
    }
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(4), skin().bg0);
    let mut x = rect.left();
    let n = parts.len();
    for (i, part) in parts.iter().enumerate() {
        let w = (part.value / total) as f32 * rect.width();
        if w <= 0.0 {
            continue;
        }
        let seg = Rect::from_min_max(pos2(x, rect.top()), pos2((x + w).min(rect.right()), rect.bottom()));
        let corners = CornerRadius {
            nw: if i == 0 { 4 } else { 0 },
            sw: if i == 0 { 4 } else { 0 },
            ne: if i + 1 == n { 4 } else { 0 },
            se: if i + 1 == n { 4 } else { 0 },
        };
        p.rect_filled(seg, corners, part.color.gamma_multiply(0.85));
        x += w;
    }
    if !flat() {
        glow(p, rect, 4, parts[0].color, 0.25);
    }
    resp.on_hover_ui(|ui| {
        for part in parts {
            ui.label(
                RichText::new(format!(
                    "{}: {} ({}%)",
                    part.label,
                    group_int(part.value, lang),
                    num1(part.value / total * 100.0)
                ))
                .size(12.0)
                .color(lerp_color(part.color, skin().text, 0.3)),
            );
        }
    });
}

// ---------------------------------------------------------------------------
// Weapon sets and damage types
// ---------------------------------------------------------------------------

/// `I`, `II`, `I+II` (the sets among the two every build has; a third set when only it).
pub(super) fn sets_text(sets: WeaponSets) -> String {
    let roman = |n: &u8| {
        ["I", "II", "III"]
            .get(usize::from(*n).saturating_sub(1))
            .copied()
            .unwrap_or("?")
    };
    sets.sets(2).iter().map(roman).collect::<Vec<_>>().join("+")
}

/// Mini weapon-set tabs (like the paper doll's I / II): the sets the skill is enabled in
/// are lit. `off`: the doll's set, when the skill is not enabled in it (said on hover).
pub(super) fn sets_badge(ui: &mut Ui, s: &Bt, sets: WeaponSets, off: Option<u8>) -> egui::Response {
    sets_badge_tinted(ui, s, sets, off, accent())
}

pub(super) fn sets_badge_tinted(
    ui: &mut Ui,
    s: &Bt,
    sets: WeaponSets,
    off: Option<u8>,
    tint: Color32,
) -> egui::Response {
    let on = sets.sets(2);
    let count = on.iter().copied().max().unwrap_or(2).max(2);
    let tab = |n: u8| if n == 1 { 16.0 } else { 20.0 };
    let w: f32 = (1..=count).map(tab).sum::<f32>() + 2.0 * f32::from(count - 1);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let mut x = rect.left();
        for n in 1..=count {
            let r = Rect::from_min_size(pos2(x, rect.top()), vec2(tab(n), rect.height()));
            let lit = on.contains(&n);
            let (fill, stroke, fg) = if lit {
                (
                    tint.gamma_multiply(0.22),
                    tint.gamma_multiply(0.6),
                    lerp_color(tint, skin().text, 0.45),
                )
            } else {
                (
                    Color32::TRANSPARENT,
                    skin().border_soft,
                    skin().text_faint.gamma_multiply(0.7),
                )
            };
            p.rect(
                r,
                CornerRadius::same(R_SM),
                fill,
                Stroke::new(1.0, stroke),
                StrokeKind::Inside,
            );
            let label = ["I", "II", "III"][usize::from(n - 1)];
            let g = p.layout_no_wrap(label.to_owned(), semibold(11.0), fg);
            p.galley(r.center() - g.size() / 2.0, g, fg);
            x += tab(n) + 2.0;
        }
    }
    let mut tip = if sets.all_of(2) {
        s.ws_both.to_owned()
    } else {
        fmt1(s.weapon_set_only_fmt, sets_text(sets))
    };
    if let Some(n) = off {
        tip.push('\n');
        tip.push_str(&fmt1(s.ws_off_fmt, if n == 1 { "I" } else { "II" }));
    }
    resp.on_hover_text(tip)
}

pub(super) fn element_color(e: Element) -> Color32 {
    match e {
        Element::Physical => PHYSICAL,
        Element::Fire => FIRE,
        Element::Cold => COLD,
        Element::Lightning => LIGHTNING,
        Element::Chaos => CHAOS,
    }
}

pub(super) fn element_name(s: &Bt, e: Element) -> &'static str {
    match e {
        Element::Physical => s.physical,
        Element::Fire => s.fire,
        Element::Cold => s.cold,
        Element::Lightning => s.lightning,
        Element::Chaos => s.chaos,
    }
}

/// The kind / slot line and the damage types with their shares, all in one row when
/// they fit; else the types in a row of their own, the smaller ones as just a dot and
/// a share (the name on hover) when even that row is too narrow.
fn share_chips_row(ui: &mut Ui, s: &Bt, meta: RichText, shares: &[(Element, f64)]) {
    let shares: Vec<(Element, f64)> = shares.iter().copied().filter(|(_, v)| *v >= 0.005).collect();
    let gap = 4.0;
    let widths = |short: bool| -> f32 {
        shares
            .iter()
            .enumerate()
            .map(|(i, &(e, v))| share_chip_width(ui, s, e, v, short && i > 0) + gap)
            .sum::<f32>()
    };
    let full = widths(false);
    let avail = ui.available_width();
    let meta_w = ui
        .painter()
        .layout_no_wrap(meta.text().to_owned(), FontId::proportional(12.0), Color32::WHITE)
        .size()
        .x;
    let chips = |ui: &mut Ui, short: bool| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, &(e, v)) in shares.iter().enumerate() {
                share_chip(ui, s, e, v, short && i > 0);
            }
        });
    };
    if meta.text().is_empty() || meta_w + 8.0 + full <= avail {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            if !meta.text().is_empty() {
                ui.label(meta);
                ui.add_space(4.0);
            }
            for &(e, v) in &shares {
                share_chip(ui, s, e, v, false);
            }
        });
    } else {
        ui.label(meta);
        chips(ui, full > avail);
    }
}

/// Width of [`share_chip`].
fn share_chip_width(ui: &Ui, s: &Bt, e: Element, share: f64, short: bool) -> f32 {
    let v = ui
        .painter()
        .layout_no_wrap(pct(share), FontId::proportional(11.0), Color32::WHITE)
        .size()
        .x;
    if short {
        return v + 24.0;
    }
    let g = ui
        .painter()
        .layout_no_wrap(element_name(s, e).to_owned(), semibold(11.0), Color32::WHITE)
        .size()
        .x;
    g + v + 28.0
}

/// A damage type with its share of the hit (the engine's numbers). `short`: only the
/// dot and the share (the name on hover).
fn share_chip(ui: &mut Ui, s: &Bt, e: Element, share: f64, short: bool) -> egui::Response {
    let c = element_color(e);
    let name = element_name(s, e);
    let fg = lerp_color(c, skin().text, 0.3);
    let w = share_chip_width(ui, s, e, share, short);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(9),
            c.gamma_multiply(0.12),
            Stroke::new(1.0, c.gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
        p.circle_filled(pos2(rect.left() + 9.0, rect.center().y), 3.2, c);
        let mut x = rect.left() + 16.0;
        if !short {
            let g = p.layout_no_wrap(name.to_owned(), semibold(11.0), fg);
            let gw = g.size().x;
            p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, fg);
            x += gw + 4.0;
        }
        let v = p.layout_no_wrap(pct(share), FontId::proportional(11.0), skin().text_dim);
        p.galley(pos2(x, rect.center().y - v.size().y / 2.0), v, skin().text_dim);
    }
    let tip = fmt1(s.el_src_calc_fmt, format!("{:.0}", share * 100.0));
    resp.on_hover_text(if short { format!("{name}: {tip}") } else { tip })
}

/// One damage type: a coloured dot and its name; dashed-looking (fainter) when it only
/// comes from the build's conversion / extra damage mods. Why it is listed on hover.
pub(super) fn element_chip(ui: &mut Ui, s: &Bt, tag: ElementTag) -> egui::Response {
    let c = element_color(tag.element);
    let weak = tag.source == Source::Build;
    let name = element_name(s, tag.element);
    let g = ui
        .painter()
        .layout_no_wrap(name.to_owned(), semibold(11.0), lerp_color(c, skin().text, 0.3));
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 20.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(10),
            c.gamma_multiply(if weak { 0.04 } else { 0.12 }),
            Stroke::new(1.0, c.gamma_multiply(if weak { 0.3 } else { 0.5 })),
            StrokeKind::Inside,
        );
        let dot = pos2(rect.left() + 10.0, rect.center().y);
        if weak {
            p.circle_stroke(dot, 3.2, Stroke::new(1.2, c));
        } else {
            p.circle_filled(dot, 3.6, c);
        }
        let fg = if weak {
            lerp_color(c, skin().text_dim, 0.5)
        } else {
            lerp_color(c, skin().text, 0.3)
        };
        p.galley(pos2(rect.left() + 18.0, rect.center().y - g.size().y / 2.0), g, fg);
    }
    let why = match tag.source {
        Source::Skill => s.el_src_skill,
        Source::Support => s.el_src_support,
        Source::Ailment => s.el_src_ailment,
        Source::Build => s.el_src_build,
    };
    resp.on_hover_text(why)
}

// ---------------------------------------------------------------------------
// Gems
// ---------------------------------------------------------------------------

/// A support filling a `width`-wide grid cell (a long name is cut with "…").
fn support_chip(ui: &mut Ui, t: &Tr, s: &Bt, icons: &Icons, gem: &Gem, i: usize, width: f32) {
    let db = gems();
    let info = db.find(&gem.gem_id, &gem.skill_id, &gem.name);
    let lvl = gem.level.map(|l| fmt1(t.build_gem_level_fmt, l)).unwrap_or_default();
    let lvl_g = ui
        .painter()
        .layout_no_wrap(lvl, FontId::proportional(11.0), skin().text_faint);
    let (rect, resp) = ui.allocate_exact_size(vec2(width.max(80.0), 28.0), Sense::hover());
    let resp = ui
        .interact(rect, ui.make_persistent_id(("support", i)), Sense::hover())
        .union(resp);
    if ui.is_rect_visible(rect) {
        let hov = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let color = attr_color(info);
        let p = ui.painter();
        p.rect(
            rect,
            CornerRadius::same(R_SM),
            lerp_color(skin().bg1, skin().bg3, hov * 0.6),
            Stroke::new(1.0, lerp_color(skin().border_soft, color.gamma_multiply(0.6), hov)),
            StrokeKind::Inside,
        );
        let ir = Rect::from_center_size(pos2(rect.left() + 16.0, rect.center().y), vec2(20.0, 20.0));
        gem_picture(ui, ir, icons, gem, info, false);
        let x = ir.right() + 6.0;
        // The level only when the whole name fits next to it; the name comes first.
        let full_w = ui
            .painter()
            .layout_no_wrap(crate::game_text::gem(&gem.name).to_owned(), semibold(12.0), skin().text)
            .size()
            .x;
        let room = rect.right() - 9.0 - x;
        let show_lvl = lvl_g.size().x > 0.0 && full_w + 6.0 + lvl_g.size().x <= room;
        let name_w = if show_lvl { room - lvl_g.size().x - 6.0 } else { room }.max(30.0);
        let name = truncated(
            ui,
            crate::game_text::gem(&gem.name),
            semibold(12.0),
            skin().text,
            name_w,
        );
        let p = ui.painter();
        p.galley(pos2(x, rect.center().y - name.size().y / 2.0), name, skin().text);
        if show_lvl {
            p.galley(
                pos2(
                    rect.right() - 9.0 - lvl_g.size().x,
                    rect.center().y - lvl_g.size().y / 2.0,
                ),
                lvl_g,
                skin().text_faint,
            );
        }
    }
    gem_tooltip(ui, s, icons, gem, info, &resp);
}

/// The gem's picture from the icon layer, else a faceted gem in its attribute colour.
pub(super) fn gem_picture(ui: &Ui, r: Rect, icons: &Icons, gem: &Gem, info: Option<&GemInfo>, lit: bool) {
    let color = attr_color(info);
    let p = ui.painter();
    if let Some(tex) = icons.first(ui.ctx(), &gem_keys(&gem.name)) {
        if lit {
            glow(p, r.shrink(r.width() * 0.2), 10, color, 0.6);
        }
        p.image(
            tex,
            r,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }
    let support = gem.support || info.is_some_and(GemInfo::support);
    if !support {
        // Active gem: a socket-like tile behind the gem.
        p.rect(
            r,
            CornerRadius::same(R_MD),
            color.gamma_multiply(0.07),
            Stroke::new(1.0, color.gamma_multiply(0.3)),
            StrokeKind::Inside,
        );
    }
    gem_glyph(
        p,
        r.shrink(r.width() * if support { 0.0 } else { 0.12 }),
        color,
        lit,
        support,
    );
}

/// Faceted gem: a diamond (active) or a round cut (support) with a highlight.
fn gem_glyph(p: &egui::Painter, r: Rect, color: Color32, lit: bool, round: bool) {
    let c = r.center();
    let d = r.width() * 0.42;
    if lit {
        glow(p, r.shrink(r.width() * 0.25), 8, color, 0.7);
    }
    if round {
        p.circle(c, d, color.gamma_multiply(0.22), Stroke::new(1.2, color));
        p.circle_filled(c + vec2(-d * 0.25, -d * 0.25), d * 0.32, color.gamma_multiply(0.65));
        return;
    }
    let pts = vec![
        pos2(c.x, c.y - d),
        pos2(c.x + d, c.y),
        pos2(c.x, c.y + d),
        pos2(c.x - d, c.y),
    ];
    p.add(egui::Shape::convex_polygon(
        pts,
        color.gamma_multiply(0.16),
        Stroke::new(1.4, color),
    ));
    let k = d * 0.45;
    p.add(egui::Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - k),
            pos2(c.x + k, c.y),
            pos2(c.x, c.y + k),
            pos2(c.x - k, c.y),
        ],
        color.gamma_multiply(0.5),
        Stroke::NONE,
    ));
}

/// Gem tooltip in the game's style: gem-coloured header with the name and tags,
/// level / quality / requirement, description.
pub(super) fn gem_tooltip(ui: &Ui, s: &Bt, icons: &Icons, gem: &Gem, info: Option<&GemInfo>, resp: &egui::Response) {
    smooth_tooltip(ui, resp, 380.0, |ui| gem_tooltip_content(ui, s, icons, gem, info));
}

fn gem_tooltip_content(ui: &mut Ui, s: &Bt, icons: &Icons, gem: &Gem, info: Option<&GemInfo>) {
    let db = gems();
    let color = if gem.support || info.is_some_and(GemInfo::support) {
        attr_color(info)
    } else {
        RARITY_GEM
    };
    Frame::new()
        .fill(skin().bg1)
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.45)))
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(340.0);
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                gem_picture(ui, r, icons, gem, info, false);
                ui.add_space(2.0);
                ui.label(sb(crate::game_text::gem(&gem.name), 15.0).color(color));
                if let Some(i) = info.filter(|i| !i.tags.is_empty()) {
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::game_text::gem_tags(&i.tags))
                                .size(12.0)
                                .color(skin().text_faint),
                        )
                        .wrap(),
                    );
                }
            });
            let mut facts = Vec::new();
            if let Some(l) = gem.level {
                facts.push((s.gem_level, l.to_string()));
            }
            if let Some(q) = gem.quality {
                facts.push((s.gem_quality, format!("+{q}%")));
            }
            if let Some(i) = info {
                if let Some(r) = gem.level.and_then(|l| db.level_req(i, l)).filter(|r| *r > 0) {
                    facts.push((s.gem_req, r.to_string()));
                }
                if i.spirit > 0 {
                    facts.push((s.gem_spirit, i.spirit.to_string()));
                }
                if !i.weapons.is_empty() {
                    facts.push((s.gem_weapons, i.weapons.clone()));
                }
            }
            if !facts.is_empty() {
                tip_separator(ui, color);
                for (k, v) in facts {
                    ui.vertical_centered(|ui| {
                        let mut job = LayoutJob::default();
                        job.append(
                            &format!("{k}: "),
                            0.0,
                            TextFormat {
                                font_id: FontId::proportional(12.0),
                                color: skin().text_faint,
                                ..Default::default()
                            },
                        );
                        job.append(
                            &v,
                            0.0,
                            TextFormat {
                                font_id: semibold(12.0),
                                color: skin().text,
                                ..Default::default()
                            },
                        );
                        job.wrap.max_width = 320.0;
                        ui.label(job);
                    });
                }
            }
            if let Some(d) = info.map(|i| i.description.as_str()).filter(|d| !d.is_empty()) {
                tip_separator(ui, color);
                ui.vertical_centered(|ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::game_text::gem_description(d))
                                .size(12.0)
                                .color(MOD_ENCHANT),
                        )
                        .wrap(),
                    );
                });
            }
            if info.is_none() {
                tip_separator(ui, color);
                ui.label(RichText::new(s.gem_unknown).size(12.0).color(skin().text_faint));
            }
        });
}

fn tip_separator(ui: &mut Ui, color: Color32) {
    ui.add_space(3.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [
            pos2(r.left() + 20.0, r.center().y),
            pos2(r.right() - 20.0, r.center().y),
        ],
        Stroke::new(1.0, color.gamma_multiply(0.35)),
    );
    ui.add_space(3.0);
}

/// PoB socket-group slot (`Weapon 1`, `Body Armour`) → label.
fn pob_slot_label(s: &Bt, slot: &str) -> String {
    let id = match slot {
        "Weapon 1" => "Weapon",
        "Weapon 2" => "Offhand",
        "Helmet" => "Helm",
        "Body Armour" => "BodyArmour",
        "Ring 1" => "Ring",
        "Ring 2" => "Ring2",
        other => other,
    };
    gear::slot_label(s, id)
}
