// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Trade search of a build's item: the item is written in the game's copy format and
//! goes through the price checker's own parser, so its key mods are the ones a price
//! check of that item would search.
//!
//! Only a link is built; it opens in the user's browser (no request from the app).

use valtrix_build::Item;
use valtrix_poe_data::parse_item;
use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters, key_stats};

/// What a clickable item needs to open its "Find similar" popup ([`super::similar`]).
pub(super) struct TradeCtx {
    /// League id (Price Checker → Search; resolved, never empty).
    pub league: String,
    /// League name in the interface language, for the tooltip hint.
    pub league_name: String,
    /// The price checker's filter defaults (Settings → Price Checker).
    pub defaults: FilterDefaults,
    /// The item clicked this frame.
    pub picked: std::cell::RefCell<Option<Item>>,
    /// The shown build's Path of Building XML: with it the popup offers a search
    /// for an upgrade weighted for the build.
    pub xml: Option<std::sync::Arc<str>>,
}

impl TradeCtx {
    /// The item was clicked: the page opens its "Find similar" popup.
    pub(super) fn open(&self, item: &Item) {
        *self.picked.borrow_mut() = Some(item.clone());
    }
}

/// Opens `url` in the user's browser.
#[cfg(not(test))]
pub(super) fn launch(url: &str) -> std::io::Result<()> {
    open::that(url)
}

/// Tests: records the link instead of opening a browser.
#[cfg(test)]
pub(super) fn launch(url: &str) -> std::io::Result<()> {
    OPENED.with_borrow_mut(|o| o.push(url.to_owned()));
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// Trade links "opened" on this thread (tests).
    pub(super) static OPENED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Templates (`valtrix_build::compare::mod_template`) of the item's key mods — the
/// stats the price checker treats as what drives the item's value.
pub(super) fn key_mod_templates(item: &Item, defaults: &FilterDefaults) -> Vec<String> {
    let Ok(parsed) = parse_item(&valtrix_build::game_text::game_text(item)) else {
        return Vec::new();
    };
    let f = SearchFilters::from_item(&parsed.item, defaults);
    f.stats
        .iter()
        .zip(key_stats(&f))
        .filter(|(_, key)| *key)
        .map(|(s, _)| valtrix_build::compare::mod_template(&s.text).0)
        .collect()
}
