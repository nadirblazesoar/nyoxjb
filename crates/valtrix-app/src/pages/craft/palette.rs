// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Currency palette: tiles grouped Orbs / Greater / Perfect / Essences / Omens. A tile
//! that cannot be used now is dimmed and says why; hovering shows what it does, the
//! equal-weight odds for the current item, the likely damage or defence after it and the
//! chance for the wanted modifiers.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use valtrix_core::config::Language;
use valtrix_craft::craft::{Blocked, Preview, check, preview};
use valtrix_craft::data::{EssenceTier, data};
use valtrix_craft::plan::{self, Outlook};
use valtrix_craft::pool::PoolOdds;
use valtrix_craft::rules::{CurrencyTier, OmenEffect};
use valtrix_craft::{Action, CraftItem, CurrencyKind, ItemStats, Rarity, Simulator, rules};
use valtrix_pricecheck::currency::{Currency, format_amount};

use super::card::{metric_name, signed};
use super::goal::{GoalState, MAX_REPEAT};
use super::strings::{Ct, essence_short, kind_short, tag_label};
use crate::game_text as gt;
use crate::i18n::{fmt1, fmt2};
use crate::theme::*;
use crate::widgets::*;

/// Smallest tile size: an icon square with a short label underneath.
const TILE_W: f32 = 56.0;
const TILE_H: f32 = 60.0;
const ICON: f32 = 30.0;

/// What the tooltips need besides the item.
struct Hints<'a> {
    omens: &'a [usize],
    goals: &'a GoalState,
    /// Price of a currency in exalted orbs, when prices are loaded.
    price: &'a dyn Fn(&str) -> Option<f64>,
}

impl Hints<'_> {
    /// The click repeats this currency until a wanted modifier.
    fn repeats(&self, a: Action) -> bool {
        self.goals.repeat && !self.goals.goals.is_empty() && a.currency().is_some_and(|c| c.kind == CurrencyKind::Chaos)
    }
}

/// Draws the palette; uses the clicked currency on the simulator. Returns the omens a
/// successful action consumed.
#[allow(clippy::too_many_arguments)]
pub fn palette(
    ui: &mut Ui,
    s: &Ct,
    lang: Language,
    sim: &mut Simulator,
    omens: &mut Vec<usize>,
    ess_tier: &mut EssenceTier,
    goals: &mut GoalState,
    price: &dyn Fn(&str) -> Option<f64>,
) -> Vec<usize> {
    let mut clicked: Option<Action> = None;
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(sb(s.palette_title, 15.0).color(skin().text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(s.odds_short).size(11.0).color(skin().text_faint))
                    .on_hover_text(s.odds_note);
            });
        });
        ui.add_space(6.0);
        let item = sim.current().clone();
        let hints = Hints {
            omens: &omens.clone(),
            goals,
            price,
        };
        for (tier, label) in [
            (CurrencyTier::Orb, s.group_orbs),
            (CurrencyTier::Greater, s.group_greater),
            (CurrencyTier::Perfect, s.group_perfect),
        ] {
            caption(ui, label);
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (i, c) in rules().currencies.iter().enumerate() {
                    if c.tier != tier {
                        continue;
                    }
                    let a = Action::Currency(i);
                    let state = check(&item, a, omens);
                    let resp = currency_tile(ui, lang, state.is_ok(), c.kind, c.tier);
                    if state.is_ok() && hints.repeats(a) {
                        let r = Rect::from_min_size(resp.rect.left_top() + vec2(4.0, 4.0), vec2(11.0, 11.0));
                        paint_icon(ui.painter(), r, Icon::Refresh, accent_hi());
                    }
                    action_tooltip(ui, s, lang, &item, a, &hints, &resp);
                    if resp.clicked() && state.is_ok() {
                        clicked = Some(a);
                    }
                }
            });
            ui.add_space(8.0);
        }

        // Essences of one tier that have a modifier for this item class.
        // A dropdown, not a segmented control: five tiers do not fit a narrow column.
        ui.horizontal(|ui| {
            caption(ui, s.group_essences);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                dropdown(
                    ui,
                    "craft-essence-tier",
                    140.0,
                    ess_tier,
                    &[
                        (EssenceTier::Lesser, s.ess_lesser.to_owned()),
                        (EssenceTier::Normal, s.ess_normal.to_owned()),
                        (EssenceTier::Greater, s.ess_greater.to_owned()),
                        (EssenceTier::Perfect, s.ess_perfect.to_owned()),
                        (EssenceTier::Corrupted, s.ess_corrupted.to_owned()),
                    ],
                );
            });
        });
        ui.add_space(6.0);
        let class = item.class();
        let list: Vec<usize> = data()
            .essences
            .iter()
            .enumerate()
            .filter(|(_, e)| e.tier() == *ess_tier && e.mod_for_class(class).is_some())
            .map(|(i, _)| i)
            .collect();
        if list.is_empty() {
            ui.label(RichText::new(s.no_essences).size(12.0).color(skin().text_faint));
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for i in list {
                    let a = Action::Essence(i);
                    let ok = check(&item, a, omens).is_ok();
                    let resp = essence_tile(ui, lang, i, ok);
                    action_tooltip(ui, s, lang, &item, a, &hints, &resp);
                    if resp.clicked() && ok {
                        clicked = Some(a);
                    }
                }
            });
        }
        ui.add_space(8.0);

        caption(ui, s.group_omens);
        ui.label(RichText::new(s.omens_hint).size(12.0).color(skin().text_faint));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (i, o) in rules().omens.iter().enumerate() {
                let active = omens.contains(&i);
                let label = o.applies_to.first().map(|k| kind_short(k, lang)).unwrap_or("");
                let resp = omen_tile(ui, label, o.effect, active, o.obtainable);
                omen_tooltip(ui, s, i, active, &resp);
                if resp.clicked() {
                    if active {
                        omens.retain(|x| *x != i);
                    } else {
                        // One omen per effect slot: Sinistral and Dextral of the same
                        // currency exclude each other.
                        omens.retain(|x| {
                            let other = &rules().omens[*x];
                            other.applies_to != o.applies_to || !conflicts(other.effect, o.effect)
                        });
                        omens.push(i);
                    }
                }
            }
        });
    });
    let Some(a) = clicked else {
        return Vec::new();
    };
    let repeat = Hints { omens, goals, price }.repeats(a);
    goals.last = None;
    if repeat {
        match plan::repeat(sim, a, omens, &goals.goals, MAX_REPEAT) {
            Ok(r) => {
                let used = r.omens_used.clone();
                goals.last = Some(r);
                used
            }
            Err(_) => Vec::new(),
        }
    } else {
        sim.apply(a, omens).unwrap_or_default()
    }
}

