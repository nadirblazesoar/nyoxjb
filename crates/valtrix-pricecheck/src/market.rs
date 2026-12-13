// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Market source abstraction. Real sources (official trade) and the demo source
//! implement the same trait, so the valuation pipeline does not know which one it uses.

use serde::{Deserialize, Serialize};
use valtrix_poe_data::ModKind;

use crate::currency::{Price, Rates};
use crate::filters::ListingStatus;

/// A stat constraint sent to a market source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatQuery {
    pub template: String,
    /// Implicit / explicit / rune ...: picks the trade stat id category.
    pub kind: ModKind,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// "At least `min_count` of these stats" (trade2 stat group of type `count`): one
/// search that tolerates a missing filler mod instead of dropping mods one by one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatGroup {
    pub min_count: usize,
    pub stats: Vec<StatQuery>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    pub base_type: Option<String>,
    pub item_class: Option<String>,
    pub item_level_min: Option<u32>,
    pub corrupted: Option<bool>,
    pub status: ListingStatus,
    pub max_age_days: u32,
    /// Every one of these is required (trade2 `and` group).
    pub stats: Vec<StatQuery>,
    /// Additional `count` groups (all of them must be satisfied).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<StatGroup>,
    /// Maximum number of listings to fetch (trade2 fetches 10 per request).
    pub limit: usize,
    pub rarity: crate::filters::RarityFilter,
    /// Unique item name (uniques are searched by name).
    pub name: Option<String>,
    /// Every stat of the checked item (template + kind), searched or not: lets a
    /// source map listing mods back onto the item's templates.
    pub item_stats: Vec<(String, ModKind)>,
    /// Only items with one modifier (prefix or suffix).
    #[serde(default)]
    pub single_mod: bool,
    /// Bounds of the item's numbers (DPS, armour, …); local sources ignore them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<crate::filters::PropFilter>,
    /// Totals of several modifiers; local sources ignore them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub totals: Vec<crate::filters::TotalFilter>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingStat {
    pub template: String,
    pub value: f64,
    /// Mod tier as the trade site reports it (`P1` → 1; 1 is the best tier).
    pub tier: Option<u32>,
    /// Roll range of the listing mod's tier (`magnitudes` min / max), same orientation
    /// as `value`. Lets similarity compare tiers without relying on tier numbers.
    #[serde(default)]
    pub range: Option<(f64, f64)>,
    /// Both numbers of a "# to #" line, whose `value` is their average.
    #[serde(default)]
    pub ends: Option<(f64, f64)>,
}

/// An active listing (an asking price, never a confirmed sale).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub id: String,
    pub seller: String,
    pub price: Price,
    /// Hours since the listing was indexed by the trade site.
    pub indexed_hours_ago: f32,
    pub online: bool,
    pub base_type: String,
    pub item_level: Option<u32>,
    /// Item quality in percent (0: none).
    #[serde(default)]
    pub quality: u32,
    /// The trade site's `frameType`: 0 normal, 1 magic, 2 rare, 3 unique (the colour of
    /// the item's name). `None` when not known.
    #[serde(default)]
    pub frame_type: Option<u8>,
    pub stats: Vec<ListingStat>,
}

impl Listing {
    pub fn stat(&self, template: &str) -> Option<&ListingStat> {
        self.stats.iter().find(|s| s.template == template)
    }
}

impl StatQuery {
    fn accepts(&self, listing: &Listing) -> bool {
        listing
            .stat(&self.template)
            .is_some_and(|s| self.min.is_none_or(|m| s.value >= m) && self.max.is_none_or(|m| s.value <= m))
    }
}

