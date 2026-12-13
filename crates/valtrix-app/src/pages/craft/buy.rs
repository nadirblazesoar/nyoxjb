// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! "The finished item": what the item being crafted costs when bought ready-made, next
//! to what the craft is expected to cost.
//!
//! One search on the trade site, on a click: this base with the wanted modifiers at the
//! wanted tier or better (the lowest roll of that tier). Nothing is searched by itself.
//! The other button only builds the link to the same search.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, channel};

use egui::{RichText, Ui};
use valtrix_craft::advice::Strategy;
use valtrix_craft::data::data;
use valtrix_craft::item::RolledMod;
use valtrix_craft::{CraftItem, Goal, Rarity};
use valtrix_poe_data::{ItemData, ModKind, parse_item};
use valtrix_pricecheck::currency::format_amount;
use valtrix_pricecheck::demo::DemoMarket;
use valtrix_pricecheck::filters::{DefaultTicks, FilterDefaults, SearchFilters};
use valtrix_pricecheck::market::MarketSource;
use valtrix_pricecheck::valuation::{ValuationConfig, run_valuation};

use super::strings::Ct;
use crate::i18n::{fmt1, fmt2};
use crate::theme::*;
use crate::widgets::*;

/// What the search found.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Found {
    /// The cheapest listing, in exalted orbs.
    cheapest_ex: Option<f64>,
    /// Listings on the market (the cheapest ten are looked at).
    total: usize,
    demo: bool,
}

enum State {
    Running(Receiver<Result<Found, String>>),
    Done(Result<Found, String>),
}

/// The search of one item and goal (`key`), kept until either changes.
#[derive(Default)]
pub(super) struct Buy {
    state: Option<(u64, State)>,
}

/// The item with nothing but the wanted modifiers, each at the worst tier that still
/// counts and at that tier's lowest roll: what a search for "this or better" asks for.
pub(super) fn finished(item: &CraftItem, goals: &[Goal]) -> CraftItem {
    let mut out = item.clone();
    out.rarity = Rarity::Rare;
    out.name = None;
    out.corrupted = false;
    out.enchants.clear();
    out.runes.clear();
    out.affixes.clear();
    for g in goals {
        let Some(f) = g.family(item.base) else {
            continue;
        };
        // Tier 1 is `mods[0]`; a tier the item level cannot give is still a fair floor.
        let at = (g.max_tier.max(1) as usize - 1).min(f.mods.len().saturating_sub(1));
        let Some(&id) = f.mods.get(at) else {
            continue;
        };
        let mut m = RolledMod::middle(id);
        m.values = data().m(id).ranges().map(|(lo, _, _)| lo).collect();
        out.affixes.push(m);
    }
    out
}

/// The search for [`finished`]: the base and every wanted modifier from its lowest roll.
/// Also how many of the wanted lines the trade site cannot be asked for.
pub(super) fn search(
    item: &CraftItem,
    goals: &[Goal],
    max_age_days: u32,
    league: &str,
) -> Option<(SearchFilters, ItemData, usize, String)> {
    let parsed = parse_item(&finished(item, goals).copy_text()).ok()?.item;
    let defaults = FilterDefaults {
        max_age_days,
        ticks: DefaultTicks::KeyMods,
        ..FilterDefaults::default()
    };
    let mut f = SearchFilters::from_item(&parsed, &defaults);
    for s in &mut f.stats {
        s.enabled = matches!(s.kind, ModKind::Explicit) && s.item_value.is_some();
        s.min = s.item_value;
        s.max = None;
    }
    for p in &mut f.props {
        p.enabled = false;
    }
    for t in &mut f.totals {
        t.enabled = false;
    }
    f.use_item_level = false;
    f.single_mod = None;
    f.corrupted = None;
    if f.enabled_stats().count() == 0 {
        return None;
    }
    let link = valtrix_pricecheck::trade_url::build(&f, &parsed, valtrix_poe_data::trade_data::Lang::En, league);
    Some((f, parsed, link.unmapped, link.url))
}

impl Buy {
    fn poll(&mut self) {
        if let Some((key, State::Running(rx))) = &self.state
            && let Ok(result) = rx.try_recv()
        {
            self.state = Some((*key, State::Done(result)));
        }
    }

