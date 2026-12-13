//! Prints demo valuations for all fixture items (developer sanity check).
use std::sync::atomic::AtomicBool;
use std::time::Duration;
use valtrix_pricecheck::{demo::DemoMarket, filters::*, valuation::*};

fn main() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/items/ee2");
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_none_or(|x| x != "txt") {
            continue;
        }
        let item = valtrix_poe_data::parse_item(&std::fs::read_to_string(&p).unwrap())
            .unwrap()
            .item;
        let f = SearchFilters::from_item(&item, &FilterDefaults::default());
        let src = DemoMarket::for_item(&item).with_latency(Duration::ZERO);
        let r = run_valuation(&src, &f, &ValuationConfig::default(), &AtomicBool::new(false), |_| {}).unwrap();
        println!(
            "{:28} {:?} steps={} used={} est={:?} prem={:?}",
            p.file_stem().unwrap().to_string_lossy(),
            r.confidence,
            r.steps.len(),
            r.analogs_used,
            r.estimate
                .map(|e| (e.low_ex.round(), e.mid_ex.round(), e.high_ex.round())),
            r.combination_premium.map(|x| (x * 100.0).round() / 100.0)
        );
    }
}
