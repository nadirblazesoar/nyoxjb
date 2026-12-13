// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Calibration of the valuation on real trade data (leave-one-out backtest).
//!
//! ```text
//! cargo run --release -p valtrix-pricecheck --example calibrate -- record       # live, once
//! cargo run --release -p valtrix-pricecheck --example calibrate -- eval         # offline
//! cargo run --release -p valtrix-pricecheck --example calibrate -- sweep        # offline grid
//! cargo run --release -p valtrix-pricecheck --example calibrate -- eval-replay  # exact replay
//! ```
//!
//! `record` picks real rare listings across item classes and price positions, rebuilds
//! each one as clipboard text, runs the full valuation against the live trade site and
//! stores every search response under `target/calib/` (rate-limited, ~100 searches),
//! plus `response_classes.json` (response file → item class).
//!
//! `eval` / `sweep` never touch the network. They answer every search from a **local
//! market**: all recorded listings of the sample's item class, pooled and deduplicated,
//! filtered with the query's own semantics (stats, `count` groups, base type, item
//! level, listing age) and sorted by price. So the valuation can change its queries
//! freely. Leave-one-out: the sample's own listing is never in the pool. The pool only
//! contains what earlier searches returned (small, biased towards those searches, no
//! corrupted / status information): treat the metrics as directional.
//! `eval-replay` answers only the exact recorded queries (misses once queries change).
//!
//! Asking prices are not sale prices — the metric measures agreement with the market's
//! asks, which is what the estimate claims to describe.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use valtrix_pricecheck::currency::{Currency, Price, Rates};
use valtrix_pricecheck::filters::{FilterDefaults, SearchFilters};
use valtrix_pricecheck::market::{Listing, MarketError, MarketSource, SearchQuery, SearchResponse};
use valtrix_pricecheck::trade::{RatesProvider, TradeMarket, rates_from_divine_values, strip_markup};
use valtrix_pricecheck::valuation::{ValuationConfig, run_valuation};

const DIR: &str = "target/calib";

/// (item class as the clipboard writes it, a stat that makes the search non-trivial, min)
const SEEDS: &[(&str, &str, f64)] = &[
    ("Bows", "#% increased Physical Damage", 100.0),
    ("Body Armours", "+# to maximum Life", 80.0),
    ("Boots", "#% increased Movement Speed", 25.0),
    ("Rings", "+# to maximum Life", 40.0),
    ("Amulets", "+# to maximum Life", 30.0),
    ("Gloves", "+# to maximum Life", 50.0),
    ("Helmets", "+# to maximum Life", 60.0),
    ("Wands", "#% increased Spell Damage", 60.0),
    ("Quarterstaves", "#% increased Physical Damage", 100.0),
    ("Belts", "+# to maximum Life", 50.0),
];
/// Minimum asking price (exalted equivalent) of the three samples taken per class:
/// cheap, mid and expensive items. One sample per bracket, from a little above the
/// bracket floor (index 5 of the price-sorted result list).
const BRACKETS: &[f64] = &[5.0, 50.0, 500.0];
const PICK: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Sample {
    id: String,
    class: String,
    #[serde(default)]
    bracket: f64,
    text: String,
    price: Price,
}

fn ua() -> String {
    format!(
        "Valtrix/{} (contact: https://github.com/dvxzr/poe2-valtrix)",
        env!("CARGO_PKG_VERSION")
    )
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Records every search it forwards (record mode) or answers from disk (replay mode),
/// and removes the sample's own listing from results (leave-one-out).
struct Replay<'a> {
    live: Option<&'a TradeMarket>,
    dir: PathBuf,
    rates: Rates,
    exclude: String,
    /// Item class of the sample (record mode files it in `response_classes.json`).
    class: String,
}

const CLASS_INDEX: &str = "response_classes.json";