fn conflicts(a: OmenEffect, b: OmenEffect) -> bool {
    use OmenEffect::*;
    let side = |e| {
        matches!(
            e,
            AddPrefix | AddSuffix | RemovePrefix | RemoveSuffix | MaxPrefixes | MaxSuffixes
        )
    };
    a == b || (side(a) && side(b))
}

pub(super) fn kind_currency(kind: CurrencyKind) -> Option<Currency> {
    Some(match kind {
        CurrencyKind::Transmute => Currency::Transmutation,
        CurrencyKind::Augment => Currency::Augmentation,
        CurrencyKind::Regal => Currency::Regal,
        CurrencyKind::Exalt => Currency::Exalted,
        CurrencyKind::Chaos => Currency::Chaos,
        CurrencyKind::Alchemy => Currency::Alchemy,
        CurrencyKind::Annul => Currency::Annulment,
        CurrencyKind::Divine => Currency::Divine,
        CurrencyKind::Vaal => Currency::Vaal,
        CurrencyKind::Fracture => return None,
    })
}

/// Tile frame: raised tile with a short label, hover lift, dimmed when unusable.
/// Returns the icon rect.
fn tile_frame(ui: &mut Ui, label: &str, enabled: bool, active: bool) -> (egui::Response, Rect) {
    // Tiles share the row's width, so a row always ends at the card's edge.
    let row = ui.max_rect().width();
    let gap = ui.spacing().item_spacing.x;
    let n = ((row + gap) / (TILE_W + gap)).floor().max(1.0);
    let w = ((row + gap) / n - gap).floor();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, TILE_H), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let a = anim(ui.ctx(), resp.id.with("a"), active, 0.16);
    let p = ui.painter();
    if a > 0.0 && !flat() {
        glow(p, rect, R_MD, accent(), 0.6 * a);
    }
    p.rect(
        rect,
        CornerRadius::same(R_MD),
        lerp_color(skin().bg3, skin().bg4, h),
        Stroke::new(
            1.0 + a,
            lerp_color(
                lerp_color(skin().border_soft, accent().gamma_multiply(0.6), h),
                accent(),
                a,
            ),
        ),
        egui::StrokeKind::Inside,
    );
    let icon = Rect::from_center_size(pos2(rect.center().x, rect.top() + 7.0 + ICON / 2.0), vec2(ICON, ICON))
        .translate(vec2(0.0, -1.5 * h));
    let text = if active {
        accent_hi()
    } else {
        lerp_color(skin().text_dim, skin().text, h)
    };
    p.text(
        pos2(rect.center().x, rect.bottom() - 11.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.0),
        text,
    );
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    (resp, icon)
}

