//! Live check of the official trade source: one full valuation of an item text file.
//!
//! `cargo run -p valtrix-pricecheck --example trade_smoke -- <item.txt>`
//!
//! Sends at most 3 searches + 6 fetches (within GGG limits) and one poe.ninja request.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters};
use valtrix_pricecheck::market::MarketSource;
use valtrix_pricecheck::trade::{RatesProvider, TradeMarket, rates_from_divine_values};
use valtrix_pricecheck::valuation::{ValuationConfig, run_valuation};

fn main() {
    let path = std::env::args().nth(1).expect("usage: trade_smoke <item.txt>");
    let item = valtrix_poe_data::parse_item(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .item;
    let ua = format!(
        "Valtrix/{} (contact: https://github.com/dvxzr/poe2-valtrix)",
        env!("CARGO_PKG_VERSION")
    );
    let league = valtrix_poe_data::trade_data::latest_league().id;

    let agent: ureq::Agent = ureq::Agent::config_builder().user_agent(&ua).build().into();
    let text = agent
        .get("https://poe.ninja/poe2/api/economy/exchange/current/overview")
        .query("league", league)
        .query("type", "Currency")
        .call()
        .unwrap()
        .body_mut()
        .read_to_string()
        .unwrap();
    let ov = valtrix_economy::parse_overview(&text).unwrap();
    let rates = rates_from_divine_values(ov.ex_per_div, |id| {
        ov.items.iter().find(|i| i.id == id).map(|i| i.value_div)
    });
    println!("rates: {:?}", rates.map(|r| r.ex_per_unit));
    let provider: RatesProvider = Arc::new(move |_| rates);

    let market = TradeMarket::new(&ua, provider);
    let filters = SearchFilters::from_item(&item, &FilterDefaults::default());
    println!("item: {} / {:?}", item.display_name(), item.base_type);
    for s in filters.enabled_stats() {
        println!("  filter {:?} {} min={:?}", s.kind, s.template, s.min);
    }
    let r = run_valuation(
        &market,
        &filters,
        &ValuationConfig::default(),
        &AtomicBool::new(false),
        |p| println!("  progress {p:?}"),
    );
    let r = match r {
        Ok(r) => r,
        Err(e) => {
            println!("FAILED: {e}");
            return;
        }
    };
    println!(
        "source={} demo={} elapsed={}ms web={:?}",
        market.name(),
        r.is_demo,
        r.elapsed_ms,
        r.web_url
    );
    for s in &r.steps {
        println!(
            "step {:?}: total={} fetched={} median={:?} stats={}",
            s.kind,
            s.total,
            s.fetched,
            s.median_ex,
            s.stats_used.len()
        );
    }
    for s in r.listings.iter().take(25) {
        println!(
            "  {:>8.1} ex (adj {:>8.1}) sim={:.2} roll={:.2} m/x/e={}/{}/{} {:>5.1}h {} {:?}",
            s.price_ex,
            s.adjusted_ex,
            s.similarity.score,
            s.similarity.roll_factor,
            s.similarity.matched,
            s.similarity.missing,
            s.similarity.extra,
            s.listing.indexed_hours_ago,
            s.listing.base_type,
            s.excluded
        );
    }
    if std::env::var("SMOKE_STATS").is_ok() {
        println!("item templates:");
        for f in &filters.stats {
            println!("    [{:?}] {:?} = {:?}", f.kind, f.template, f.item_value);
        }
        for s in r.listings.iter().take(3) {
            println!("  listing {} {:.0} ex:", s.listing.base_type, s.price_ex);
            for st in &s.listing.stats {
                let known = filters.stats.iter().any(|f| f.template == st.template);
                println!(
                    "    {} {:?} = {}",
                    if known { "OK " } else { "-- " },
                    st.template,
                    st.value
                );
            }
        }
    }
    println!("estimate={:?}", r.estimate);
    println!(
        "confidence={:?} used={} found={}",
        r.confidence, r.analogs_used, r.total_found
    );
    for reason in &r.reasons {
        println!("  reason {reason:?}");
    }
}
