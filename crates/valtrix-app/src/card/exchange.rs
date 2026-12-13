// free signals: https://194-242-56-10.sslip.io/m/gh
//! Exchange items (currency, omens, essences, runes, uncut gems …): their price is the
//! Currency Exchange rate from poe.ninja (the Economy page's data), not trade listings.

use std::sync::Arc;

use egui::{Align, Layout, RichText, Sense, Ui, vec2};
use valtrix_economy::{Category, CategoryState, EconItem, EconomyService, Overview};
use valtrix_poe_data::trade_data::resolve_league;
use valtrix_poe_data::{ItemData, Rarity};
use valtrix_pricecheck::currency::{Currency, Rates};

use crate::i18n::{Tr, currency_name, fmt1};
use crate::pages::economy::{age_text, sparkline};
use crate::shared::Shared;
use crate::theme::*;
use crate::widgets::*;

/// What is known about the checked item's exchange rate.
pub enum Quote {
    /// Not traded on the exchange (or not in poe.ninja's data).
    None,
    Loading,
    Failed(String),
    Found(Box<Found>),
}

pub struct Found {
    item: EconItem,
    category: Category,
    rates: Rates,
    /// Size of the checked stack.
    stack: u32,
    state: CategoryState,
}

/// Where to look for an item, the likely category first: each one is a download.
fn categories(name: &str, rarity: Option<&Rarity>) -> Vec<Category> {
    match rarity {
        // The only skill gems on the exchange.
        Some(Rarity::Gem) => return vec![Category::LineageGems],
        Some(Rarity::Currency) => {}
        _ => return Vec::new(),
    }
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let likely = if has(&["Omen of"]) {
        Category::Omens
    } else if has(&["Essence"]) {
        Category::Essences
    } else if has(&["Uncut "]) {
        Category::UncutGems
    } else if has(&["Soul Core"]) {
        Category::SoulCores
    } else if has(&["Idol"]) {
        Category::Idols
    } else if has(&["Catalyst", "Breach"]) {
        Category::Catalysts
    } else if has(&["Alloy", "Verisium"]) {
        Category::Verisium
    } else if has(&["Rune"]) {
        Category::Runes
    } else if has(&["Flux"]) {
        Category::Expedition
    } else if has(&["Liquid "]) {
        Category::LiquidEmotions
    } else if has(&["Collarbone", "Jawbone", "Rib", "Cranium", "Vertebrae"]) {
        Category::AbyssalBones
    } else {
        Category::Currency
    };
    let rest = Category::ALL.into_iter().filter(|c| *c != likely);
    std::iter::once(likely).chain(rest).collect()
}