fn dim(ui: &Ui, r: Rect, enabled: bool) {
    if !enabled {
        ui.painter()
            .rect_filled(r, CornerRadius::same(R_MD), skin().bg2.gamma_multiply(0.62));
    }
}

pub(super) fn kind_key(kind: CurrencyKind) -> &'static str {
    match kind {
        CurrencyKind::Transmute => "transmute",
        CurrencyKind::Augment => "augment",
        CurrencyKind::Regal => "regal",
        CurrencyKind::Exalt => "exalt",
        CurrencyKind::Chaos => "chaos",
        CurrencyKind::Alchemy => "alchemy",
        CurrencyKind::Annul => "annul",
        CurrencyKind::Divine => "divine",
        CurrencyKind::Fracture => "fracture",
        CurrencyKind::Vaal => "vaal",
    }
}

fn currency_tile(ui: &mut Ui, lang: Language, enabled: bool, kind: CurrencyKind, tier: CurrencyTier) -> egui::Response {
    let (resp, icon) = tile_frame(ui, kind_short(kind_key(kind), lang), enabled, false);
    let p = ui.painter();
    match kind_currency(kind) {
        Some(c) => currency_icon(p, icon, c),
        None => paint_fracture(p, icon),
    }
    let badge = match tier {
        CurrencyTier::Orb => None,
        CurrencyTier::Greater => Some("G"),
        CurrencyTier::Perfect => Some("P"),
    };
    if let Some(b) = badge {
        let br = Rect::from_min_size(resp.rect.right_top() + vec2(-17.0, 3.0), vec2(14.0, 14.0));
        let c = if tier == CurrencyTier::Perfect {
            RARITY_UNIQUE
        } else {
            accent_hi()
        };
        p.rect_filled(br, CornerRadius::same(4), skin().bg0);
        p.rect_stroke(
            br,
            CornerRadius::same(4),
            Stroke::new(1.0, c.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
        p.text(br.center(), Align2::CENTER_CENTER, b, semibold(11.0), c);
    }
    dim(ui, resp.rect, enabled);
    resp
}

fn paint_fracture(p: &egui::Painter, r: Rect) {
    let c = r.center();
    let rad = r.width() / 2.0;
    p.circle_filled(c, rad, MOD_FRACTURED.gamma_multiply(0.16));
    p.circle_stroke(c, rad - 0.6, Stroke::new(1.3, MOD_FRACTURED));
    let pt = |x: f32, y: f32| pos2(c.x + x * rad, c.y + y * rad);
    p.add(egui::Shape::line(
        vec![
            pt(-0.15, -0.85),
            pt(0.1, -0.3),
            pt(-0.12, 0.05),
            pt(0.15, 0.45),
            pt(-0.05, 0.85),
        ],
        Stroke::new(1.6, MOD_FRACTURED),
    ));
    p.line_segment(
        [pt(-0.12, 0.05), pt(-0.55, 0.2)],
        Stroke::new(1.2, MOD_FRACTURED.gamma_multiply(0.8)),
    );
}

/// Essence colour by family.
pub(super) fn essence_color(family: &str) -> Color32 {
    match family {
        "Life" => Color32::from_rgb(0xff, 0x5e, 0x72),
        "Mana" => Color32::from_rgb(0x6a, 0x8e, 0xff),
        "Defences" => Color32::from_rgb(0xd0, 0xa4, 0x7a),
        "Physical" => Color32::from_rgb(0xc9, 0xb8, 0x9e),
        "Fire" | "FireResist" => Color32::from_rgb(0xff, 0x7a, 0x48),
        "Cold" | "ColdResist" => Color32::from_rgb(0x6c, 0xc8, 0xff),
        "Lightning" | "LightningResist" => Color32::from_rgb(0xff, 0xdf, 0x5a),
        "Chaos" => Color32::from_rgb(0xc8, 0x78, 0xff),
        "Attack" => Color32::from_rgb(0xff, 0x9c, 0x5c),
        "Caster" | "SpeedCaster" => Color32::from_rgb(0x9f, 0x8c, 0xff),
        "Speed" => Color32::from_rgb(0x7c, 0xe0, 0x9c),
        "Attribute" => Color32::from_rgb(0xe9, 0xd9, 0xa6),
        "Critical" => Color32::from_rgb(0xff, 0xe8, 0x8a),
        "Rarity" => RARITY_UNIQUE,
        "Ally" => Color32::from_rgb(0x5c, 0xe0, 0xd0),
        _ => DANGER,
    }
}

fn essence_tile(ui: &mut Ui, lang: Language, i: usize, enabled: bool) -> egui::Response {
    let e = &data().essences[i];
    let (resp, icon) = tile_frame(ui, essence_short(&e.family, lang), enabled, false);
    let p = ui.painter();
    let col = essence_color(&e.family);
    let c = icon.center();
    let (w, h) = (icon.width() * 0.34, icon.height() * 0.5);
    let pts = vec![
        pos2(c.x, c.y - h),
        pos2(c.x + w, c.y - h * 0.35),
        pos2(c.x + w * 0.8, c.y + h * 0.55),
        pos2(c.x, c.y + h),
        pos2(c.x - w * 0.8, c.y + h * 0.55),
        pos2(c.x - w, c.y - h * 0.35),
    ];
    if !flat() {
        glow(p, icon.shrink(4.0), 8, col, 0.45);
    }
    p.add(egui::Shape::convex_polygon(
        pts,
        col.gamma_multiply(0.3),
        Stroke::new(1.4, col),
    ));
    p.line_segment(
        [pos2(c.x, c.y - h), pos2(c.x, c.y + h)],
        Stroke::new(1.0, col.gamma_multiply(0.6)),
    );
    // Corrupted essences: a red rim.
    if e.tier() == EssenceTier::Corrupted {
        p.rect_stroke(
            resp.rect.shrink(2.0),
            CornerRadius::same(R_SM),
            Stroke::new(1.0, DANGER.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    }
    dim(ui, resp.rect, enabled);
    resp
}

fn omen_tile(ui: &mut Ui, label: &str, effect: OmenEffect, active: bool, obtainable: bool) -> egui::Response {
    let (resp, icon) = tile_frame(ui, label, true, active);
    let p = ui.painter();
    let c = icon.center();
    let r = icon.width() / 2.0;
    let col = if active {
        accent_hi()
    } else {
        lerp_color(skin().text_dim, accent(), 0.35)
    };
    p.circle_stroke(c, r * 0.95, Stroke::new(1.3, col));
    // Eye: almond + pupil; the side the omen favours is marked.
    let pt = |x: f32, y: f32| pos2(c.x + x * r, c.y + y * r);
    let almond: Vec<_> = (0..=16)
        .map(|k| {
            let t = k as f32 / 16.0 * std::f32::consts::PI;
            pt(-0.62 * t.cos(), -0.32 * t.sin())
        })
        .chain((0..=16).map(|k| {
            let t = k as f32 / 16.0 * std::f32::consts::PI;
            pt(0.62 * t.cos(), 0.32 * t.sin())
        }))
        .collect();
    p.add(egui::Shape::closed_line(almond, Stroke::new(1.2, col)));
    p.circle_filled(c, r * 0.16, col);
    let mark = match effect {
        OmenEffect::AddPrefix | OmenEffect::RemovePrefix | OmenEffect::MaxPrefixes => Some("P"),
        OmenEffect::AddSuffix | OmenEffect::RemoveSuffix | OmenEffect::MaxSuffixes => Some("S"),
        OmenEffect::AddTwo | OmenEffect::RemoveTwo => Some("2"),
        OmenEffect::RemoveLowest => Some("↓"),
    };
    if let Some(m) = mark {
        p.text(
            resp.rect.right_top() + vec2(-9.0, 10.0),
            Align2::CENTER_CENTER,
            m,
            semibold(11.0),
            col,
        );
    }
    if !obtainable {
        p.text(
            resp.rect.left_top() + vec2(9.0, 10.0),
            Align2::CENTER_CENTER,
            "!",
            semibold(11.0),
            WARN,
        );
    }
    resp
}

pub fn blocked_text(s: &Ct, b: Blocked) -> String {
    match b {
        Blocked::Corrupted => s.blk_corrupted.to_owned(),
        Blocked::NeedRarity(r) => match r {
            [Rarity::Normal] => s.blk_need_normal,
            [Rarity::Magic] => s.blk_need_magic,
            [Rarity::Rare] => s.blk_need_rare,
            [Rarity::Normal, Rarity::Magic] => s.blk_need_normal_magic,
            _ => s.blk_need_magic_rare,
        }
        .to_owned(),
        Blocked::NoOpenAffix(None) => s.blk_no_open.to_owned(),
        Blocked::NoOpenAffix(Some(valtrix_craft::Side::Prefix)) => s.blk_no_open_prefix.to_owned(),
        Blocked::NoOpenAffix(Some(valtrix_craft::Side::Suffix)) => s.blk_no_open_suffix.to_owned(),
        Blocked::NoCandidates => s.blk_no_candidates.to_owned(),
        Blocked::NothingToRemove => s.blk_nothing_to_remove.to_owned(),
        Blocked::ItemLevelTooLow { need } => fmt1(s.blk_ilvl_fmt, need),
        Blocked::NeedFracturable { have, need } => fmt2(s.blk_fracturable_fmt, need, have),
        Blocked::AlreadyFractured => s.blk_already_fractured.to_owned(),
        Blocked::EssenceNotForClass => s.blk_essence_class.to_owned(),
        Blocked::GroupTaken => s.blk_group_taken.to_owned(),
        Blocked::NothingToReroll => s.blk_nothing_reroll.to_owned(),
    }
}

pub(super) fn kind_desc(s: &Ct, kind: CurrencyKind) -> &'static str {
    match kind {
        CurrencyKind::Transmute => s.desc_transmute,
        CurrencyKind::Augment => s.desc_augment,
        CurrencyKind::Regal => s.desc_regal,
        CurrencyKind::Exalt => s.desc_exalt,
        CurrencyKind::Chaos => s.desc_chaos,
        CurrencyKind::Alchemy => s.desc_alchemy,
        CurrencyKind::Annul => s.desc_annul,
        CurrencyKind::Divine => s.desc_divine,
        CurrencyKind::Fracture => s.desc_fracture,
        CurrencyKind::Vaal => s.desc_vaal,
    }
}

/// Family label: the best tier's text shape (`+# to maximum Life`), lines joined, in
/// the game language.
pub fn family_label(f: &valtrix_craft::pool::Family) -> String {
    let def = data().m(f.mods[0]);
    let text = def
        .templates
        .iter()
        .map(|t| gt::stat(t))
        .collect::<Vec<_>>()
        .join(" / ");
    if text.is_empty() { def.family.clone() } else { text }
}

fn action_tooltip(ui: &Ui, s: &Ct, lang: Language, item: &CraftItem, a: Action, hints: &Hints, resp: &egui::Response) {
    smooth_tooltip(ui, resp, 330.0, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(sb(gt::name(a.name()), 14.0).color(skin().text));
        match a {
            Action::Currency(i) => {
                let c = &rules().currencies[i];
                ui.label(RichText::new(kind_desc(s, c.kind)).size(12.0).color(skin().text_dim));
                if let Some(floor) = c.min_mod_level {
                    ui.label(
                        RichText::new(fmt2(s.min_level_fmt, floor, floor))
                            .size(12.0)
                            .color(accent_hi()),
                    );
                }
                if c.kind == CurrencyKind::Vaal {
                    ui.label(RichText::new(s.vaal_odds).size(12.0).color(WARN));
                }
                if !c.verified {
                    ui.label(RichText::new(s.unverified).size(11.0).color(WARN));
                }
            }
            Action::Essence(i) => {
                let e = &data().essences[i];
                let desc = if e.swaps() {
                    s.desc_essence_swap
                } else {
                    s.desc_essence_magic
                };
                ui.label(RichText::new(desc).size(12.0).color(skin().text_dim));
            }
        }
        ui.add_space(4.0);
        match preview(item, a, hints.omens) {
            Err(b) => {
                ui.label(sb(blocked_text(s, b), 12.5).color(DANGER));
            }
            Ok(pv) => {
                outlook_body(ui, s, lang, item, a, hints);
                preview_body(ui, s, lang, a, &pv);
                additions(ui, s, lang, item, &pv);
                let click = if hints.repeats(a) { s.out_repeat } else { s.click_to_use };
                ui.label(RichText::new(click).size(11.0).color(accent_hi()));
            }
        }
        ui.add_space(4.0);
        ui.label(RichText::new(s.odds_note).size(11.0).color(skin().text_faint));
    });
}

/// Sampled outcomes, kept while the item, the currency and the goal stay the same.
fn outlook(ctx: &egui::Context, item: &CraftItem, a: Action, hints: &Hints) -> Option<Outlook> {
    const SAMPLES: u32 = 1500;
    let key = egui::Id::unique((
        "craft-outlook",
        format!("{item:?}{a:?}{:?}{:?}", hints.omens, hints.goals.goals),
    ));
    let slot = egui::Id::unique("craft-outlook-last");
    if let Some((k, v)) = ctx.data(|d| d.get_temp::<(egui::Id, Option<Outlook>)>(slot))
        && k == key
    {
        return v;
    }
    let v = plan::outlook(item, a, hints.omens, &hints.goals.goals, SAMPLES).ok();
    ctx.data_mut(|d| d.insert_temp(slot, (key, v)));
    v
}

/// The item after the currency: its damage or defence and the wanted modifiers.
fn outlook_body(ui: &mut Ui, s: &Ct, lang: Language, item: &CraftItem, a: Action, hints: &Hints) {
    if a.currency().is_some_and(|c| c.kind == CurrencyKind::Fracture) {
        return;
    }
    let Some(o) = outlook(ui.ctx(), item, a, hints) else {
        return;
    };
    let stats = ItemStats::of(item);
    if let (Some([lo, avg, hi]), Some(metric)) = (o.score, stats.metric()) {
        let now = stats.score();
        ui.label(
            RichText::new(format!("{}: {}", s.out_title, metric_name(s, lang, metric)))
                .size(11.0)
                .color(skin().text_faint),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.label(sb(format!("{avg:.0}"), 17.0).color(skin().text));
            if let Some((d, c)) = signed(avg - now) {
                ui.label(sb(d, 12.5).color(c));
            }
            ui.label(RichText::new(s.out_avg).size(12.0).color(skin().text_faint));
        });
        score_range(ui, lo, avg, hi, now);
        ui.label(
            RichText::new(fmt1(s.out_better_fmt, pct(o.better)))
                .size(12.0)
                .color(if o.better >= 0.5 { OK } else { skin().text_dim }),
        );
        ui.add_space(4.0);
    }
    if !hints.goals.goals.is_empty() {
        if o.goal_up >= 0.001 {
            let uses = 1.0 / o.goal_up;
            let mut text = fmt1(s.out_goal_fmt, pct(o.goal_up));
            // Only a currency that can be used again has a price per success.
            if a.currency().is_some_and(|c| c.kind == CurrencyKind::Chaos) {
                text = format!("{text}  ·  {}", fmt1(s.out_goal_uses_fmt, format!("{uses:.0}")));
                if let Some(p) = (hints.price)(a.name()) {
                    text = format!("{text}  ·  ≈ {} ex", format_amount(p * uses));
                }
            }
            ui.label(sb(text, 12.5).color(OK));
        } else if plan::goals_met(item, &hints.goals.goals) < hints.goals.goals.len() {
            ui.label(RichText::new(s.out_goal_none).size(12.0).color(skin().text_faint));
        }
        if o.goal_down >= 0.001 {
            ui.label(
                RichText::new(fmt1(s.out_goal_lose_fmt, pct(o.goal_down)))
                    .size(12.0)
                    .color(WARN),
            );
        }
        ui.add_space(4.0);
    }
}

/// Lowest to highest outcome with the average and where the item is now.
fn score_range(ui: &mut Ui, lo: f64, avg: f64, hi: f64, now: f64) {
    let w = ui.available_width().clamp(200.0, 310.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
    let p = ui.painter();
    let (min, max) = (lo.min(now), hi.max(now));
    let span = (max - min).max(1.0);
    let y = r.top() + 5.0;
    let x = |v: f64| r.left() + 4.0 + (r.width() - 8.0) * ((v - min) / span) as f32;
    let track = Rect::from_min_max(pos2(r.left() + 4.0, y - 2.0), pos2(r.right() - 4.0, y + 2.0));
    p.rect_filled(track, CornerRadius::same(2), skin().bg4);
    let fill = Rect::from_min_max(pos2(x(lo), y - 2.0), pos2(x(hi).max(x(lo) + 2.0), y + 2.0));
    gradient_rect(p, fill, 2, 0.9);
    p.line_segment(
        [pos2(x(now), y - 5.0), pos2(x(now), y + 5.0)],
        Stroke::new(2.0, skin().text),
    );
    p.circle_filled(pos2(x(avg), y), 4.0, accent_hi());
    let font = FontId::proportional(11.0);
    p.text(
        r.left_bottom(),
        Align2::LEFT_BOTTOM,
        format!("{lo:.0}"),
        font.clone(),
        skin().text_dim,
    );
    p.text(
        r.right_bottom(),
        Align2::RIGHT_BOTTOM,
        format!("{hi:.0}"),
        font,
        skin().text_dim,
    );
}

/// The new modifiers that would raise the item's damage or defence most.
fn additions(ui: &mut Ui, s: &Ct, lang: Language, item: &CraftItem, pv: &Preview) {
    let (Some(o), None) = (&pv.adds, pv.removes_from) else {
        return;
    };
    let Some(metric) = ItemStats::of(item).metric() else {
        return;
    };
    let side = match (o.prefixes, o.suffixes) {
        (_, 0) => Some(valtrix_craft::Side::Prefix),
        (0, _) => Some(valtrix_craft::Side::Suffix),
        _ => None,
    };
    let best = plan::best_additions(item, side);
    if best.is_empty() {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!("{}: {}", s.out_best, metric_name(s, lang, metric)))
            .size(11.0)
            .color(skin().text_faint),
    );
    for g in best.iter().take(4) {
        let text = gt::stat_string(data().m(g.id).render(&[])).replace('\n', " / ");
        let gain = signed(g.gain).map(|x| x.0).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (r, _) = ui.allocate_exact_size(vec2(40.0, 16.0), Sense::hover());
            ui.painter()
                .text(r.right_center(), Align2::RIGHT_CENTER, gain, semibold(12.0), OK);
            ui.add(egui::Label::new(RichText::new(text).size(12.0).color(MOD_EXPLICIT)).truncate());
        });
    }
    ui.add_space(4.0);
}

