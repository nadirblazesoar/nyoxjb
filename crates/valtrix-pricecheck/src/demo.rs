// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Demo market: synthetic listings generated around the checked item.
//!
//! Everything produced here is fake and is always flagged with `is_demo() == true`
//! so the UI can label it. It exists to exercise the real valuation pipeline and the
//! UI without touching the trade site.

use std::time::Duration;

use valtrix_poe_data::{ItemData, ModKind};

use crate::currency::{Currency, Price, Rates};
use crate::filters::stat_weight;
use crate::market::*;

/// Stats that may randomly appear on demo listings in addition to the item's own.
const EXTRA_POOL: &[(&str, f64, f64)] = &[
    ("+# to maximum Life", 40.0, 170.0),
    ("+#% to Fire Resistance", 10.0, 40.0),
    ("+#% to Cold Resistance", 10.0, 40.0),
    ("+#% to Lightning Resistance", 10.0, 40.0),
    ("+# to Strength", 8.0, 33.0),
    ("+# to Dexterity", 8.0, 33.0),
    ("+# to Intelligence", 8.0, 33.0),
    ("#% increased Rarity of Items found", 6.0, 20.0),
    ("+# to Accuracy Rating", 40.0, 200.0),
    ("#% increased Mana Regeneration Rate", 10.0, 30.0),
];

/// Small deterministic PRNG (xorshift64*), enough for demo data.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }
    fn chance(&mut self, p: f64) -> bool {
        self.f64() < p
    }
}

fn fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

pub struct DemoMarket {
    pool: Vec<Listing>,
    rates: Rates,
    latency: Duration,
}

/// (template, item value, range, weight)
type DemoStat = (String, f64, Option<(f64, f64)>, f32);