fn load_class_index(dir: &Path) -> HashMap<String, String> {
    std::fs::read_to_string(dir.join(CLASS_INDEX))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Offline market built from every recorded response of one item class.
struct LocalMarket {
    /// Sorted by price (exalted) ascending, deduplicated by listing id.
    pool: Vec<Listing>,
    rates: Rates,
    exclude: String,
}

impl LocalMarket {
    fn pools(dir: &Path, rates: &Rates) -> HashMap<String, Vec<Listing>> {
        let index = load_class_index(dir);
        assert!(
            !index.is_empty(),
            "{} is missing: record first (it maps response files to item classes)",
            dir.join(CLASS_INDEX).display()
        );
        let mut pools: HashMap<String, HashMap<String, Listing>> = HashMap::new();
        for (file, class) in &index {
            let Ok(text) = std::fs::read_to_string(dir.join("responses").join(file)) else {
                continue;
            };
            let resp: SearchResponse = serde_json::from_str(&text).unwrap();
            let pool = pools.entry(class.clone()).or_default();
            for l in resp.listings {
                pool.entry(l.id.clone()).or_insert(l);
            }
        }
        pools
            .into_iter()
            .map(|(class, by_id)| {
                let mut v: Vec<Listing> = by_id.into_values().collect();
                v.sort_by(|a, b| {
                    rates
                        .to_exalted(a.price)
                        .total_cmp(&rates.to_exalted(b.price))
                        .then(a.id.cmp(&b.id))
                });
                (class, v)
            })
            .collect()
    }
}

impl MarketSource for LocalMarket {
    fn name(&self) -> &str {
        "Local"
    }
    fn is_demo(&self) -> bool {
        false
    }
    fn rates(&self) -> Result<Rates, MarketError> {
        Ok(self.rates)
    }
    fn search(&self, q: &SearchQuery, _: &AtomicBool) -> Result<SearchResponse, MarketError> {
        let max_hours = q.max_age_days as f32 * 24.0;
        let matched: Vec<&Listing> = self
            .pool
            .iter()
            .filter(|l| l.id != self.exclude)
            .filter(|l| q.base_type.as_ref().is_none_or(|b| &l.base_type == b))
            .filter(|l| match (q.item_level_min, l.item_level) {
                (Some(min), Some(lvl)) => lvl >= min,
                _ => true,
            })
            .filter(|l| l.indexed_hours_ago <= max_hours)
            .filter(|l| q.stats_match(l))
            .collect();
        Ok(SearchResponse {
            total: matched.len(),
            listings: matched.into_iter().take(q.limit).cloned().collect(),
            web_url: None,
            more: None,
        })
    }
}

impl MarketSource for Replay<'_> {
    fn name(&self) -> &str {
        "Replay"
    }
    fn is_demo(&self) -> bool {
        false
    }
    fn rates(&self) -> Result<Rates, MarketError> {
        Ok(self.rates)
    }
    fn search(&self, q: &SearchQuery, cancel: &AtomicBool) -> Result<SearchResponse, MarketError> {
        let key = serde_json::to_string(q).unwrap();
        let file = self.dir.join(format!("{:016x}.json", fnv(&key)));
        let mut resp: SearchResponse = match std::fs::read_to_string(&file) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| MarketError::BadResponse(e.to_string()))?,
            Err(_) => {
                let Some(live) = self.live else {
                    return Err(MarketError::BadResponse("not recorded".into()));
                };
                let r = live.search(q, cancel)?;
                std::fs::write(&file, serde_json::to_string(&r).unwrap()).unwrap();
                let root = self.dir.parent().unwrap_or(&self.dir);
                let mut index = load_class_index(root);
                if let Some(name) = file.file_name().and_then(|n| n.to_str()) {
                    index.insert(name.to_owned(), self.class.clone());
                    std::fs::write(root.join(CLASS_INDEX), serde_json::to_string_pretty(&index).unwrap()).unwrap();
                }
                r
            }
        };
        let before = resp.listings.len();
        resp.listings.retain(|l| l.id != self.exclude);
        if resp.listings.len() < before {
            resp.total = resp.total.saturating_sub(1);
        }
        Ok(resp)
    }
}

/// Rebuilds clipboard text (Ctrl+C format) from a trade listing.
fn item_text(class: &str, item: &Value) -> Option<String> {
    let lines = |key: &str, marker: &str| -> Vec<String> {
        item[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m.as_str().or_else(|| m["description"].as_str()))
            .flat_map(|d| d.lines().map(strip_markup).collect::<Vec<_>>())
            .map(|l| {
                if marker.is_empty() {
                    l
                } else {
                    format!("{l} ({marker})")
                }
            })
            .collect()
    };
    let mut t = format!(
        "Item Class: {class}\nRarity: Rare\n{}\n{}\n--------\nItem Level: {}\n--------\n",
        item["name"].as_str()?,
        item["baseType"].as_str()?,
        item["ilvl"].as_u64()?
    );
    for (key, marker) in [
        ("runeMods", "rune"),
        ("enchantMods", "enchant"),
        ("implicitMods", "implicit"),
    ] {
        let l = lines(key, marker);
        if !l.is_empty() {
            t += &format!("{}\n--------\n", l.join("\n"));
        }
    }
    let mut explicit = lines("fracturedMods", "fractured");
    explicit.extend(lines("explicitMods", ""));
    explicit.extend(lines("desecratedMods", "desecrated"));
    explicit.extend(lines("craftedMods", "crafted"));
    if explicit.len() < 3 {
        return None;
    }
    t += &explicit.join("\n");
    t.push('\n');
    if item["corrupted"].as_bool() == Some(true) {
        t += "--------\nCorrupted\n";
    }
    Some(t)
}

