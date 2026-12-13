// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! "For your build": the checked item put on the saved Path of Building build by the
//! embedded engine ([`crate::engine::EngineService::item`]), slot by slot.

use std::sync::Arc;

use egui::{RichText, Spinner, Ui};
use valtrix_core::config::Language;
use valtrix_pobcalc::{ItemCompare, SlotCompare, Stats};
use valtrix_poe_data::{ItemData, Rarity, trade_data};

use crate::engine::Poll;
use crate::game_text;
use crate::i18n::{Tr, fmt1};
use crate::shared::Shared;
use crate::theme::*;

/// The item and the build to put it on, when the item is gear and a Path of Building
/// build is saved.
pub fn target(sh: &Shared, item: &ItemData) -> Option<(Arc<str>, String)> {
    let xml = sh.my_build.clone()?;
    if matches!(item.rarity, Some(Rarity::Currency | Rarity::Gem)) {
        return None;
    }
    let category = trade_data::category_for_class(item.item_class.as_deref()?)?;
    let gear = ["weapon.", "armour.", "accessory.", "jewel", "flask."]
        .iter()
        .any(|p| category.starts_with(p));
    if !gear {
        return None;
    }
    // The engine reads English item text.
    let text = sh.last_text.as_deref()?;
    let text = valtrix_poe_data::client_lang::to_english(text).map_or_else(|| text.to_owned(), |(en, _)| en);
    Some((xml, text))
}

/// Section body.
pub fn show(ui: &mut Ui, sh: &Shared, t: &Tr, xml: &Arc<str>, text: &str) {
    // The section is open: the engine stays for the next item.
    sh.engine.touch();
    compare(ui, t, sh.config.general.language, sh.engine.item(xml, text));
    ui.add_space(6.0);
    ui.label(RichText::new(t.fit_tip).size(11.0).color(skin().text_faint));
}

/// The engine's answer for an item: a spinner, the error, or a card per slot (the
/// Price Checker and the Crafting page).
pub fn compare(ui: &mut Ui, t: &Tr, lang: Language, answer: Poll<Arc<ItemCompare>>) {
    match answer {
        Poll::Waiting => {
            ui.horizontal(|ui| {
                ui.add(Spinner::new().size(13.0).color(accent()));
                ui.label(RichText::new(t.fit_running).size(12.0).color(skin().text_faint));
            });
        }
        Poll::Failed(e) => {
            ui.label(RichText::new(fmt1(t.fit_failed_fmt, &e)).size(12.0).color(DANGER));
        }
        Poll::Ready(cmp) => slots(ui, t, lang, &cmp),
    }
}

fn slots(ui: &mut Ui, t: &Tr, lang: Language, cmp: &ItemCompare) {
    if cmp.slots.is_empty() {
        ui.label(RichText::new(t.fit_no_slot).size(12.0).color(skin().text_faint));
        return;
    }
    // The two best places for it (rings, weapon sets, jewel sockets have several).
    let mut order: Vec<&SlotCompare> = cmp.slots.iter().collect();
    order.sort_by(|a, b| score(&cmp.base, &b.stats).total_cmp(&score(&cmp.base, &a.stats)));
    for (i, slot) in order.iter().take(2).enumerate() {
        if i > 0 {
            ui.add_space(6.0);
        }
        slot_card(ui, t, lang, &cmp.base, slot);
    }
}