fn preview_body(ui: &mut Ui, s: &Ct, lang: Language, a: Action, pv: &Preview) {
    if let Some(m) = pv.guaranteed {
        ui.label(RichText::new(s.guaranteed).size(11.0).color(skin().text_faint));
        ui.label(RichText::new(data().m(m).render(&[])).size(12.5).color(MOD_CRAFTED));
    }
    let kind = a.currency().map(|c| c.kind);
    if let Some(n) = pv.removes_from {
        let text = match kind {
            Some(CurrencyKind::Fracture) => fmt1(s.fractures_fmt, n),
            _ if pv
                .omens_used
                .iter()
                .any(|&o| rules().omens[o].effect == OmenEffect::RemoveTwo) =>
            {
                fmt1(s.removes_two_fmt, n)
            }
            _ => fmt1(s.removes_fmt, n),
        };
        ui.label(RichText::new(text).size(12.5).color(skin().text));
    }
    if let Some(o) = &pv.adds {
        let head = if pv.removes_from.is_some() && kind != Some(CurrencyKind::Fracture) {
            fmt1(s.adds_avg_fmt, o.total)
        } else if pv.add_count > 1 {
            fmt2(s.adds_n_fmt, pv.add_count, o.total)
        } else {
            fmt1(s.adds_fmt, o.total)
        };
        ui.label(sb(head, 12.5).color(skin().text));
        ui.label(
            RichText::new(fmt2(s.split_fmt, o.prefixes, o.suffixes))
                .size(12.0)
                .color(skin().text_faint),
        );
        odds_bars(ui, s, lang, o);
    }
    if !pv.omens_used.is_empty() {
        let names: Vec<&str> = pv
            .omens_used
            .iter()
            .map(|&o| gt::name(&rules().omens[o].name))
            .collect();
        ui.label(
            RichText::new(fmt1(s.omens_used_fmt, names.join(", ")))
                .size(12.0)
                .color(accent_hi()),
        );
    }
}