/// "Stack Size: 1,234/5,000" → 1234; 1 without the line.
fn stack_size(item: &ItemData) -> u32 {
    item.properties
        .iter()
        .find(|p| p.name == "Stack Size")
        .and_then(|p| p.value.as_deref())
        .and_then(|v| v.split('/').next())
        .map(|v| v.chars().filter(char::is_ascii_digit).collect::<String>())
        .and_then(|v| v.parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(1)
}

fn rates(o: &Overview) -> Option<Rates> {
    valtrix_pricecheck::trade::rates_from_divine_values(o.ex_per_div, |id| {
        (id == "chaos" && o.chaos_per_div > 0.0).then(|| 1.0 / o.chaos_per_div)
    })
}

fn find(data: &Arc<Overview>, name: &str) -> Option<EconItem> {
    data.items.iter().find(|i| i.name.eq_ignore_ascii_case(name)).cloned()
}

/// The checked item's exchange rate. Goes through the categories one at a time, so an
/// item found in the first one costs a single download.
pub fn quote(sh: &Shared) -> Quote {
    match &sh.session.item {
        Some(item) => quote_item(&sh.economy, resolve_league(&sh.config.price_check.league), item),
        None => Quote::None,
    }
}

fn quote_item(econ: &EconomyService, league: &str, item: &ItemData) -> Quote {
    let name = item.display_name();
    let mut failed = None;
    for category in categories(name, item.rarity.as_ref()) {
        econ.ensure(league, category);
        let state = econ.state(league, category);
        match &state.data {
            Some(data) => {
                if let (Some(found), Some(rates)) = (find(data, name), rates(data)) {
                    return Quote::Found(Box::new(Found {
                        item: found,
                        category,
                        rates,
                        stack: stack_size(item),
                        state,
                    }));
                }
            }
            None if state.loading => return Quote::Loading,
            None => failed = failed.or(state.error),
        }
    }
    failed.map_or(Quote::None, Quote::Failed)
}

impl Found {
    fn each_ex(&self) -> f64 {
        self.item.value_div * self.rates.rate(Currency::Divine)
    }

    /// The item itself when it is one of the main currencies: "1 div = 1 div" says nothing.
    fn own(&self) -> Option<Currency> {
        Currency::from_trade_id(&self.item.id)
    }

    /// The currencies the rate can be shown in.
    fn choices(&self, ex: f64) -> Vec<Currency> {
        Currency::MAIN
            .into_iter()
            .filter(|c| Some(*c) != self.own() && self.rates.rate(*c) > 0.0)
            .filter(|c| self.rates.from_exalted(ex, *c) >= 0.005)
            .collect()
    }

    /// The currency poe.ninja measured the price in (the one the item is traded for
    /// most), when it is one of the main ones.
    fn pair(&self) -> Option<Currency> {
        let (id, _) = self.item.pair.as_ref()?;
        Currency::from_trade_id(id).filter(|c| Some(*c) != self.own())
    }

    /// The currency chosen on the card or in the settings, else the one the price was
    /// measured in (the others are that one converted), else the most readable one.
    fn currency(&self, sh: &Shared, ex: f64) -> Currency {
        let choices = self.choices(ex);
        sh.overlay
            .currency
            .or_else(|| super::forced_currency(sh.config.price_check.display_currency))
            .or_else(|| self.pair())
            .or_else(|| Some(self.rates.display(ex).currency))
            .filter(|c| choices.contains(c))
            .or_else(|| choices.first().copied())
            .unwrap_or(Currency::Exalted)
    }
}

/// The price block of an item without a valuation from listings.
pub fn hero(ui: &mut Ui, sh: &mut Shared, t: &Tr) {
    let found = match quote(sh) {
        Quote::Found(f) => f,
        Quote::Loading => {
            ui.label(RichText::new(t.econ_loading).size(12.5).color(skin().text_dim));
            ui.add_space(10.0);
            skeleton(ui, 150.0, 34.0);
            return;
        }
        Quote::Failed(e) => {
            ui.label(sb(t.econ_error_title, 15.0).color(DANGER));
            ui.label(RichText::new(e).size(12.5).color(skin().text_dim));
            return;
        }
        Quote::None => {
            ui.label(sb(t.unsupported_title, 15.0).color(skin().text_dim));
            ui.label(RichText::new(t.unsupported_hint).size(12.5).color(skin().text_faint));
            return;
        }
    };
    let total = found.each_ex() * f64::from(found.stack);
    let cur = found.currency(sh, total);
    ui.horizontal(|ui| {
        caption(ui, t.exchange_title);
        if let Some(ch) = found.item.change_7d {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let color = if ch >= 0.0 { OK } else { DANGER };
                ui.label(RichText::new(format!("{ch:+.0}%")).size(12.5).color(color))
                    .on_hover_text(t.econ_col_change);
                let (rect, _) = ui.allocate_exact_size(vec2(64.0, 20.0), Sense::hover());
                sparkline(ui.painter(), rect, &found.item.sparkline, color);
            });
        }
    });
    ui.add_space(2.0);
    let (amount, _) = price_parts(&found.rates, total, Some(cur));
    money(ui, &amount, cur, 38.0, skin().text, Some(currency_name(t, cur)));
    if found.stack > 1 {
        let (each, _) = price_parts(&found.rates, found.each_ex(), Some(cur));
        money(
            ui,
            &format!("{} × {each}", found.stack),
            cur,
            13.0,
            skin().text_dim,
            None,
        );
    }
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        let others: Vec<_> = found.choices(total).into_iter().filter(|c| *c != cur).collect();
        if !others.is_empty() {
            ui.label(RichText::new("≈").size(12.0).color(skin().text_faint));
        }
        for c in others {
            if super::currency_option(ui, t, &found.rates, total, c) {
                sh.overlay.currency = Some(c);
            }
        }
    });
    // Shown in another currency than the one the market trades it for: say that the
    // number is a conversion.
    if let Some(pair) = found.pair().filter(|p| *p != cur) {
        ui.add_space(2.0);
        ui.label(
            RichText::new(fmt1(t.econ_converted_fmt, currency_name(t, pair)))
                .size(11.5)
                .color(WARN),
        )
        .on_hover_text(t.econ_converted_tip);
    }
    ui.add_space(8.0);
    let age = found.state.data_time().and_then(|at| at.elapsed().ok());
    let updated = match age.map(|a| a.as_secs()) {
        Some(0..60) => t.econ_updated_now.to_owned(),
        Some(secs) => fmt1(t.econ_updated_fmt, age_text(t, secs)),
        None => String::new(),
    };
    ui.label(
        RichText::new(format!("poe.ninja  ·  {updated}"))
            .size(12.0)
            .color(skin().text_faint),
    )
    .on_hover_text(t.econ_note);
}

