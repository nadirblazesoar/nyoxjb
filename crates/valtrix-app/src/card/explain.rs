// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! "Why this price": the search ladder and the reasons behind the confidence.

use egui::{Align2, RichText, Sense, Ui, vec2};
use valtrix_pricecheck::currency::{Currency, Rates};
use valtrix_pricecheck::valuation::{Reason, ValuationResult};

use super::{price_currency, step_text};
use crate::i18n::{Tr, fmt1, fmt2};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

pub fn show(ui: &mut Ui, sh: &Shared, t: &Tr, r: &ValuationResult) {
    let forced = Some(price_currency(sh, r));
    ui.add_space(2.0);
    caption(ui, &t.explain_steps.to_uppercase());
    for (i, step) in r.steps.iter().enumerate() {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
            let active = step.median_ex.is_some();
            ui.painter()
                .circle_filled(rect.center(), 9.0, if active { accent_lo() } else { skin().bg3 });
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                regular(12.0),
                if active { accent_hi() } else { skin().text_faint },
            );
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(step_text(t, step.kind)).strong());
                    if step.by_class {
                        chip(ui, t.by_class, skin().text_dim, skin().bg3);
                    }
                });
                let line = match step.median_ex {
                    Some(m) => {
                        let (a, c) = price_parts(&r.rates, m, forced);
                        fmt2(t.step_found_fmt, step.total, format!("{a} {}", c.short()))
                    }
                    None => format!("{} · {}", step.total, t.step_no_median),
                };
                ui.label(RichText::new(line).size(12.0).color(skin().text_dim));
                if let Some((n, stats)) = &step.any_of {
                    ui.label(
                        RichText::new(fmt2(t.step_any_of_fmt, n, stats.join("; ")))
                            .size(12.0)
                            .color(skin().text_faint),
                    );
                }
                if !step.stats_dropped.is_empty() {
                    ui.label(
                        RichText::new(format!("{} {}", t.dropped, step.stats_dropped.join("; ")))
                            .size(12.0)
                            .color(skin().text_faint),
                    );
                }
            });
        });
    }
    if let Some(p) = r.combination_premium.filter(|p| p.is_finite()) {
        ui.add_space(2.0);
        ui.label(RichText::new(fmt1(t.premium_fmt, format!("{p:.2}"))).color(accent()));
    }
    ui.add_space(4.0);
    for reason in &r.reasons {
        let (text, color) = match reason {
            Reason::Analogs { used, close } => (fmt2(t.reason_analogs_fmt, used, close), skin().text_dim),
            Reason::Spread(s) => (fmt1(t.reason_spread_fmt, format!("{:.0}", s * 100.0)), skin().text_dim),
            Reason::FreshShare(f) => (fmt1(t.reason_fresh_fmt, format!("{:.0}", f * 100.0)), skin().text_dim),
            Reason::RelaxedSearch(k) => (fmt1(t.reason_relaxed_fmt, step_text(t, *k)), WARN),
            Reason::NoListings => (t.reason_no_listings.to_owned(), WARN),
            Reason::TooFewAnalogs => (t.reason_too_few.to_owned(), WARN),
            Reason::DemoData => (t.reason_demo.to_owned(), WARN),
            Reason::Market { total, sellers } => (fmt2(t.reason_market_fmt, total, sellers), skin().text_dim),
            Reason::ThinMarket { sellers } => (fmt1(t.reason_thin_fmt, sellers), WARN),
            Reason::CheapestSample { seen, total } => (fmt2(t.reason_cheapest_fmt, seen, total), skin().text_dim),
            Reason::RollAdjusted { count } => (fmt1(t.reason_roll_adj_fmt, count), skin().text_dim),
            Reason::FewCloseAnalogs { close, nearest_ex, .. } => {
                let nearest = nearest_ex.map_or_else(|| "—".to_owned(), |ex| price_text(&r.rates, ex, forced));
                (fmt2(t.reason_few_close_fmt, close, nearest), WARN)
            }
            Reason::PriceFloor { floor_ex } => {
                (fmt1(t.reason_floor_fmt, price_text(&r.rates, *floor_ex, forced)), WARN)
            }
        };
        ui.label(RichText::new(format!("• {text}")).size(12.5).color(color));
    }
    // The "asking prices, not sales" note sits under the listings already.
}

/// "12 div" / "350 ex": a price in the display currency, for reason lines.
fn price_text(rates: &Rates, ex: f64, forced: Option<Currency>) -> String {
    let (amount, cur) = price_parts(rates, ex, forced);
    format!("{amount} {}", cur.short())
}