/// One slot: what is replaced, a verdict, damage and EHP, then the other changes in
/// two columns. Painted at the width it is given (never widens the card).
fn slot_card(ui: &mut Ui, t: &Tr, lang: Language, base: &Stats, slot: &SlotCompare) {
    let dps = pct(slot.stats.dps.max(slot.stats.full_dps), base.dps.max(base.full_dps));
    let ehp = pct(slot.stats.ehp, base.ehp);
    let rest = changes(t, lang, base, &slot.stats);
    let (d, e) = (dps.unwrap_or(0.0), ehp.unwrap_or(0.0));
    let (verdict, vcolor) = if d.abs() < 0.5 && e.abs() < 0.5 {
        (t.fit_same, skin().text_faint)
    } else if d > -0.5 && e > -0.5 {
        (t.fit_better, OK)
    } else if d < 0.5 && e < 0.5 {
        (t.fit_worse, DANGER)
    } else {
        (t.fit_mixed, WARN)
    };
    let (kicker, title, sub) = match &slot.replaced {
        Some(name) => {
            // Path of Building's `Name, Base`; unique names and bases in the game language
            // (rare names are random words and stay as they are).
            let (n, b) = name.split_once(", ").unwrap_or((name, ""));
            (
                t.fit_instead,
                game_text::name(n).to_owned(),
                game_text::name(b).to_owned(),
            )
        }
        None => (t.fit_empty, slot_name(t, lang, &slot.slot), String::new()),
    };

    egui::Frame::new()
        .fill(skin().bg2)
        .stroke(egui::Stroke::new(1.0, skin().border_soft))
        .corner_radius(egui::CornerRadius::same(R_MD))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            // Header: "instead of" + item name, verdict on the right. A narrow card puts
            // the base on its own line.
            let narrow = w < 300.0 && !sub.is_empty();
            let height = if narrow { 44.0 } else { 30.0 };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), egui::Sense::hover());
            let p = ui.painter_at(rect.expand(2.0));
            let vfont = semibold(11.0);
            let vg = p.layout_no_wrap(verdict.to_owned(), vfont, vcolor);
            let vrect = egui::Rect::from_min_size(
                egui::pos2(rect.right() - vg.size().x - 14.0, rect.top() + 1.0),
                egui::vec2(vg.size().x + 14.0, vg.size().y + 4.0),
            );
            p.rect_filled(vrect, egui::CornerRadius::same(R_SM), vcolor.gamma_multiply(0.14));
            p.galley(vrect.min + egui::vec2(7.0, 2.0), vg, vcolor);
            let text_w = (vrect.left() - rect.left() - 8.0).max(40.0);
            let line = |text: String, font: egui::FontId, color: egui::Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
                job.wrap = egui::text::TextWrapping::truncate_at_width(text_w);
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let k = line(kicker.to_uppercase(), semibold(11.0), skin().text_faint);
            let kh = k.size().y;
            p.galley(rect.left_top(), k, skin().text_faint);
            let title_line = if narrow || sub.is_empty() {
                title
            } else {
                format!("{title}  ·  {sub}")
            };
            let tg = line(title_line, semibold(12.5), skin().text);
            let th = tg.size().y;
            p.galley(rect.left_top() + egui::vec2(0.0, kh + 2.0), tg, skin().text);
            if narrow {
                // Under the verdict too: the full width.
                let mut job = egui::text::LayoutJob::simple_singleline(sub, regular(12.0), skin().text_dim);
                job.wrap = egui::text::TextWrapping::truncate_at_width(w);
                let bg = ui.fonts_mut(|f| f.layout_job(job));
                p.galley(rect.left_top() + egui::vec2(0.0, kh + th + 3.0), bg, skin().text_dim);
            }

            ui.add_space(6.0);
            // Damage and EHP, large.
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 36.0), egui::Sense::hover());
            let p = ui.painter_at(rect);
            for (i, (label, v)) in [("DPS", dps), ("EHP", ehp)].into_iter().enumerate() {
                let x = rect.left() + i as f32 * w / 2.0;
                p.text(
                    egui::pos2(x, rect.top()),
                    egui::Align2::LEFT_TOP,
                    label,
                    semibold(11.0),
                    skin().text_faint,
                );
                let (text, color) = match v {
                    Some(v) if v.abs() >= 0.05 => (signed(v, true), gain(v)),
                    Some(_) => ("0%".to_owned(), skin().text_faint),
                    None => ("—".to_owned(), skin().text_faint),
                };
                p.text(
                    egui::pos2(x, rect.top() + 13.0),
                    egui::Align2::LEFT_TOP,
                    text,
                    semibold(17.0),
                    color,
                );
            }

            if !rest.is_empty() {
                ui.add_space(6.0);
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, 1.0), egui::Sense::hover());
                ui.painter()
                    .hline(r.x_range(), r.center().y, egui::Stroke::new(1.0, skin().border_soft));
                ui.add_space(6.0);
                // Two columns of "label   value" (one in a narrow column).
                let cols = if w >= 300.0 { 2 } else { 1 };
                let col = (w - 16.0 * (cols - 1) as f32) / cols as f32;
                for pair in rest.chunks(cols) {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 18.0), egui::Sense::hover());
                    let p = ui.painter_at(rect);
                    for (i, (label, value, delta)) in pair.iter().enumerate() {
                        let x = rect.left() + i as f32 * (col + 16.0);
                        let y = rect.center().y;
                        let vr = p.text(
                            egui::pos2(x + col, y),
                            egui::Align2::RIGHT_CENTER,
                            value,
                            semibold(12.0),
                            gain(*delta),
                        );
                        let mut job =
                            egui::text::LayoutJob::simple_singleline(label.clone(), regular(12.0), skin().text_dim);
                        job.wrap = egui::text::TextWrapping::truncate_at_width((vr.left() - x - 6.0).max(10.0));
                        let lg = ui.fonts_mut(|f| f.layout_job(job));
                        let ly = y - lg.size().y / 2.0;
                        p.galley(egui::pos2(x, ly), lg, skin().text_dim);
                    }
                }
            }
        });
}

