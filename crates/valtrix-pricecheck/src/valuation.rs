//! Smart Valuation: search ladder, analog scoring, robust price range and confidence.
//!
//! The ladder is tier-aware: the first search asks for the item's key mods at the
//! same tier or better, later searches lower them a tier at a time and only ask for
//! *some* of the filler mods (trade `count` groups), so the request budget is spent
//! on analogs that share what drives the price. Confidence comes from how many
//! *close* analogs exist and how much they disagree; when there are too few, the
//! result says so (low confidence, a wide range, the nearest listing) instead of
//! presenting a confident number.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::currency::Rates;
use crate::filters::{SearchFilters, StatFilter, key_stats};
use crate::market::*;
use crate::similarity::{self, Similarity};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConfidenceThresholds {
    /// A "close" analog: similarity at least this (same key mods at about the same
    /// tiers). Confidence is built on close analogs only.
    pub close_similarity: f32,
    pub high_min_close: usize,
    /// Interquartile range / median of the close analogs' prices.
    pub high_max_spread: f64,
    pub high_min_fresh_share: f64,
    pub medium_min_close: usize,
    pub medium_max_spread: f64,
    /// Items estimated at or above this many exalted need `expensive_min_close` close
    /// analogs before the market counts as more than thin.
    pub expensive_ex: f64,
    pub expensive_min_close: usize,
    /// Without enough close analogs, a (Low) estimate still needs this many weaker ones.
    pub low_min_analogs: usize,
    /// Listings below this similarity are not analogs at all.
    pub low_min_similarity: f32,
    /// Distinct sellers among the close analogs needed for High / Medium: a price
    /// set by two or three people is one opinion, not a market.
    pub high_min_sellers: usize,
    pub medium_min_sellers: usize,
}