impl SearchQuery {
    /// Whether a listing satisfies the stat part of the query (`and` stats and every
    /// `count` group). Used by local sources (demo, offline calibration); the trade
    /// site applies the same semantics server-side.
    pub fn stats_match(&self, listing: &Listing) -> bool {
        self.stats.iter().all(|q| q.accepts(listing))
            && self
                .groups
                .iter()
                .all(|g| g.stats.iter().filter(|q| q.accepts(listing)).count() >= g.min_count)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResponse {
    /// Total number of matching listings reported by the source.
    pub total: usize,
    /// Fetched listings, sorted by price ascending (as the trade site returns them).
    pub listings: Vec<Listing>,
    /// URL that opens the same search in a browser, if the source supports it.
    pub web_url: Option<String>,
    /// Listings found but not fetched yet (fetched on request, ten at a time).
    #[serde(default)]
    pub more: Option<MoreListings>,
}

/// The rest of a search's listing ids, for [`MarketSource::fetch_more`].
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct MoreListings {
    /// The search the ids belong to (the fetch endpoint wants it).
    pub query_id: String,
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MarketError {
    #[error("rate limited, retry in {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    #[error("network error: {0}")]
    Network(String),
    #[error("source returned an unexpected response: {0}")]
    BadResponse(String),
    /// The site refused the request (e.g. a protection challenge). Never bypassed.
    #[error("the trade site refused the request: {0}")]
    Blocked(String),
    /// pathofexile.com is down for maintenance (it serves an HTML page, often HTTP 405/503).
    #[error("the trade site is down for maintenance")]
    Maintenance,
    /// The site's own server error (HTTP 5xx): overload, a restart after a patch.
    #[error("the trade site failed to answer: HTTP {0}")]
    ServerError(u16),
    /// Currency rates are not available, so prices cannot be compared.
    #[error("currency rates are not available yet")]
    NoRates,
    #[error("cancelled")]
    Cancelled,
}

pub trait MarketSource: Send + Sync {
    /// Short identifier shown in the UI ("Demo", "Trade").
    fn name(&self) -> &str;
    /// True when results are synthetic and must be labelled as such.
    fn is_demo(&self) -> bool;
    fn rates(&self) -> Result<Rates, MarketError>;
    /// `cancel` lets a source stop waiting (rate limits) when the check is abandoned.
    fn search(
        &self,
        query: &SearchQuery,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<SearchResponse, MarketError>;
    /// Extra wait before each ladder step after the first. The listings of the first
    /// step are shown meanwhile, so a live source can afford to space its requests out.
    fn step_pause(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }
    /// Whether a wider ladder step may spend another search now. A live source says no
    /// while its search budget is half used: then every check is a single search.
    fn spare_search(&self) -> bool {
        true
    }
    /// Whether an extra listing fetch fits the budget comfortably now.
    fn spare_fetch(&self) -> bool {
        true
    }
    /// The next listings of a search (`q` is the query that found them): the fetched
    /// ones and what is still left.
    fn fetch_more(
        &self,
        _q: &SearchQuery,
        _more: &MoreListings,
        _cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<(Vec<Listing>, Option<MoreListings>), MarketError> {
        Ok((Vec::new(), None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;

    fn stat_q(t: &str, min: f64) -> StatQuery {
        StatQuery {
            template: t.into(),
            kind: ModKind::Explicit,
            min: Some(min),
            max: None,
        }
    }

    #[test]
    fn count_groups_need_enough_members() {
        let listing = Listing {
            id: "1".into(),
            seller: "s".into(),
            price: Price {
                amount: 1.0,
                currency: Currency::Exalted,
            },
            indexed_hours_ago: 1.0,
            online: true,
            base_type: "b".into(),
            item_level: None,
            quality: 0,
            frame_type: None,
            stats: [("a", 10.0), ("b", 5.0), ("c", 1.0)]
                .iter()
                .map(|(t, v)| ListingStat {
                    template: (*t).into(),
                    value: *v,
                    tier: None,
                    range: None,
                    ends: None,
                })
                .collect(),
        };
        let mut q = SearchQuery {
            base_type: None,
            item_class: None,
            item_level_min: None,
            corrupted: None,
            status: ListingStatus::Any,
            max_age_days: 14,
            stats: vec![stat_q("a", 9.0)],
            groups: vec![StatGroup {
                min_count: 2,
                stats: vec![stat_q("b", 4.0), stat_q("c", 2.0), stat_q("d", 1.0)],
            }],
            limit: 10,
            rarity: Default::default(),
            name: None,
            item_stats: Vec::new(),
            single_mod: false,
            props: Vec::new(),
            totals: Vec::new(),
        };
        // b passes, c is too low, d is missing: 1 of 3.
        assert!(!q.stats_match(&listing));
        q.groups[0].min_count = 1;
        assert!(q.stats_match(&listing));
        q.stats[0].min = Some(11.0);
        assert!(!q.stats_match(&listing));
    }
}