impl DemoMarket {
    /// Builds a deterministic pool of fake listings around `item`.
    pub fn for_item(item: &ItemData) -> Self {
        let seed_text = format!(
            "{}|{}|{}",
            item.display_name(),
            item.base_type.as_deref().unwrap_or(""),
            item.mods.len()
        );
        let mut rng = Rng::new(fnv1a(&seed_text));
        let rates = Rates::DEMO;

        let stats: Vec<DemoStat> = item
            .mods
            .iter()
            .filter(|m| !matches!(m.kind, ModKind::Rune | ModKind::Enchant))
            .flat_map(|m| {
                m.lines.iter().filter_map(move |l| {
                    Some((
                        l.template.clone(),
                        l.primary_value()?,
                        l.primary_range(),
                        stat_weight(&l.template, m.kind),
                    ))
                })
            })
            .collect();

        let base = item.base_type.clone().unwrap_or_else(|| "Unknown Base".into());
        // Per-item market level (deterministic): most items are cheap, some are worth
        // several divines — so every currency shows up across the bundled examples.
        let level = rng.f64().powf(1.6);
        let market_ex = 3.0 * (level * (1200.0f64 / 3.0).ln()).exp();
        let n = 180;
        let mut pool = Vec::with_capacity(n);
        for i in 0..n {
            let same_base = rng.chance(0.72);
            let mut listing_stats = Vec::new();
            let mut value_ex: f64 = market_ex;
            for (template, v, range, w) in &stats {
                let p = 0.45 + 0.35 * f64::from(*w);
                if !rng.chance(p) {
                    continue;
                }
                let (lo, hi) = range.unwrap_or((v * 0.6, v * 1.2));
                let span = (hi - lo).max(v.abs() * 0.1);
                let value = rng.range(lo - span * 0.15, hi + span * 0.1).max(0.0);
                let q = ((value - lo) / span).clamp(0.0, 1.2);
                // Multiplicative (synergy-like) value model, deliberately not additive.
                value_ex *= 1.0 + f64::from(*w) * (0.4 + 1.4 * q);
                let ends = template
                    .contains("# to #")
                    .then(|| ((value * 0.7).round(), (value * 1.3).round()));
                listing_stats.push(ListingStat {
                    template: template.clone(),
                    value: ends.map_or((value * 10.0).round() / 10.0, |(a, b)| (a + b) / 2.0),
                    tier: None,
                    range: None,
                    ends,
                });
            }
            for _ in 0..(rng.next_u64() % 3) {
                let (t, lo, hi) = EXTRA_POOL[(rng.next_u64() as usize) % EXTRA_POOL.len()];
                if listing_stats.iter().any(|s| s.template == t) {
                    continue;
                }
                let value = rng.range(lo, hi).round();
                value_ex *= 1.0 + 0.15 * (value - lo) / (hi - lo);
                listing_stats.push(ListingStat {
                    template: t.into(),
                    value,
                    tier: None,
                    range: None,
                    ends: None,
                });
            }
            if !same_base {
                value_ex *= 0.8;
            }
            // Asking-price noise, price fixers and overpriced outliers.
            let roll = rng.f64();
            value_ex *= if roll < 0.06 {
                rng.range(0.08, 0.3)
            } else if roll < 0.11 {
                rng.range(2.0, 4.0)
            } else {
                rng.range(0.7, 1.4)
            };
            let price = demo_price(&mut rng, &rates, value_ex);
            let seller_id = if rng.chance(0.15) { i % 7 } else { 100 + i };
            pool.push(Listing {
                id: format!("demo-{i}"),
                seller: demo_account(seller_id),
                price,
                indexed_hours_ago: (-(1.0 - rng.f64()).ln() * 60.0) as f32,
                online: rng.chance(0.7),
                base_type: if same_base {
                    base.clone()
                } else {
                    format!("{} (other base)", item.item_class.as_deref().unwrap_or("Item"))
                },
                item_level: item
                    .item_level
                    .map(|l| (l as f64 + rng.range(-6.0, 4.0)).clamp(1.0, 86.0) as u32),
                // Derived from the index: the random sequence (and every demo price) stays as it was.
                quality: if i % 3 == 0 { 20 } else { 0 },
                frame_type: None,
                stats: listing_stats,
            });
        }
        pool.sort_by(|a, b| rates.to_exalted(a.price).total_cmp(&rates.to_exalted(b.price)));
        Self {
            pool,
            rates,
            latency: Duration::from_millis(350),
        }
    }

    pub fn with_latency(mut self, latency: Duration) -> Self {
        self.latency = latency;
        self
    }
}

impl MarketSource for DemoMarket {
    fn name(&self) -> &str {
        "Demo"
    }

    fn is_demo(&self) -> bool {
        true
    }

    /// Mirrors the live source's pacing (listings first, price a moment later).
    fn step_pause(&self) -> Duration {
        self.latency * 2
    }

    fn rates(&self) -> Result<Rates, MarketError> {
        Ok(self.rates)
    }

    fn search(&self, q: &SearchQuery, cancel: &std::sync::atomic::AtomicBool) -> Result<SearchResponse, MarketError> {
        if !self.latency.is_zero() {
            std::thread::sleep(self.latency);
        }
        let max_hours = q.max_age_days as f32 * 24.0;
        let matched: Vec<&Listing> = self
            .pool
            .iter()
            .filter(|l| {
                if let Some(base) = &q.base_type
                    && &l.base_type != base
                {
                    return false;
                }
                if let (Some(min), Some(lvl)) = (q.item_level_min, l.item_level)
                    && lvl < min
                {
                    return false;
                }
                if l.indexed_hours_ago > max_hours {
                    return false;
                }
                if matches!(q.status, crate::filters::ListingStatus::Online) && !l.online {
                    return false;
                }
                q.stats_match(l)
            })
            .collect();
        // Like the live source: the first ten now, the rest on request.
        let ids: Vec<String> = matched.iter().take(q.limit).map(|l| l.id.clone()).collect();
        let (listings, more) = self.fetch_more(
            q,
            &MoreListings {
                query_id: String::new(),
                ids,
            },
            cancel,
        )?;
        Ok(SearchResponse {
            total: matched.len(),
            listings,
            web_url: None,
            more,
        })
    }