/// Top families and tags with share bars.
fn odds_bars(ui: &mut Ui, s: &Ct, lang: Language, o: &PoolOdds) {
    if o.total == 0 {
        return;
    }
    ui.add_space(4.0);
    ui.label(RichText::new(s.likely).size(11.0).color(skin().text_faint));
    for f in o.families.iter().take(5) {
        let share = o.share(f.count);
        share_row(ui, &family_label(f.family), share, MOD_EXPLICIT);
    }
    // Tags over the whole pool.
    let mut tags: Vec<(&str, f64)> = Vec::new();
    for f in &o.families {
        for t in f.family.tags() {
            if !tags.iter().any(|(x, _)| x == t) {
                tags.push((t.as_str(), o.tag_share(t)));
            }
        }
    }
    tags.sort_by(|a, b| b.1.total_cmp(&a.1));
    if !tags.is_empty() {
        ui.add_space(3.0);
        ui.label(RichText::new(s.by_tag).size(11.0).color(skin().text_faint));
        let line = tags
            .iter()
            .take(6)
            .map(|(t, v)| format!("{} {}", tag_label(t, lang), pct(*v)))
            .collect::<Vec<_>>()
            .join("  ·  ");
        ui.add(egui::Label::new(RichText::new(line).size(12.0).color(skin().text_dim)).wrap());
    }
}