impl Default for ConfidenceThresholds {
    fn default() -> Self {
        Self {
            close_similarity: 0.7,
            high_min_close: 6,
            high_max_spread: 0.6,
            high_min_fresh_share: 0.5,
            medium_min_close: 3,
            medium_max_spread: 1.0,
            expensive_ex: 200.0,
            expensive_min_close: 5,
            low_min_analogs: 3,
            low_min_similarity: 0.4,
            high_min_sellers: 5,
            medium_min_sellers: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ValuationConfig {
    /// Maximum ladder steps (requests budget): 3 standard, 2 economy.
    pub max_steps: usize,
    /// Skip the wider steps while the source's search budget is half used. Off when
    /// the user asked for the wider search.
    #[serde(default = "yes")]
    pub save_budget: bool,
    pub listings_per_step: usize,
    pub per_seller_cap: usize,
    /// Listings younger than this are "fresh".
    pub fresh_hours: f32,
    /// Analog weight = similarity ^ this (× freshness): close analogs dominate.
    pub similarity_power: f64,
    pub thresholds: ConfidenceThresholds,
    pub similarity: similarity::SimilarityParams,
}

impl Default for ValuationConfig {
    fn default() -> Self {
        Self {
            max_steps: 3,
            save_budget: true,
            listings_per_step: 20,
            per_seller_cap: 2,
            fresh_hours: 72.0,
            similarity_power: 3.0,
            thresholds: ConfidenceThresholds::default(),
            similarity: similarity::SimilarityParams::default(),
        }
    }
}

fn yes() -> bool {
    true
}

/// How many searches the ladder for `filters` has (at most `max_steps`).
pub fn ladder_len(filters: &SearchFilters, max_steps: usize) -> usize {
    plan_steps(filters, max_steps).len()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Confidence {
    Insufficient,
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepKind {
    /// All enabled filters as the user set them (key mods: same tier or better).
    Exact,
    /// Key mods one tier lower, only some of the filler mods required.
    Relaxed,
    /// Key mods only (most of them), searched across the item class.
    Core,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LadderStep {
    pub kind: StepKind,
    /// Stats every listing must have.
    pub stats_used: Vec<String>,
    pub stats_dropped: Vec<String>,
    /// "At least N of these" (a trade `count` group), if the step used one.
    pub any_of: Option<(usize, Vec<String>)>,
    pub by_class: bool,
    pub total: usize,
    pub fetched: usize,
    /// Median of the step's included analogs, in exalted.
    pub median_ex: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exclusion {
    LowSimilarity,
    SellerCap,
    Outlier,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoredListing {
    pub listing: Listing,
    /// Asking price converted to exalted.
    pub price_ex: f64,
    /// `price_ex` corrected for roll differences (`similarity.roll_factor`); the
    /// estimate, outlier test and step medians use this.
    pub adjusted_ex: f64,
    pub similarity: Similarity,
    /// Index of the ladder step that found it.
    pub step: usize,
    /// Place in the order the listings came in: the trade site's own order by price.
    pub place: usize,
    pub weight: f64,
    pub excluded: Option<Exclusion>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub low_ex: f64,
    pub mid_ex: f64,
    pub high_ex: f64,
}

/// Why the confidence is what it is. Rendered (and localised) by the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    Analogs {
        used: usize,
        close: usize,
    },
    Spread(f64),
    FreshShare(f64),
    RelaxedSearch(StepKind),
    NoListings,
    TooFewAnalogs,
    DemoData,
    /// How many listings exist for the search and how many sellers the used analogs
    /// come from.
    Market {
        total: usize,
        sellers: usize,
    },
    /// Confidence lowered because the analogs come from too few sellers.
    ThinMarket {
        sellers: usize,
    },
    /// Only the cheapest `seen` of `total` listings were examined (the trade site
    /// sorts by price), so the range describes the low end of the market.
    CheapestSample {
        seen: usize,
        total: usize,
    },
    /// Analog prices corrected for better / worse rolls.
    RollAdjusted {
        count: usize,
    },
    /// Too few listings share the item's key mods at its tiers: the range is wide
    /// and the nearest listings (best similarity first) are the real reference.
    /// `nearest_ex` / `nearest_similarity`: the most similar listing found.
    FewCloseAnalogs {
        close: usize,
        nearest_ex: Option<f64>,
        nearest_similarity: f32,
    },
    /// Every usable analog is weaker than the item (lower tiers / missing key mods):
    /// their prices only bound the item's value from below.
    PriceFloor {
        floor_ex: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValuationResult {
    pub estimate: Option<Estimate>,
    pub median_listed_ex: Option<f64>,
    pub confidence: Confidence,
    pub reasons: Vec<Reason>,
    pub steps: Vec<LadderStep>,
    /// Every listing considered, best similarity first.
    pub listings: Vec<ScoredListing>,
    pub analogs_used: usize,
    pub total_found: usize,
    /// Price of the exact combination relative to the broadest step (e.g. 1.8 = +80%).
    pub combination_premium: Option<f64>,
    pub rates: Rates,
    pub is_demo: bool,
    pub source_name: String,
    pub web_url: Option<String>,
    pub elapsed_ms: u128,
    /// Listings found but not fetched yet, per step (see [`load_more`]).
    pub more: Vec<PendingMore>,
}

/// The unfetched rest of one ladder step's search.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMore {
    pub step: usize,
    pub query: SearchQuery,
    pub more: MoreListings,
}

impl ValuationResult {
    /// How many found listings can still be fetched.
    pub fn more_count(&self) -> usize {
        self.more.iter().map(|m| m.more.ids.len()).sum()
    }

    /// Only part of the found listings has been fetched: the price describes the
    /// cheapest ones, not the whole result set.
    pub fn partial_sample(&self) -> bool {
        self.steps.iter().any(|s| s.total > s.fetched)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Progress {
    StepStarted {
        index: usize,
        kind: StepKind,
    },
    StepFinished {
        index: usize,
        total: usize,
    },
    /// Everything found so far, scored as if the ladder stopped here. Sent after each
    /// step so the listings can be shown before the remaining (slower) steps finish.
    Partial(Box<ValuationResult>),
}

struct PlannedStep {
    kind: StepKind,
    /// Required stats.
    stats: Vec<StatFilter>,
    /// Optional `count` group: at least `.0` of `.1`.
    any_of: Option<(usize, Vec<StatFilter>)>,
    dropped: Vec<String>,
    by_class: bool,
}

/// What makes two steps send the same query: (by class, required, count group).
type StepSignature = (bool, Vec<String>, Option<(usize, Vec<String>)>);

impl PlannedStep {
    fn signature(&self) -> StepSignature {
        let names = |l: &[StatFilter]| l.iter().map(|s| s.template.clone()).collect::<Vec<_>>();
        (
            self.by_class,
            names(&self.stats),
            self.any_of.as_ref().map(|(n, l)| (*n, names(l))),
        )
    }
}

/// The search ladder (at most `max_steps` searches):
///
/// 1. **Exact** — every enabled stat at the user's minimums (by default the tier
///    floor when the item text gives tier ranges, else a share of the roll).
/// 2. **Relaxed** — key mods one tier lower; filler mods as "at least half of them"
///    (one `count` group instead of dropping them one by one).
/// 3. **Core** — across the item class: key mods one tier lower, and with three key
///    mods only two of them required.
fn plan_steps(filters: &SearchFilters, max_steps: usize) -> Vec<PlannedStep> {
    let keys = key_stats(filters);
    let mut key: Vec<StatFilter> = Vec::new();
    let mut filler: Vec<StatFilter> = Vec::new();
    for (s, k) in filters.stats.iter().zip(&keys) {
        if s.enabled {
            if *k {
                key.push(s.clone())
            } else {
                filler.push(s.clone())
            }
        }
    }
    let by_weight = |a: &StatFilter, b: &StatFilter| b.weight.total_cmp(&a.weight);
    key.sort_by(by_weight);
    filler.sort_by(by_weight);
    let lowered = |list: &[StatFilter], tiers: f64| -> Vec<StatFilter> {
        list.iter()
            .cloned()
            .map(|mut s| {
                s.min = s.min_tiers_down(tiers);
                s
            })
            .collect()
    };
    let texts = |list: &[StatFilter]| list.iter().map(|s| s.text.clone()).collect::<Vec<_>>();
    // Without key mods (only low-weight stats), the heaviest stats anchor the search.
    let anchors: Vec<StatFilter> = if key.is_empty() {
        filler.iter().take(2).cloned().collect()
    } else {
        key.clone()
    };
    let rest: Vec<StatFilter> = filler
        .iter()
        .filter(|s| !anchors.iter().any(|a| a.template == s.template && a.text == s.text))
        .cloned()
        .collect();

    let mut all = key.clone();
    all.extend(filler.iter().cloned());
    let mut steps = vec![PlannedStep {
        kind: StepKind::Exact,
        stats: all,
        any_of: None,
        dropped: Vec::new(),
        by_class: !filters.use_base_type,
    }];

    let (any_of, dropped) = if rest.len() >= 2 {
        (Some((rest.len().div_ceil(2), lowered(&rest, 1.0))), Vec::new())
    } else {
        (None, texts(&rest))
    };
    steps.push(PlannedStep {
        kind: StepKind::Relaxed,
        stats: lowered(&anchors, 1.0),
        any_of,
        dropped,
        by_class: !filters.use_base_type,
    });

    if !anchors.is_empty() {
        let (stats, any_of) = if anchors.len() >= 3 {
            (Vec::new(), Some((anchors.len() - 1, lowered(&anchors, 1.0))))
        } else {
            (lowered(&anchors, 1.0), None)
        };
        steps.push(PlannedStep {
            kind: StepKind::Core,
            stats,
            any_of,
            dropped: texts(&rest),
            by_class: true,
        });
    }
    // Drop steps that would send the same query as the previous one.
    steps.dedup_by(|b, a| a.signature() == b.signature());
    steps.truncate(max_steps.max(1));
    steps
}

fn stat_queries(list: &[StatFilter]) -> Vec<StatQuery> {
    list.iter()
        .map(|s| StatQuery {
            template: s.template.clone(),
            kind: s.kind,
            min: s.min,
            max: s.max,
        })
        .collect()
}

fn to_query(filters: &SearchFilters, step: &PlannedStep, limit: usize) -> SearchQuery {
    SearchQuery {
        base_type: if step.by_class { None } else { filters.base_type.clone() },
        item_class: filters.item_class.clone(),
        item_level_min: if filters.use_item_level {
            filters.item_level_min
        } else {
            None
        },
        corrupted: filters.corrupted,
        status: filters.status,
        max_age_days: filters.max_age_days,
        stats: stat_queries(&step.stats),
        groups: step
            .any_of
            .iter()
            .map(|(n, l)| StatGroup {
                min_count: *n,
                stats: stat_queries(l),
            })
            .collect(),
        limit,
        rarity: filters.rarity,
        name: filters.unique_name.clone(),
        item_stats: filters.stats.iter().map(|s| (s.template.clone(), s.kind)).collect(),
        single_mod: filters.only_single_mod(),
        props: filters.enabled_props().cloned().collect(),
        totals: filters.enabled_totals().cloned().collect(),
    }
}

/// Runs the valuation ladder. Blocking; call from a worker thread.
pub fn run_valuation(
    source: &dyn MarketSource,
    filters: &SearchFilters,
    cfg: &ValuationConfig,
    cancel: &AtomicBool,
    mut progress: impl FnMut(Progress),
) -> Result<ValuationResult, MarketError> {
    let started = Instant::now();
    let rates = source.rates()?;
    let th = cfg.thresholds;
    let planned = plan_steps(filters, cfg.max_steps);

    let mut steps = Vec::new();
    let mut seen = HashSet::new();
    let mut scored: Vec<ScoredListing> = Vec::new();
    let mut total_found = 0;
    let mut web_url = None;
    let mut pending: Vec<PendingMore> = Vec::new();

    // Ladder steps run one after another, and later (wider) steps are skipped once
    // there are enough close analogs. Never in parallel: GGG's edge protection answers
    // bursts of simultaneous requests with a 10-minute block (seen in December 2026).
    for (index, step) in planned.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(MarketError::Cancelled);
        }
        let close_before = scored
            .iter()
            .filter(|s| s.similarity.score >= th.close_similarity)
            .count();
        if index > 0 && close_before >= th.high_min_close + 2 {
            break;
        }
        if index > 0 && cfg.save_budget && !source.spare_search() {
            // Many checks in a short time: keep the trade API's budget for the next
            // items instead of widening this one.
            tracing::info!("valuation: wider steps skipped to save the search budget");
            break;
        }
        if index > 0 {
            pause(source.step_pause(), cancel)?;
        }
        progress(Progress::StepStarted { index, kind: step.kind });
        let query = to_query(filters, step, cfg.listings_per_step);
        let resp = source.search(&query, cancel)?;
        progress(Progress::StepFinished {
            index,
            total: resp.total,
        });
        if index == 0 {
            web_url = resp.web_url.clone();
        }
        total_found = total_found.max(resp.total);
        let fetched = resp.listings.len();
        if let Some(more) = resp.more {
            pending.push(PendingMore {
                step: index,
                query,
                more,
            });
        }
        score_into(&mut scored, &mut seen, resp.listings, rates, filters, cfg, index);
        steps.push(LadderStep {
            kind: step.kind,
            stats_used: step.stats.iter().map(|s| s.text.clone()).collect(),
            stats_dropped: step.dropped.clone(),
            any_of: step
                .any_of
                .as_ref()
                .map(|(n, l)| (*n, l.iter().map(|s| s.text.clone()).collect())),
            by_class: step.by_class,
            total: resp.total,
            fetched,
            median_ex: None,
        });
        let close = scored
            .iter()
            .filter(|s| s.similarity.score >= th.close_similarity)
            .count();
        let step_scores: Vec<f32> = scored
            .iter()
            .filter(|s| s.step == index)
            .map(|s| s.similarity.score)
            .collect();
        tracing::info!(
            "valuation step {index} {:?}: total {} fetched {fetched}, priced {}, best similarity {:.2}, close so far {close}",
            step.kind,
            resp.total,
            step_scores.len(),
            step_scores.iter().copied().fold(0.0f32, f32::max),
        );
        if index + 1 < planned.len() {
            let ctx = Context {
                source,
                filters,
                cfg,
                rates,
                total_found,
                web_url: web_url.clone(),
                started,
            };
            let mut partial = assemble(&ctx, scored.clone(), steps.clone());
            partial.more = pending.clone();
            progress(Progress::Partial(Box::new(partial)));
        }
    }

    let ctx = Context {
        source,
        filters,
        cfg,
        rates,
        total_found,
        web_url,
        started,
    };
    let mut result = assemble(&ctx, scored, steps);
    result.more = pending;
    Ok(result)
}

/// Scores `listings` (found by ladder step `step`) and adds the new ones to `scored`.
fn score_into(
    scored: &mut Vec<ScoredListing>,
    seen: &mut HashSet<String>,
    listings: Vec<Listing>,
    rates: Rates,
    filters: &SearchFilters,
    cfg: &ValuationConfig,
    step: usize,
) {
    for listing in listings {
        if !seen.insert(listing.id.clone()) {
            continue;
        }
        let price_ex = rates.to_exalted(listing.price);
        if !(price_ex.is_finite() && price_ex > 0.0) {
            continue; // priced in a currency without a known rate
        }
        let sim = similarity::score_with(filters, &listing, &cfg.similarity);
        scored.push(ScoredListing {
            price_ex,
            adjusted_ex: price_ex * sim.roll_factor,
            similarity: sim,
            listing,
            step,
            place: scored.len(),
            weight: 0.0,
            excluded: None,
        });
    }
}

/// Fetches the next listings of an earlier check (the first step that has some
/// left, so the closest search first) and re-scores everything. One fetch request;
/// no new searches.
pub fn load_more(
    source: &dyn MarketSource,
    filters: &SearchFilters,
    cfg: &ValuationConfig,
    prev: &ValuationResult,
    cancel: &AtomicBool,
) -> Result<ValuationResult, MarketError> {
    let Some(first) = prev.more.first() else {
        return Ok(prev.clone());
    };
    let started = Instant::now();
    let (listings, rest) = source.fetch_more(&first.query, &first.more, cancel)?;
    let fetched = listings.len();
    let mut scored = prev.listings.clone();
    for s in &mut scored {
        s.weight = 0.0;
        s.excluded = None;
    }
    let mut seen: HashSet<String> = scored.iter().map(|s| s.listing.id.clone()).collect();
    score_into(&mut scored, &mut seen, listings, prev.rates, filters, cfg, first.step);
    let mut steps = prev.steps.clone();
    if let Some(s) = steps.get_mut(first.step) {
        s.fetched += fetched;
    }
    tracing::info!(
        "valuation: {fetched} more listings for step {}, {} left",
        first.step,
        rest.as_ref().map_or(0, |r| r.ids.len()) + prev.more[1..].iter().map(|m| m.more.ids.len()).sum::<usize>()
    );
    let ctx = Context {
        source,
        filters,
        cfg,
        rates: prev.rates,
        total_found: prev.total_found,
        web_url: prev.web_url.clone(),
        started,
    };
    let mut result = assemble(&ctx, scored, steps);
    result.elapsed_ms += prev.elapsed_ms;
    result.more = rest
        .map(|more| PendingMore {
            step: first.step,
            query: first.query.clone(),
            more,
        })
        .into_iter()
        .chain(prev.more[1..].iter().cloned())
        .collect();
    Ok(result)
}

/// What [`assemble`] needs besides the listings and steps.
struct Context<'a> {
    source: &'a dyn MarketSource,
    filters: &'a SearchFilters,
    cfg: &'a ValuationConfig,
    rates: Rates,
    total_found: usize,
    web_url: Option<String>,
    started: Instant,
}

/// Sleeps `d` in short slices so a cancelled check stops waiting at once.
fn pause(d: Duration, cancel: &AtomicBool) -> Result<(), MarketError> {
    let end = Instant::now() + d;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(MarketError::Cancelled);
        }
        let now = Instant::now();
        if now >= end {
            return Ok(());
        }
        std::thread::sleep((end - now).min(Duration::from_millis(50)));
    }
}

/// Exclusions, weights, the estimate and its confidence over the scored listings.
fn assemble(ctx: &Context, mut scored: Vec<ScoredListing>, mut steps: Vec<LadderStep>) -> ValuationResult {
    let Context {
        source,
        filters,
        cfg,
        rates,
        total_found,
        ..
    } = *ctx;
    let th = cfg.thresholds;
    exclude(&mut scored, cfg);
    for s in scored.iter_mut().filter(|s| s.excluded.is_none()) {
        let fresh = if s.listing.indexed_hours_ago <= cfg.fresh_hours {
            1.0
        } else {
            let max_h = (filters.max_age_days as f32 * 24.0).max(cfg.fresh_hours + 1.0);
            let t = ((s.listing.indexed_hours_ago - cfg.fresh_hours) / (max_h - cfg.fresh_hours)).clamp(0.0, 1.0);
            1.0 - 0.5 * f64::from(t)
        };
        s.weight = f64::from(s.similarity.score).powf(cfg.similarity_power) * fresh;
    }

    for (i, step) in steps.iter_mut().enumerate() {
        let prices: Vec<f64> = scored
            .iter()
            .filter(|s| s.step == i && s.excluded.is_none())
            .map(|s| s.adjusted_ex)
            .collect();
        step.median_ex = median(prices);
    }

    let included: Vec<&ScoredListing> = scored.iter().filter(|s| s.excluded.is_none()).collect();
    let close: Vec<&ScoredListing> = included
        .iter()
        .copied()
        .filter(|s| s.similarity.score >= th.close_similarity)
        .collect();
    // Expensive items need more close analogs: their markets are thinner and asks
    // more arbitrary, so a handful of listings is not yet a price.
    let provisional = {
        let from = if close.is_empty() { &included } else { &close };
        weighted_quantile(&from.iter().map(|s| (s.adjusted_ex, s.weight)).collect::<Vec<_>>(), 0.5)
    };
    let thin = close.len() < th.medium_min_close
        || (provisional.is_some_and(|m| m >= th.expensive_ex) && close.len() < th.expensive_min_close);
    // With enough close analogs the estimate is theirs alone: dozens of weaker
    // listings must not outvote the few that share the item's key mods and tiers.
    let basis: &[&ScoredListing] = if thin { &included } else { &close };
    let pairs: Vec<(f64, f64)> = basis.iter().map(|s| (s.adjusted_ex, s.weight)).collect();
    let q25 = weighted_quantile(&pairs, 0.25);
    let q50 = weighted_quantile(&pairs, 0.5);
    let q75 = weighted_quantile(&pairs, 0.75);
    // Dispersion among the close analogs: the market's own disagreement about items
    // like this one. Weak analogs do not get to make the market look tight.
    let close_prices: Vec<(f64, f64)> = close.iter().map(|s| (s.adjusted_ex, 1.0)).collect();
    let spread = match (
        weighted_quantile(&close_prices, 0.25),
        weighted_quantile(&close_prices, 0.5),
        weighted_quantile(&close_prices, 0.75),
    ) {
        (Some(a), Some(m), Some(b)) if close.len() >= 2 && m > 0.0 => (b - a) / m,
        _ => f64::INFINITY,
    };
    let fresh_share = if basis.is_empty() {
        0.0
    } else {
        basis
            .iter()
            .filter(|s| s.listing.indexed_hours_ago <= cfg.fresh_hours)
            .count() as f64
            / basis.len() as f64
    };
    let sellers_of = |list: &[&ScoredListing]| {
        list.iter()
            .map(|s| s.listing.seller.as_str())
            .collect::<HashSet<_>>()
            .len()
    };
    let sellers = sellers_of(&included);
    let close_sellers = sellers_of(&close);

    let by_analogs =
        if close.len() >= th.high_min_close && spread <= th.high_max_spread && fresh_share >= th.high_min_fresh_share {
            Confidence::High
        } else if !thin && spread <= th.medium_max_spread {
            Confidence::Medium
        } else if !close.is_empty() || included.len() >= th.low_min_analogs {
            Confidence::Low
        } else {
            Confidence::Insufficient
        };
    // Market depth caps confidence: many analogs from one or two sellers are not a market.
    let by_sellers = if close_sellers >= th.high_min_sellers {
        Confidence::High
    } else if close_sellers >= th.medium_min_sellers {
        Confidence::Medium
    } else {
        Confidence::Low
    };
    // A page of the cheapest listings describes the low end, not the market:
    // until the whole result set has been seen the label stays at Medium.
    let partial_sample = steps.iter().any(|s| s.total > s.fetched);
    let by_coverage = if partial_sample {
        Confidence::Medium
    } else {
        Confidence::High
    };
    let confidence = by_analogs.min(by_sellers).min(by_coverage);
    let thin_sellers = by_sellers < by_analogs;

    // Thin market: bracket the price with what the analogs say about direction.
    // Weaker listings (lower tiers, missing key mods) bound it from below, stronger
    // ones from above; the range is widened to show the uncertainty honestly.
    let mut floor_only = None;
    let estimate = match (confidence, q25, q50, q75) {
        (Confidence::Insufficient, ..) => None,
        (_, Some(lo), Some(mid), Some(hi)) if thin => {
            let raw = |f: &dyn Fn(&ScoredListing) -> bool| -> Vec<(f64, f64)> {
                included
                    .iter()
                    .filter(|s| f(s))
                    .map(|s| (s.price_ex, s.weight))
                    .collect()
            };
            let weaker = raw(&|s| s.similarity.tier_gap >= DIRECTION_GAP);
            let stronger = raw(&|s| s.similarity.tier_gap <= -DIRECTION_GAP);
            let floor = weighted_quantile(&weaker, 0.5);
            let ceiling = weighted_quantile(&stronger, 0.5);
            let mut mid = mid;
            if let Some(f) = floor
                && mid < f
            {
                mid = f;
            }
            if let Some(c) = ceiling
                && mid > c
                && floor.is_none_or(|f| c >= f)
            {
                mid = c;
            }
            let open_high = close.is_empty() && stronger.is_empty();
            if open_high && let Some(f) = floor {
                floor_only = Some(f);
            }
            Some(Estimate {
                low_ex: lo.min(mid / 2.0),
                mid_ex: mid,
                high_ex: hi.max(mid * if open_high { 4.0 } else { 2.5 }),
            })
        }
        (_, Some(low_ex), Some(mid_ex), Some(high_ex)) => Some(Estimate {
            low_ex,
            mid_ex,
            high_ex,
        }),
        _ => None,
    };

    let mut reasons = Vec::new();
    if source.is_demo() {
        reasons.push(Reason::DemoData);
    }
    if scored.is_empty() {
        reasons.push(Reason::NoListings);
    } else {
        reasons.push(Reason::Analogs {
            used: included.len(),
            close: close.len(),
        });
        if thin {
            let nearest = scored
                .iter()
                .max_by(|a, b| a.similarity.score.total_cmp(&b.similarity.score));
            reasons.push(Reason::FewCloseAnalogs {
                close: close.len(),
                nearest_ex: nearest.map(|s| s.price_ex),
                nearest_similarity: nearest.map_or(0.0, |s| s.similarity.score),
            });
        }
        if let Some(floor_ex) = floor_only {
            reasons.push(Reason::PriceFloor { floor_ex });
        }
        if spread.is_finite() {
            reasons.push(Reason::Spread(spread));
        }
        reasons.push(Reason::FreshShare(fresh_share));
        reasons.push(Reason::Market {
            total: total_found,
            sellers,
        });
        if thin_sellers {
            reasons.push(Reason::ThinMarket { sellers: close_sellers });
        }
        if partial_sample {
            reasons.push(Reason::CheapestSample {
                seen: scored.len(),
                total: total_found,
            });
        }
        let adjusted = included
            .iter()
            .filter(|s| (s.similarity.roll_factor - 1.0).abs() >= 0.03)
            .count();
        if adjusted > 0 {
            reasons.push(Reason::RollAdjusted { count: adjusted });
        }
        if confidence == Confidence::Insufficient {
            reasons.push(Reason::TooFewAnalogs);
        }
    }
    if let Some(last) = steps.last()
        && last.kind != StepKind::Exact
        && steps.first().is_some_and(|f| f.median_ex.is_none())
    {
        reasons.push(Reason::RelaxedSearch(last.kind));
    }

    let combination_premium = match (steps.first().and_then(|s| s.median_ex), steps.last()) {
        (Some(exact), Some(last)) if steps.len() > 1 => last.median_ex.filter(|m| *m > 0.0).map(|m| exact / m),
        _ => None,
    };

    let median_listed_ex = median(included.iter().map(|s| s.price_ex).collect());
    let analogs_used = included.len();
    scored.sort_by(|a, b| {
        a.excluded
            .is_some()
            .cmp(&b.excluded.is_some())
            .then(b.similarity.score.total_cmp(&a.similarity.score))
    });

    ValuationResult {
        estimate,
        median_listed_ex,
        confidence,
        reasons,
        steps,
        listings: scored,
        analogs_used,
        total_found,
        combination_premium,
        rates,
        is_demo: source.is_demo(),
        source_name: source.name().to_owned(),
        web_url: ctx.web_url.clone(),
        elapsed_ms: ctx.started.elapsed().as_millis(),
        more: Vec::new(),
    }
}

fn exclude(scored: &mut [ScoredListing], cfg: &ValuationConfig) {
    let min_sim = cfg.thresholds.low_min_similarity;
    for s in scored.iter_mut() {
        if s.similarity.score < min_sim {
            s.excluded = Some(Exclusion::LowSimilarity);
        }
    }

    // Per-seller cap: keep the most similar listings of each seller.
    let mut by_seller: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, s) in scored.iter().enumerate() {
        if s.excluded.is_none() {
            by_seller.entry(s.listing.seller.as_str()).or_default().push(i);
        }
    }
    let mut capped = Vec::new();
    for idxs in by_seller.values() {
        if idxs.len() > cfg.per_seller_cap {
            let mut sorted = idxs.clone();
            sorted.sort_by(|a, b| scored[*b].similarity.score.total_cmp(&scored[*a].similarity.score));
            capped.extend_from_slice(&sorted[cfg.per_seller_cap..]);
        }
    }
    for i in capped {
        scored[i].excluded = Some(Exclusion::SellerCap);
    }

    // Robust outlier removal on log prices (median / MAD), catches price fixers and
    // fantasy asks. Close analogs and weaker ones are tested separately: a crowd of
    // cheap weaker listings must not make the few real analogs look like outliers.
    let close_sim = cfg.thresholds.close_similarity;
    for want_close in [true, false] {
        let idx: Vec<usize> = (0..scored.len())
            .filter(|i| {
                let s = &scored[*i];
                s.excluded.is_none() && (s.similarity.score >= close_sim) == want_close
            })
            .collect();
        if idx.len() < 4 {
            continue;
        }
        let logs: Vec<f64> = idx.iter().map(|i| scored[*i].adjusted_ex.max(1e-9).ln()).collect();
        let med = median(logs.clone()).unwrap_or(0.0);
        let mad = median(logs.iter().map(|l| (l - med).abs()).collect()).unwrap_or(0.0);
        let scale = (mad * 1.4826).max(0.25);
        for (i, l) in idx.iter().zip(&logs) {
            if scored[*i].adjusted_ex <= 0.0 || ((l - med) / scale).abs() > 3.0 {
                scored[*i].excluded = Some(Exclusion::Outlier);
            }
        }
    }
}

/// Mean key-mod tier gap from which a listing counts as weaker (or, negated,
/// stronger) than the item.
const DIRECTION_GAP: f64 = 0.4;

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

/// Weighted quantile over (value, weight) pairs.
fn weighted_quantile(pairs: &[(f64, f64)], q: f64) -> Option<f64> {
    let mut v: Vec<(f64, f64)> = pairs.iter().copied().filter(|(_, w)| *w > 0.0).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: f64 = v.iter().map(|(_, w)| w).sum();
    let target = q * total;
    let mut acc = 0.0;
    for (value, w) in &v {
        acc += w;
        if acc >= target {
            return Some(*value);
        }
    }
    v.last().map(|(x, _)| *x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::{Currency, Price};
    use crate::demo::DemoMarket;
    use crate::filters::FilterDefaults;
    use std::time::Duration;
    use valtrix_poe_data::parse_item;

    fn item(name: &str) -> valtrix_poe_data::ItemData {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        parse_item(&std::fs::read_to_string(path).unwrap()).unwrap().item
    }

    struct Fixed(Vec<Listing>);
    impl MarketSource for Fixed {
        fn name(&self) -> &str {
            "fixed"
        }
        fn is_demo(&self) -> bool {
            false
        }
        fn rates(&self) -> Result<Rates, MarketError> {
            Ok(Rates::DEMO)
        }
        fn search(&self, _: &SearchQuery, _: &AtomicBool) -> Result<SearchResponse, MarketError> {
            Ok(SearchResponse {
                total: self.0.len(),
                listings: self.0.clone(),
                web_url: None,
                more: None,
            })
        }
    }

    #[test]
    fn trade_link_searches_the_same_as_the_check() {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/RareItem.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        let item = valtrix_poe_data::parse_item(&std::fs::read_to_string(path).unwrap())
            .unwrap()
            .item;
        let mut f = SearchFilters::from_item(&item, &crate::filters::FilterDefaults::default());
        let same = |f: &SearchFilters| {
            // The order of the stats means nothing to the site.
            let sorted = |mut q: serde_json::Value| {
                if let Some(list) = q["query"]["stats"][0]["filters"].as_array_mut() {
                    list.sort_by_key(|s| s["id"].to_string());
                }
                q
            };
            let step = plan_steps(f, 1).remove(0);
            let check = crate::trade::api_query(&to_query(f, &step, 10));
            let link = crate::trade_url::build_json(f, &item);
            assert_eq!(sorted(check), sorted(link));
        };
        same(&f);
        f.single_mod = Some(true);
        f.use_base_type = false;
        f.use_item_level = true;
        f.corrupted = Some(false);
        f.max_age_days = 3;
        let on = f.stats.iter().position(|s| s.enabled).unwrap();
        f.stats[on].enabled = false;
        for s in &mut f.stats {
            s.max = s.item_value;
        }
        same(&f);
    }

    #[test]
    fn weighted_quantiles() {
        let p = [(1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (100.0, 0.0)];
        assert_eq!(weighted_quantile(&p, 0.5), Some(2.0));
        assert_eq!(median(vec![3.0, 1.0, 2.0, 4.0]), Some(2.5));
    }

    #[test]
    fn no_listings_means_insufficient_data_not_a_price() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        let r = run_valuation(
            &Fixed(vec![]),
            &f,
            &ValuationConfig::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(r.confidence, Confidence::Insufficient);
        assert!(r.estimate.is_none());
        assert!(r.reasons.contains(&Reason::NoListings));
    }

    #[test]
    fn price_fixer_is_excluded_and_seller_capped() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        let stats: Vec<ListingStat> = f
            .stats
            .iter()
            .map(|s| ListingStat {
                template: s.template.clone(),
                value: s.item_value.unwrap(),
                tier: None,
                range: None,
                ends: None,
            })
            .collect();
        let mk = |id: usize, seller: &str, ex: f64| Listing {
            id: id.to_string(),
            seller: seller.into(),
            price: Price {
                amount: ex,
                currency: Currency::Exalted,
            },
            indexed_hours_ago: 5.0,
            online: true,
            base_type: "Rider Bow".into(),
            item_level: Some(80),
            quality: 0,
            frame_type: None,
            stats: stats.clone(),
        };
        let mut ls: Vec<Listing> = (0..10).map(|i| mk(i, &format!("s{i}"), 100.0 + i as f64)).collect();
        ls.push(mk(50, "fixer", 2.0));
        ls.push(mk(51, "s0", 104.0));
        ls.push(mk(52, "s0", 105.0));
        let r = run_valuation(
            &Fixed(ls),
            &f,
            &ValuationConfig::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        let fixer = r.listings.iter().find(|s| s.listing.seller == "fixer").unwrap();
        assert_eq!(fixer.excluded, Some(Exclusion::Outlier));
        let s0_used = r
            .listings
            .iter()
            .filter(|s| s.listing.seller == "s0" && s.excluded.is_none())
            .count();
        assert_eq!(s0_used, 2);
        let e = r.estimate.unwrap();
        assert!(e.mid_ex > 95.0 && e.mid_ex < 115.0, "{e:?}");
        assert_eq!(r.confidence, Confidence::High);
        assert!(r.reasons.contains(&Reason::Market { total: 13, sellers: 10 }));
    }

    fn exact_stats(f: &SearchFilters, k: f64) -> Vec<ListingStat> {
        f.stats
            .iter()
            .map(|s| ListingStat {
                template: s.template.clone(),
                value: s.item_value.unwrap() * k,
                tier: None,
                range: None,
                ends: None,
            })
            .collect()
    }

    fn listing_of(id: usize, seller: &str, ex: f64, stats: Vec<ListingStat>) -> Listing {
        Listing {
            id: id.to_string(),
            seller: seller.into(),
            price: Price {
                amount: ex,
                currency: Currency::Exalted,
            },
            indexed_hours_ago: 5.0,
            online: true,
            base_type: "Rider Bow".into(),
            item_level: Some(80),
            quality: 0,
            frame_type: None,
            stats,
        }
    }

    #[test]
    fn few_sellers_cap_confidence() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        // 10 perfect analogs, but only from two sellers (per-seller cap keeps 2 each).
        let ls: Vec<Listing> = (0..10)
            .map(|i| listing_of(i, if i % 2 == 0 { "a" } else { "b" }, 100.0, exact_stats(&f, 1.0)))
            .collect();
        let r = run_valuation(
            &Fixed(ls),
            &f,
            &ValuationConfig::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(r.confidence, Confidence::Low);
        assert!(r.reasons.contains(&Reason::ThinMarket { sellers: 2 }));
    }

    /// Returns its listings but reports a larger result set, like one fetched page.
    struct FirstPage(Vec<Listing>, usize);

    impl MarketSource for FirstPage {
        fn name(&self) -> &str {
            "first page"
        }
        fn is_demo(&self) -> bool {
            false
        }
        fn rates(&self) -> Result<Rates, MarketError> {
            Ok(Rates::DEMO)
        }
        fn search(&self, _: &SearchQuery, _: &AtomicBool) -> Result<SearchResponse, MarketError> {
            Ok(SearchResponse {
                total: self.1,
                listings: self.0.clone(),
                web_url: None,
                more: None,
            })
        }
    }

    #[test]
    fn a_page_of_the_cheapest_is_never_high_confidence() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        let ls: Vec<Listing> = (0..10)
            .map(|i| listing_of(i, &format!("s{i}"), 100.0, exact_stats(&f, 1.0)))
            .collect();
        let cfg = ValuationConfig {
            max_steps: 1,
            ..ValuationConfig::default()
        };
        let run = |source: &dyn MarketSource| run_valuation(source, &f, &cfg, &AtomicBool::new(false), |_| {}).unwrap();

        let whole = run(&Fixed(ls.clone()));
        assert_eq!(whole.confidence, Confidence::High, "{:?}", whole.reasons);
        assert!(!whole.partial_sample());

        let page = run(&FirstPage(ls, 31));
        assert_eq!(page.confidence, Confidence::Medium, "{:?}", page.reasons);
        assert!(page.partial_sample());
        assert!(page.reasons.contains(&Reason::CheapestSample { seen: 10, total: 31 }));
        // The cap is about coverage, not about the sellers.
        assert!(!page.reasons.iter().any(|x| matches!(x, Reason::ThinMarket { .. })));
    }

    #[test]
    fn better_rolled_analogs_are_priced_down() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        // Every analog rolls 25% better than the item and asks 100 ex.
        let ls: Vec<Listing> = (0..10)
            .map(|i| listing_of(i, &format!("s{i}"), 100.0, exact_stats(&f, 1.25)))
            .collect();
        let r = run_valuation(
            &Fixed(ls),
            &f,
            &ValuationConfig::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        let mid = r.estimate.unwrap().mid_ex;
        assert!(mid < 90.0 && mid > 75.0, "{mid}");
        assert!(
            r.reasons
                .iter()
                .any(|x| matches!(x, Reason::RollAdjusted { count: 10 }))
        );
    }

    const TIERED_BOOTS: &str = "Item Class: Boots
Rarity: Rare
Doom Track
Sandsworn Sandals
--------
Item Level: 82
--------
{ Prefix Modifier \"Hellion's\" (Tier: 1) — Speed }
35(33-35)% increased Movement Speed
{ Prefix Modifier \"Vigorous\" (Tier: 2) — Life }
+120(110-124) to maximum Life
{ Suffix Modifier \"of the Kiln\" (Tier: 2) — Elemental, Fire, Resistance }
+38(36-40)% to Fire Resistance
{ Suffix Modifier \"of the Fox\" (Tier: 4) — Attribute }
+20(18-22) to Dexterity
";
    const MS: &str = "#% increased Movement Speed";
    const LIFE: &str = "+# to maximum Life";
    const FIRE: &str = "+#% to Fire Resistance";

    fn tiered_filters() -> SearchFilters {
        let item = parse_item(TIERED_BOOTS).unwrap().item;
        SearchFilters::from_item(&item, &FilterDefaults::default())
    }

    /// Boots listing; `life` picks the life tier: 2 = the item's tier, 4 = two lower.
    fn boots(id: usize, ex: f64, life_tier: u32) -> Listing {
        let (life, range) = match life_tier {
            2 => (115.0, (110.0, 124.0)),
            3 => (100.0, (95.0, 109.0)),
            _ => (90.0, (85.0, 94.0)),
        };
        let stat = |t: &str, value: f64, tier: u32, range: (f64, f64)| ListingStat {
            template: t.into(),
            value,
            tier: Some(tier),
            range: Some(range),
            ends: None,
        };
        let mut l = listing_of(
            id,
            &format!("seller{id}"),
            ex,
            vec![
                stat(MS, 34.0, 1, (33.0, 35.0)),
                stat(LIFE, life, life_tier, range),
                stat(FIRE, 37.0, 2, (36.0, 40.0)),
            ],
        );
        l.base_type = "Sandsworn Sandals".into();
        l
    }

    fn value(listings: Vec<Listing>) -> ValuationResult {
        run_valuation(
            &Fixed(listings),
            &tiered_filters(),
            &ValuationConfig::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap()
    }

    #[test]
    fn same_tier_analogs_drive_the_estimate() {
        // Six same-tier analogs ask ~100 ex; twenty cheap listings carry the same
        // mods but life two tiers lower. The cheap ones must not set the price.
        let mut ls: Vec<Listing> = (0..6).map(|i| boots(i, 95.0 + 3.0 * i as f64, 2)).collect();
        ls.extend((10..30).map(|i| boots(i, 8.0 + (i % 5) as f64, 4)));
        let r = value(ls);
        let e = r.estimate.unwrap();
        assert!(e.mid_ex > 85.0 && e.mid_ex < 120.0, "{e:?}");
        assert!(e.low_ex > 50.0, "{e:?}");
        assert!(r.confidence >= Confidence::Medium, "{:?}", r.reasons);
        assert!(
            r.reasons.contains(&Reason::Analogs { used: 26, close: 6 }),
            "{:?}",
            r.reasons
        );
        assert!(!r.reasons.iter().any(|x| matches!(x, Reason::FewCloseAnalogs { .. })));
        // Best analogs first in the listing table.
        assert!(r.listings[..6].iter().all(|s| s.similarity.tier_gap.abs() < 1e-9));
    }

    #[test]
    fn thin_market_is_low_confidence_with_a_wide_range() {
        // One same-tier listing at 300 ex, the rest one tier lower around 50 ex.
        let mut ls = vec![boots(0, 300.0, 2)];
        ls.extend((1..6).map(|i| boots(i, 45.0 + 2.0 * i as f64, 3)));
        let r = value(ls);
        assert_eq!(r.confidence, Confidence::Low, "{:?}", r.reasons);
        let few = r.reasons.iter().find_map(|x| match x {
            Reason::FewCloseAnalogs {
                close,
                nearest_ex,
                nearest_similarity,
            } => Some((*close, *nearest_ex, *nearest_similarity)),
            _ => None,
        });
        let (close, nearest, nearest_sim) = few.expect("FewCloseAnalogs reason");
        assert_eq!(close, 1);
        assert_eq!(nearest, Some(300.0));
        assert!(nearest_sim > 0.95);
        let e = r.estimate.unwrap();
        assert!(e.high_ex / e.low_ex >= 4.0, "{e:?}");
        assert!(e.low_ex <= e.mid_ex && e.mid_ex <= e.high_ex, "{e:?}");
        // The weaker listings bound the price from below.
        assert!(e.mid_ex >= 45.0, "{e:?}");
    }

    #[test]
    fn only_weaker_analogs_give_a_floor() {
        let ls: Vec<Listing> = (0..5).map(|i| boots(i, 40.0 + i as f64, 3)).collect();
        let r = value(ls);
        assert_eq!(r.confidence, Confidence::Low, "{:?}", r.reasons);
        let floor = r.reasons.iter().find_map(|x| match x {
            Reason::PriceFloor { floor_ex } => Some(*floor_ex),
            _ => None,
        });
        assert_eq!(floor, Some(42.0), "{:?}", r.reasons);
        let e = r.estimate.unwrap();
        assert!(e.mid_ex >= 42.0 && e.high_ex >= 4.0 * e.mid_ex, "{e:?}");
        assert!(
            r.reasons
                .iter()
                .any(|x| matches!(x, Reason::FewCloseAnalogs { close: 0, .. }))
        );
    }

    #[test]
    fn expensive_items_need_more_close_analogs() {
        // Four close analogs would be a Medium market for a cheap item, not for 900 ex.
        let ls: Vec<Listing> = (0..4).map(|i| boots(i, 900.0 + 10.0 * i as f64, 2)).collect();
        let r = value(ls);
        assert_eq!(r.confidence, Confidence::Low, "{:?}", r.reasons);
        assert!(
            r.reasons
                .iter()
                .any(|x| matches!(x, Reason::FewCloseAnalogs { close: 4, .. }))
        );
        let cheap: Vec<Listing> = (0..4).map(|i| boots(i, 20.0 + i as f64, 2)).collect();
        assert_eq!(value(cheap).confidence, Confidence::Medium);
    }

    #[test]
    fn ladder_is_tier_aware_and_within_budget() {
        let mut f = tiered_filters();
        // Dexterity starts disabled (low weight); enabled, it joins the filler group.
        for s in f.stats.iter_mut() {
            s.enabled = true;
        }
        let steps = plan_steps(&f, 3);
        assert_eq!(steps.len(), 3);
        let min_of = |step: &PlannedStep, t: &str| step.stats.iter().find(|s| s.template == t).and_then(|s| s.min);
        // Exact: key mods at their tier floor.
        assert_eq!(steps[0].kind, StepKind::Exact);
        assert_eq!(min_of(&steps[0], MS), Some(33.0));
        assert_eq!(min_of(&steps[0], LIFE), Some(110.0));
        // Relaxed: key mods one tier lower, fillers as "at least half of them".
        assert_eq!(steps[1].kind, StepKind::Relaxed);
        assert_eq!(
            min_of(&steps[1], LIFE),
            Some((110.0f64 / crate::filters::TIER_STEP).floor())
        );
        let (n, group) = steps[1].any_of.as_ref().expect("count group");
        assert_eq!((*n, group.len()), (1, 2));
        let q = to_query(&f, &steps[1], 20);
        assert_eq!(q.groups.len(), 1);
        assert_eq!(q.stats.len(), 2);
        // Core: key mods only, across the class.
        assert_eq!(steps[2].kind, StepKind::Core);
        assert!(steps[2].by_class && steps[2].any_of.is_none());
        assert_eq!(steps[2].stats.len(), 2);
        assert_eq!(plan_steps(&f, 2).len(), 2);
    }

    #[test]
    fn demo_market_runs_full_pipeline() {
        for name in [
            "RareItem",
            "ArmourHighValueRareItem",
            "UniqueItem",
            "MagicItem",
            "NormalItem",
        ] {
            let it = item(name);
            let f = SearchFilters::from_item(&it, &FilterDefaults::default());
            let src = DemoMarket::for_item(&it).with_latency(Duration::ZERO);
            let r = run_valuation(&src, &f, &ValuationConfig::default(), &AtomicBool::new(false), |_| {}).unwrap();
            assert!(r.is_demo);
            assert!(r.reasons.contains(&Reason::DemoData));
            assert!(!r.steps.is_empty());
            if let Some(e) = r.estimate {
                assert!(e.low_ex <= e.mid_ex && e.mid_ex <= e.high_ex, "{name}: {e:?}");
            }
        }
    }

    #[test]
    fn listings_arrive_before_the_estimate() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        let src = DemoMarket::for_item(&it).with_latency(Duration::ZERO);
        let mut partials = Vec::new();
        let r = run_valuation(&src, &f, &ValuationConfig::default(), &AtomicBool::new(false), |p| {
            if let Progress::Partial(p) = p {
                partials.push(p);
            }
        })
        .unwrap();
        // A partial after every step that may be followed by another (the ladder can
        // stop early); each holds only listings the final result has too.
        assert!(!partials.is_empty() && partials.len() >= r.steps.len() - 1);
        for p in &partials {
            assert!(p.listings.len() <= r.listings.len());
            assert!(
                p.listings
                    .iter()
                    .all(|l| r.listings.iter().any(|x| x.listing.id == l.listing.id))
            );
        }
    }

    #[test]
    fn pause_stops_when_cancelled() {
        let started = Instant::now();
        let r = pause(Duration::from_secs(5), &AtomicBool::new(true));
        assert_eq!(r, Err(MarketError::Cancelled));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(pause(Duration::from_millis(10), &AtomicBool::new(false)), Ok(()));
    }

    #[test]
    fn cancellation_stops_the_ladder() {
        let it = item("RareItem");
        let f = SearchFilters::from_item(&it, &FilterDefaults::default());
        let src = DemoMarket::for_item(&it).with_latency(Duration::ZERO);
        let r = run_valuation(&src, &f, &ValuationConfig::default(), &AtomicBool::new(true), |_| {});
        assert_eq!(r.unwrap_err(), MarketError::Cancelled);
    }
}