    fn fetch_more(
        &self,
        _q: &SearchQuery,
        more: &MoreListings,
        _cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<(Vec<Listing>, Option<MoreListings>), MarketError> {
        let n = more.ids.len().min(10);
        let listings = more.ids[..n]
            .iter()
            .filter_map(|id| self.pool.iter().find(|l| &l.id == id).cloned())
            .collect();
        let rest = (more.ids.len() > n).then(|| MoreListings {
            query_id: more.query_id.clone(),
            ids: more.ids[n..].to_vec(),
        });
        Ok((listings, rest))
    }
}

/// Deterministic, plausible trade account name (`name#1234`) for a demo seller id.
pub fn demo_account(id: usize) -> String {
    const HEAD: [&str; 16] = [
        "kar", "vel", "mor", "thy", "zen", "rak", "sol", "dra", "ith", "lun", "vex", "nor", "gal", "sha", "ory", "bel",
    ];
    const TAIL: [&str; 12] = ["", "x", "on", "ia", "us", "en", "ar", "is", "oth", "wyn", "ek", "ra"];
    let mut h = (id as u64 ^ 0x9e37_79b9_7f4a_7c15).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 31;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 29;
    let part = |shift: u32, n: usize| ((h >> shift) as usize) % n;
    let mut name = format!("{}{}{}", HEAD[part(0, 16)], HEAD[part(4, 16)], TAIL[part(8, 12)]);
    match part(12, 4) {
        0 => name = capitalise(&name),
        1 => name.push_str(&format!("{}", part(16, 90) + 10)),
        2 => name = format!("{}_{}", capitalise(&name), capitalise(TAIL[part(20, 11) + 1])),
        _ => {}
    }
    format!("{name}#{:04}", part(32, 10_000))
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// How a demo seller prices an item worth `value_ex`: expensive items mostly in
/// divines, cheap ones sometimes in basic orbs, a few in chaos / annulment / vaal —
/// like the mixed currencies seen on the real trade site.
fn demo_price(rng: &mut Rng, rates: &Rates, value_ex: f64) -> Price {
    let div = rates.rate(Currency::Divine);
    let div_share = ((value_ex / div - 0.4) / 0.8).clamp(0.0, 0.9);
    let currency = if rng.chance(div_share) {
        Currency::Divine
    } else if value_ex < 3.0 && rng.chance(0.5) {
        [
            Currency::Transmutation,
            Currency::Augmentation,
            Currency::Alchemy,
            Currency::Regal,
        ][(rng.next_u64() % 4) as usize]
    } else if rng.chance(0.12) {
        Currency::Chaos
    } else if value_ex >= 9.0 && rng.chance(0.06) {
        Currency::Annulment
    } else if value_ex >= 2.0 && rng.chance(0.04) {
        Currency::Vaal
    } else {
        Currency::Exalted
    };
    let raw = value_ex / rates.rate(currency);
    let amount = if currency == Currency::Divine {
        (raw * 10.0).round() / 10.0
    } else {
        raw.round().max(1.0)
    };
    Price { amount, currency }
}

#[cfg(test)]
mod tests {
    use super::demo_account;

    #[test]
    fn demo_accounts_look_real_and_are_stable() {
        let a = demo_account(7);
        assert_eq!(a, demo_account(7));
        let (name, tag) = a.split_once('#').unwrap();
        assert!(
            name.len() >= 6 && tag.len() == 4 && tag.chars().all(|c| c.is_ascii_digit()),
            "{a}"
        );
        let names: std::collections::HashSet<_> = (0..200).map(demo_account).collect();
        assert_eq!(names.len(), 200);
    }
}