fn load_rates(dir: &Path) -> Rates {
    // A recording made before a currency was added has fewer rates: the new ones stay
    // unknown (0) for it.
    let text = std::fs::read_to_string(dir.join("rates.json")).expect("run `record` first");
    let mut v: Value = serde_json::from_str(&text).unwrap();
    if let Some(list) = v["ex_per_unit"].as_array_mut() {
        list.resize(Currency::ALL.len(), json!(0.0));
    }
    serde_json::from_value(v).unwrap()
}

fn record() {
    let dir = PathBuf::from(DIR);
    let resp_dir = dir.join("responses");
    std::fs::create_dir_all(&resp_dir).unwrap();
    let league = valtrix_poe_data::trade_data::latest_league().id;

    let agent: ureq::Agent = ureq::Agent::config_builder().user_agent(ua()).build().into();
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
    })
    .unwrap();
    std::fs::write(dir.join("rates.json"), serde_json::to_string(&rates).unwrap()).unwrap();
    println!("rates: 1 div = {:.1} ex", rates.rate(Currency::Divine));

    let provider: RatesProvider = Arc::new(move |_| Some(rates));
    // Batch run, deliberately slow and irregular: every request (search or fetch) waits a
    // random 10–30 s after the previous one, so ≤ 6 requests / min and no fixed cadence
    // (GGG allows 15 searches / min). Any 429 stops the whole run (see `stop_on_limit`).
    let market = TradeMarket::new(&ua(), provider)
        .with_random_spacing(Duration::from_secs(10), Duration::from_secs(30))
        .with_max_wait(Duration::from_secs(60));
    let cancel = AtomicBool::new(false);

    let samples_file = dir.join("samples.json");
    let mut samples: Vec<Sample> = std::fs::read_to_string(&samples_file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();

    for ((class, stat, min), bracket) in SEEDS.iter().flat_map(|seed| BRACKETS.iter().map(move |b| (seed, *b))) {
        if samples.iter().any(|s| s.class == *class && s.bracket == bracket) {
            println!("{class} ≥{bracket} ex: already sampled");
            continue;
        }
        let category = valtrix_poe_data::trade_data::category_for_class(class).unwrap();
        let local = valtrix_poe_data::trade_data::has_local_stats(Some(category));
        let stat_id = valtrix_poe_data::trade_data::trade_stat(stat, valtrix_poe_data::ModKind::Explicit, local)
            .unwrap_or_else(|| panic!("no trade id for {stat}"))
            .id;
        let body = json!({
            "query": {
                "status": { "option": "securable" },
                "stats": [{ "type": "and", "filters": [{ "id": stat_id, "value": { "min": min } }] }],
                "filters": {
                    "type_filters": { "filters": { "category": { "option": category }, "rarity": { "option": "rare" } } },
                    "misc_filters": { "filters": { "identified": { "option": "true" } } },
                    "trade_filters": { "filters": {
                        "indexed": { "option": "2weeks" },
                        "price": { "min": bracket }
                    } }
                }
            },
            "sort": { "price": "asc" }
        });
        let (qid, total, ids) = match market.search_ids(&body, &cancel) {
            Ok(r) => r,
            Err(e) => {
                println!("{class}: search failed: {e}");
                stop_on_limit(&e);
                continue;
            }
        };
        let picked: Vec<String> = ids.get(PICK).cloned().into_iter().collect();
        println!("{class} ≥{bracket} ex: {total} listings, picked {}", picked.len());
        let raw = match market.fetch_raw(&picked, &qid, &cancel) {
            Ok(r) => r,
            Err(e) => {
                println!("{class}: fetch failed: {e}");
                stop_on_limit(&e);
                continue;
            }
        };
        for r in raw.iter().filter(|r| !r.is_null()) {
            let (Some(id), Some(cur), Some(amount)) = (
                r["id"].as_str(),
                r["listing"]["price"]["currency"]
                    .as_str()
                    .and_then(Currency::from_trade_id),
                r["listing"]["price"]["amount"].as_f64(),
            ) else {
                continue;
            };
            let Some(text) = item_text(class, &r["item"]) else {
                continue;
            };
            let sample = Sample {
                id: id.to_owned(),
                class: (*class).to_owned(),
                bracket,
                text,
                price: Price { amount, currency: cur },
            };
            // Valuing it now records every search the ladder makes.
            let src = Replay {
                live: Some(&market),
                dir: resp_dir.clone(),
                rates,
                exclude: sample.id.clone(),
                class: sample.class.clone(),
            };
            match value(&src, &sample, &ValuationConfig::default()) {
                Some(Ok(r)) => println!(
                    "  {} {:.1} ex → {:?} {:?}",
                    sample.class,
                    rates.to_exalted(sample.price),
                    r.estimate.map(|e| e.mid_ex.round()),
                    r.confidence
                ),
                Some(Err(e)) => {
                    println!("  valuation failed: {e}");
                    stop_on_limit(&e);
                }
                None => println!("  unparsable item"),
            }
            samples.push(sample);
            std::fs::write(&samples_file, serde_json::to_string_pretty(&samples).unwrap()).unwrap();
        }
    }
    println!("{} samples recorded", samples.len());
}