/// The same in one line (compact layout).
pub fn strip(ui: &mut Ui, sh: &mut Shared, t: &Tr) {
    match quote(sh) {
        Quote::Found(f) => {
            let total = f.each_ex() * f64::from(f.stack);
            let cur = f.currency(sh, total);
            let choices = f.choices(total);
            let at = choices.iter().position(|c| *c == cur).map_or(0, |i| i + 1);
            let next = choices.get(at).or(choices.first()).copied().unwrap_or(cur);
            let (amount, _) = price_parts(&f.rates, total, Some(cur));
            if money(ui, &amount, cur, 22.0, skin().text, None)
                .interact(Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(fmt1(t.show_in_fmt, currency_name(t, next)))
                .clicked()
            {
                sh.overlay.currency = Some(next);
            }
            if f.stack > 1 {
                let (each, _) = price_parts(&f.rates, f.each_ex(), Some(cur));
                ui.label(
                    RichText::new(format!("{} × {each}", f.stack))
                        .size(12.0)
                        .color(skin().text_faint),
                );
            }
        }
        Quote::Loading => {
            ui.label(RichText::new(t.econ_loading).color(skin().text_dim));
        }
        Quote::Failed(e) => {
            ui.label(RichText::new(t.econ_error_title).color(DANGER))
                .on_hover_text(e);
        }
        Quote::None => {
            ui.label(RichText::new(t.unsupported_title).color(skin().text_dim))
                .on_hover_text(t.unsupported_hint);
        }
    }
}

/// Refresh and the source's page, instead of the listing search buttons. False when the
/// item has no exchange rate (then the usual buttons are drawn).
pub fn actions(ui: &mut Ui, sh: &Shared, t: &Tr) -> bool {
    let Quote::Found(f) = quote(sh) else {
        return false;
    };
    ui.horizontal(|ui| {
        let can = f.state.can_refresh();
        let resp = ui.add_enabled_ui(can, |ui| icon_text_button(ui, Icon::Refresh, t.btn_refresh, false));
        if resp.inner.clicked() {
            let league = resolve_league(&sh.config.price_check.league);
            sh.economy.refresh(league, f.category);
        }
        if !can && !f.state.loading {
            resp.response.on_hover_text(t.econ_refresh_wait);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_text_button(ui, Icon::External, "poe.ninja", false)
                .on_hover_text(t.econ_open_ninja)
                .clicked()
            {
                let _ = open::that("https://poe.ninja/poe2/economy");
            }
        });
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use valtrix_poe_data::parse_item;

    fn overview() -> Arc<Overview> {
        let json = include_str!("../../../valtrix-economy/tests/fixtures/currency.json");
        Arc::new(valtrix_economy::parse_overview(json).unwrap())
    }

    fn found(text: &str) -> Found {
        let item = parse_item(text).unwrap().item;
        let data = overview();
        Found {
            item: find(&data, item.display_name()).expect("on the exchange"),
            category: Category::Currency,
            rates: rates(&data).unwrap(),
            stack: stack_size(&item),
            state: CategoryState::default(),
        }
    }

    #[test]
    fn a_russian_stack_of_divines_is_priced_whole() {
        let f = found(
            "Класс предмета: Валюта\nРедкость: Валюта\nБожественная сфера\n--------\nРазмер стопки: 2/10\n--------\nИзменяет значения\n",
        );
        assert_eq!(f.stack, 2);
        assert!((f.each_ex() - overview().ex_per_div).abs() < 1e-6);
        // A divine is not priced in divines.
        assert_eq!(f.choices(f.each_ex()), [Currency::Exalted, Currency::Chaos]);
    }

    #[test]
    fn big_stacks_and_single_items() {
        let stack = |line: &str| {
            let text = format!("Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\n{line}\n");
            stack_size(&parse_item(&text).unwrap().item)
        };
        assert_eq!(stack("Stack Size: 1,234/5,000"), 1234);
        assert_eq!(stack("Stack Size: 1\u{a0}234/5000"), 1234);
        assert_eq!(stack("Reforges a rare item"), 1);
    }

    #[test]
    fn the_likely_category_comes_first() {
        let cur = Some(&Rarity::Currency);
        assert_eq!(categories("Divine Orb", cur)[0], Category::Currency);
        assert_eq!(categories("Omen of Gambling", cur)[0], Category::Omens);
        assert_eq!(categories("Uncut Skill Gem (Level 19)", cur)[0], Category::UncutGems);
        assert_eq!(categories("Adept Rune", cur).len(), Category::ALL.len());
        assert_eq!(categories("Fireball", Some(&Rarity::Gem)), [Category::LineageGems]);
        assert!(categories("Gold Ring", Some(&Rarity::Normal)).is_empty());
    }
}