pub fn pct(v: f64) -> String {
    let p = v * 100.0;
    if p > 0.0 && p < 1.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

pub fn share_row(ui: &mut Ui, label: &str, share: f64, color: Color32) {
    let w = ui.available_width().max(200.0);
    let (r, _) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
    let p = ui.painter();
    let pct_w = 40.0;
    let bar = Rect::from_min_max(
        pos2(r.right() - pct_w - 56.0, r.center().y - 2.0),
        pos2(r.right() - pct_w - 4.0, r.center().y + 2.0),
    );
    let mut job = egui::text::LayoutJob::single_section(
        label.to_owned(),
        egui::TextFormat::simple(FontId::proportional(12.0), color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(bar.left() - r.left() - 6.0);
    let g = ui.fonts_mut(|f| f.layout_job(job));
    let p2 = ui.painter();
    p2.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, color);
    p.rect_filled(bar, CornerRadius::same(2), skin().bg4);
    let mut fill = bar;
    fill.set_width((bar.width() * share as f32).clamp(2.0, bar.width()));
    gradient_rect(p, fill, 2, 0.9);
    p.text(
        pos2(r.right(), r.center().y),
        Align2::RIGHT_CENTER,
        pct(share),
        semibold(11.0),
        skin().text,
    );
}

fn omen_tooltip(ui: &Ui, s: &Ct, i: usize, active: bool, resp: &egui::Response) {
    let o = &rules().omens[i];
    smooth_tooltip(ui, resp, 300.0, |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.label(sb(gt::name(&o.name), 14.0).color(skin().text));
        ui.label(RichText::new(omen_desc(s, o)).size(12.0).color(skin().text_dim));
        ui.label(
            RichText::new(if active { s.omen_active } else { s.omen_inactive })
                .size(12.0)
                .color(if active { accent_hi() } else { skin().text_faint }),
        );
        if !o.obtainable {
            ui.label(RichText::new(s.omen_unobtainable).size(12.0).color(WARN));
        }
    });
}

/// Localised omen effect: "<currency>: <what changes>".
fn omen_desc(s: &Ct, o: &valtrix_craft::OmenDef) -> String {
    let target = match o.applies_to.first().map(String::as_str) {
        Some("essence_swap") => s.om_essence,
        Some(kind) => rules()
            .currencies
            .iter()
            .find(|c| c.tier == CurrencyTier::Orb && format!("{:?}", c.kind).eq_ignore_ascii_case(kind))
            .map_or(kind, |c| gt::name(&c.name)),
        None => "",
    };
    let f = match o.effect {
        OmenEffect::AddPrefix => s.om_add_prefix_fmt,
        OmenEffect::AddSuffix => s.om_add_suffix_fmt,
        OmenEffect::AddTwo => s.om_add_two_fmt,
        OmenEffect::RemoveLowest => s.om_remove_lowest_fmt,
        OmenEffect::RemovePrefix => s.om_remove_prefix_fmt,
        OmenEffect::RemoveSuffix => s.om_remove_suffix_fmt,
        OmenEffect::RemoveTwo => s.om_remove_two_fmt,
        OmenEffect::MaxPrefixes => s.om_max_prefixes_fmt,
        OmenEffect::MaxSuffixes => s.om_max_suffixes_fmt,
    };
    fmt1(f, target)
}