/// Any rate-limit answer ends the batch: no waiting it out, no retries.
fn stop_on_limit(e: &MarketError) {
    if matches!(
        e,
        MarketError::RateLimited { .. } | MarketError::Blocked(_) | MarketError::Maintenance
    ) {
        println!("rate limited / refused — stopping the recording (resume later: already recorded samples are kept)");
        std::process::exit(2);
    }
}

fn value(
    src: &dyn MarketSource,
    s: &Sample,
    cfg: &ValuationConfig,
) -> Option<Result<valtrix_pricecheck::valuation::ValuationResult, MarketError>> {
    let item = valtrix_poe_data::parse_item(&s.text).ok()?.item;
    let filters = SearchFilters::from_item(&item, &FilterDefaults::default());
    Some(run_valuation(src, &filters, cfg, &AtomicBool::new(false), |_| {}))
}

#[derive(Debug, Default)]
struct Metrics {
    n: usize,
    with_estimate: usize,
    abs_log: Vec<f64>,
    bias: f64,
    in_range: usize,
    within_1_5: usize,
    within_2: usize,
    by_conf: HashMap<String, (usize, Vec<f64>)>,
}

impl Metrics {
    fn median_abs(&self) -> f64 {
        median(&self.abs_log)
    }
}

fn median(v: &[f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Local,
    Replay,
}

fn evaluate(cfg: &ValuationConfig, mode: Mode, verbose: bool) -> Metrics {
    let dir = PathBuf::from(DIR);
    let rates = load_rates(&dir);
    let samples: Vec<Sample> =
        serde_json::from_str(&std::fs::read_to_string(dir.join("samples.json")).unwrap()).unwrap();
    let pools = if mode == Mode::Local {
        let pools = LocalMarket::pools(&dir, &rates);
        if verbose {
            let mut sizes: Vec<_> = pools.iter().map(|(c, p)| format!("{c} {}", p.len())).collect();
            sizes.sort();
            println!("local market pool: {}", sizes.join(", "));
        }
        pools
    } else {
        HashMap::new()
    };
    let mut m = Metrics::default();
    for s in &samples {
        let src: Box<dyn MarketSource> = match mode {
            Mode::Local => Box::new(LocalMarket {
                pool: pools.get(&s.class).cloned().unwrap_or_default(),
                rates,
                exclude: s.id.clone(),
            }),
            Mode::Replay => Box::new(Replay {
                live: None,
                dir: dir.join("responses"),
                rates,
                exclude: s.id.clone(),
                class: s.class.clone(),
            }),
        };
        let src = src.as_ref();
        let actual = rates.to_exalted(s.price);
        m.n += 1;
        let Some(Ok(r)) = value(src, s, cfg) else {
            if verbose {
                println!("{:<14} {:>9.1}  (no result)", s.class, actual);
            }
            continue;
        };
        let conf = format!("{:?}", r.confidence);
        let Some(e) = r.estimate else {
            if verbose {
                println!("{:<14} {:>9.1}  —  {conf}", s.class, actual);
            }
            continue;
        };
        let err = (e.mid_ex / actual).ln();
        m.with_estimate += 1;
        m.abs_log.push(err.abs());
        m.bias += err;
        m.in_range += usize::from(actual >= e.low_ex && actual <= e.high_ex);
        m.within_1_5 += usize::from(err.abs() <= 1.5f64.ln());
        m.within_2 += usize::from(err.abs() <= 2f64.ln());
        let entry = m.by_conf.entry(conf.clone()).or_default();
        entry.0 += 1;
        entry.1.push(err.abs());
        if verbose {
            let steps: Vec<String> = r
                .steps
                .iter()
                .map(|st| format!("{}/{}", st.fetched, st.total))
                .collect();
            println!(
                "{:<14} {:>9.1}  est {:>9.1} [{:>8.1} – {:>9.1}]  ×{:<5.2} {conf:<12} analogs {:>2} steps {}",
                s.class,
                actual,
                e.mid_ex,
                e.low_ex,
                e.high_ex,
                err.exp(),
                r.analogs_used,
                steps.join(" ")
            );
            if std::env::var("CALIB_DETAIL").is_ok() {
                println!("      reasons: {:?}", r.reasons);
                for l in r.listings.iter().filter(|l| l.excluded.is_none()).take(8) {
                    println!(
                        "      {:>8.1} ex  sim {:.2}  gap {:>5.2}  keys {}/{}  step {}",
                        l.price_ex,
                        l.similarity.score,
                        l.similarity.tier_gap,
                        l.similarity.key_matched,
                        l.similarity.key_total,
                        l.step
                    );
                }
            }
        }
    }
    if m.with_estimate > 0 {
        m.bias /= m.with_estimate as f64;
    }
    m
}

fn print_metrics(label: &str, m: &Metrics) {
    let k = m.with_estimate.max(1) as f64;
    println!(
        "{label}: estimates {}/{}  median error ×{:.2}  bias ×{:.2}  within ×1.5 {:.0}%  within ×2 {:.0}%  actual in range {:.0}%",
        m.with_estimate,
        m.n,
        m.median_abs().exp(),
        m.bias.exp(),
        100.0 * m.within_1_5 as f64 / k,
        100.0 * m.within_2 as f64 / k,
        100.0 * m.in_range as f64 / k,
    );
    let mut confs: Vec<_> = m.by_conf.iter().collect();
    confs.sort_by_key(|(c, _)| (*c).clone());
    for (c, (n, errs)) in confs {
        println!("    {c:<7} n={n:<3} median error ×{:.2}", median(errs).exp());
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "valtrix_pricecheck=debug".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    let cfg = ValuationConfig::default();
    match std::env::args().nth(1).as_deref() {
        Some("record") => record(),
        Some("eval") => {
            let m = evaluate(&cfg, Mode::Local, true);
            print_metrics("default (local market)", &m);
        }
        Some("eval-replay") => {
            let m = evaluate(&cfg, Mode::Replay, true);
            print_metrics("default (replay)", &m);
        }
        Some("sweep") => sweep(&cfg),
        _ => eprintln!("usage: calibrate record|eval|eval-replay|sweep"),
    }
}

fn sweep(cfg: &ValuationConfig) {
    let run = |label: String, c: &ValuationConfig| print_metrics(&label, &evaluate(c, Mode::Local, false));
    run("default".into(), cfg);
    for v in [0.0, 0.5, 0.8, 1.0] {
        let mut c = *cfg;
        c.similarity.roll_elasticity = v;
        run(format!("roll_elasticity={v}"), &c);
    }
    for v in [0.3, 0.45, 0.6, 0.8] {
        let mut c = *cfg;
        c.similarity.key_tier_keep = v;
        run(format!("key_tier_keep={v}"), &c);
    }
    for v in [0.5, 0.75, 0.9] {
        let mut c = *cfg;
        c.similarity.filler_tier_keep = v;
        run(format!("filler_tier_keep={v}"), &c);
    }
    for v in [0.0, 0.15, 0.25] {
        let mut c = *cfg;
        c.similarity.extra_mod_penalty = v;
        run(format!("extra_mod_penalty={v}"), &c);
    }
    for v in [1.0, 2.0, 3.0, 5.0] {
        let mut c = *cfg;
        c.similarity_power = v;
        run(format!("similarity_power={v}"), &c);
    }
    for v in [0.6, 0.7, 0.8] {
        let mut c = *cfg;
        c.thresholds.close_similarity = v;
        run(format!("close_similarity={v}"), &c);
    }
    for v in [0.25, 0.35, 0.45] {
        let mut c = *cfg;
        c.thresholds.low_min_similarity = v;
        run(format!("low_min_similarity={v}"), &c);
    }
    for (keep, min_sim) in [(0.35, 0.4), (0.3, 0.45), (0.4, 0.4)] {
        let mut c = *cfg;
        c.similarity.key_tier_keep = keep;
        c.thresholds.low_min_similarity = min_sim;
        run(format!("key_tier_keep={keep} low_min_similarity={min_sim}"), &c);
    }
}