fn gain(v: f64) -> egui::Color32 {
    if v > 0.0 { OK } else { DANGER }
}

/// How much better the build is with the item there: damage and effective hit pool
/// changes in percent, added up.
fn score(base: &Stats, new: &Stats) -> f64 {
    pct(new.dps, base.dps).unwrap_or(0.0) + pct(new.ehp, base.ehp).unwrap_or(0.0)
}

fn pct(new: f64, old: f64) -> Option<f64> {
    (old.abs() > 1e-6 && new.is_finite()).then(|| (new / old - 1.0) * 100.0)
}

/// Path of Building's slot (`Ring 1`, `Weapon 1 Swap`, `Jewel 26725`) in the
/// interface language, with the Build page's slot names.
fn slot_name(t: &Tr, lang: Language, slot: &str) -> String {
    let b = crate::pages::build::strings::bt(lang);
    let (kind, n) = match slot.rsplit_once(' ') {
        Some((k, n)) if n.chars().all(|c| c.is_ascii_digit()) => (k, Some(n)),
        _ => (slot, None),
    };
    let name = match kind {
        "Weapon" if n == Some("1") => b.slot_weapon,
        "Weapon" => b.slot_offhand,
        "Weapon 1 Swap" => b.slot_weapon_swap,
        "Weapon 2 Swap" => b.slot_offhand_swap,
        "Helmet" => b.slot_helmet,
        "Body Armour" => b.slot_body,
        "Gloves" => b.slot_gloves,
        "Boots" => b.slot_boots,
        "Belt" => b.slot_belt,
        "Amulet" => b.slot_amulet,
        "Ring" => b.slot_ring,
        "Flask" => b.slot_flask,
        "Charm" => b.slot_charm,
        "Jewel" => return t.fit_jewel_socket.to_owned(),
        _ => return slot.to_owned(),
    };
    match (kind, n) {
        ("Ring" | "Flask" | "Charm", Some(n)) => format!("{name} {n}"),
        _ => name.to_owned(),
    }
}

/// The other changed numbers: (label, `+143` / `+8%`, change).
fn changes(t: &Tr, lang: Language, base: &Stats, new: &Stats) -> Vec<(String, String, f64)> {
    let flat: [(&str, f64, f64, f64, bool); 15] = [
        (t.fit_life, new.life, base.life, 1.0, false),
        (t.fit_es, new.es, base.es, 1.0, false),
        (t.fit_mana, new.mana, base.mana, 1.0, false),
        (t.fit_spirit, new.spirit, base.spirit, 1.0, false),
        (t.fit_armour, new.armour, base.armour, 1.0, false),
        (t.fit_evasion, new.evasion, base.evasion, 1.0, false),
        (t.fit_block, new.block, base.block, 0.5, true),
        (t.fit_fire, new.fire, base.fire, 0.5, true),
        (t.fit_cold, new.cold, base.cold, 0.5, true),
        (t.fit_lightning, new.lightning, base.lightning, 0.5, true),
        (t.fit_chaos, new.chaos, base.chaos, 0.5, true),
        (t.fit_move, new.move_speed * 100.0, base.move_speed * 100.0, 0.5, true),
        (t.fit_str, new.str, base.str, 1.0, false),
        (t.fit_dex, new.dex, base.dex, 1.0, false),
        (t.fit_int, new.int, base.int, 1.0, false),
    ];
    flat.into_iter()
        .filter_map(|(label, new, old, min, is_pct)| {
            let d = new - old;
            (d.is_finite() && d.abs() >= min).then(|| {
                let value = if is_pct {
                    signed(d, true)
                } else {
                    let n = grouped(d.abs(), lang);
                    if d < 0.0 { format!("−{n}") } else { format!("+{n}") }
                };
                (capitalize(label), value, d)
            })
        })
        .collect()
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// `+14%` / `−3.5%`.
fn signed(v: f64, percent: bool) -> String {
    let s = if v.abs() >= 10.0 || v.fract().abs() < 0.05 {
        format!("{v:+.0}")
    } else {
        format!("{v:+.1}")
    };
    let s = s.replace('-', "−");
    if percent { format!("{s}%") } else { s }
}

/// `1 234` (`1,234` in English).
fn grouped(v: f64, lang: valtrix_core::config::Language) -> String {
    let digits = (v.round() as i64).unsigned_abs().to_string();
    let sep = if lang == valtrix_core::config::Language::En {
        ','
    } else {
        ' '
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}