    /// One search on a worker thread. `market`: the trade source, or `None` for the
    /// built-in demo data.
    fn start(
        &mut self,
        ctx: &egui::Context,
        key: u64,
        filters: SearchFilters,
        parsed: &ItemData,
        market: Option<Arc<dyn MarketSource>>,
    ) {
        let source: Arc<dyn MarketSource> = match market {
            Some(m) => m,
            None => Arc::new(DemoMarket::for_item(parsed)),
        };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("craft-buy".into()).spawn(move || {
            let cfg = ValuationConfig {
                max_steps: 1,
                ..ValuationConfig::default()
            };
            let result = run_valuation(source.as_ref(), &filters, &cfg, &AtomicBool::new(false), |_| {})
                .map(|r| Found {
                    cheapest_ex: r.listings.iter().map(|l| l.price_ex).min_by(f64::total_cmp),
                    total: r.total_found,
                    demo: r.is_demo,
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        if spawned.is_ok() {
            self.state = Some((key, State::Running(rx)));
        }
    }

    /// The card. `craft`: the whole craft played for the same item and goal, if it was.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        s: &Ct,
        key: u64,
        item: &CraftItem,
        goals: &[Goal],
        craft: Option<&Strategy>,
        market: Option<Arc<dyn MarketSource>>,
        max_age_days: u32,
        league: &str,
        dev_run: bool,
    ) {
        self.poll();
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sb(s.as_buy_title, 15.0).color(skin().text));
            ui.label(RichText::new(s.as_buy_hint).size(12.0).color(skin().text_faint));
            ui.add_space(8.0);
            let Some((filters, parsed, unmapped, url)) = search(item, goals, max_age_days, league) else {
                ui.label(RichText::new(s.as_buy_no_search).size(12.0).color(WARN));
                return;
            };
            let busy = matches!(&self.state, Some((k, State::Running(_))) if *k == key);
            if dev_run && self.state.is_none() {
                self.start(ui.ctx(), key, filters.clone(), &parsed, market.clone());
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(!busy, |ui| primary_button(ui, s.as_buy_btn))
                    .inner
                    .clicked()
                {
                    self.start(ui.ctx(), key, filters, &parsed, market);
                }
                if icon_text_button(ui, Icon::External, s.as_buy_open, false).clicked()
                    && let Err(e) = open::that(&url)
                {
                    tracing::warn!("opening trade link failed: {e}");
                }
                if busy {
                    ui.add(egui::Spinner::new().size(14.0).color(accent()));
                    ui.label(RichText::new(s.as_buy_running).size(12.0).color(skin().text_dim));
                }
            });
            if unmapped > 0 {
                ui.add_space(4.0);
                ui.label(
                    RichText::new(fmt1(s.as_buy_unmapped_fmt, unmapped))
                        .size(12.0)
                        .color(WARN),
                );
            }
            // A result for another item or another goal is not shown.
            let Some((k, State::Done(result))) = &self.state else {
                return;
            };
            if *k != key {
                return;
            }
            ui.add_space(8.0);
            match result {
                Err(e) => {
                    ui.label(RichText::new(e).size(12.0).color(DANGER));
                }
                Ok(found) => result_lines(ui, s, found, craft),
            }
        });
    }
}

fn result_lines(ui: &mut Ui, s: &Ct, found: &Found, craft: Option<&Strategy>) {
    let Some(cheapest) = found.cheapest_ex else {
        ui.label(sb(s.as_buy_none, 14.0).color(skin().text_dim));
        return;
    };
    ui.label(sb(fmt2(s.as_buy_found_fmt, format_amount(cheapest), found.total), 14.0).color(skin().text));
    if found.demo {
        ui.label(RichText::new(s.as_buy_demo).size(12.0).color(WARN));
    }
    // Against the craft's typical cost, when the craft was played and its currency priced.
    match craft.filter(|c| c.success > 0.0).and_then(|c| c.median_ex) {
        Some(typical) if cheapest <= typical => {
            ui.label(
                RichText::new(fmt1(s.as_buy_cheaper_fmt, format_amount(typical)))
                    .size(12.5)
                    .color(OK),
            )
            .on_hover_text(s.odds_note);
        }
        Some(typical) => {
            ui.label(
                RichText::new(fmt1(s.as_craft_cheaper_fmt, format_amount(typical)))
                    .size(12.5)
                    .color(OK),
            )
            .on_hover_text(s.odds_note);
        }
        None => {
            ui.label(RichText::new(s.as_buy_need_run).size(12.0).color(skin().text_faint));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_finished_item_is_searched_by_its_wanted_modifiers_only() {
        let text = include_str!("../../../../../tests/fixtures/items/ee2/RareItem.txt");
        let item = valtrix_craft::import::import_text(text).unwrap().item;
        let pool = valtrix_craft::pool::base_pool(item.base);
        let f = pool.families.iter().find(|f| f.mods.len() >= 3).unwrap();
        let goal = Goal {
            family: f.key.clone(),
            side: f.side,
            max_tier: 3,
        };
        let done = finished(&item, std::slice::from_ref(&goal));
        assert_eq!(done.affixes.len(), 1);
        assert_eq!(done.affixes[0].id, Some(f.mods[2]));
        let (filters, parsed, _, url) = search(&item, &[goal], 14, "Standard").unwrap();
        assert_eq!(filters.base_type, parsed.base_type);
        assert!(filters.enabled_stats().count() >= 1);
        assert!(
            filters
                .enabled_stats()
                .all(|s| s.min == s.item_value && s.max.is_none())
        );
        assert_eq!(filters.enabled_props().count(), 0);
        assert!(url.starts_with("https://www.pathofexile.com/trade2/search/"));
        assert!(search(&item, &[], 14, "Standard").is_none());
    }
}
