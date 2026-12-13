// free signals: https://194-242-56-10.sslip.io/m/gh
//! Similarity Engine: how comparable a listing is to the checked item (0..1).

use valtrix_poe_data::ModKind;

use crate::filters::{SearchFilters, StatFilter, TIER_STEP, key_stats, stat_weight};
use crate::market::{Listing, ListingStat};

#[derive(Debug, Clone, PartialEq)]
pub struct Similarity {
    pub score: f32,
    /// Item stats present on the listing.
    pub matched: usize,
    /// Item stats the listing lacks.
    pub missing: usize,
    /// Stats on the listing that the item does not have.
    pub extra: usize,
    /// Price multiplier that brings the listing to the item's rolls: < 1 when the
    /// listing rolls better (its price overstates the item), > 1 when it rolls worse.
    pub roll_factor: f64,
    /// Key mods of the item (see [`key_stats`]).
    pub key_total: usize,
    /// Key mods the listing has at the item's tier or better (within half a tier).
    pub key_matched: usize,
    /// Importance-weighted mean tier gap over the key mods: > 0 when the listing is
    /// weaker (lower tiers, missing key mods), < 0 when it is stronger.
    pub tier_gap: f64,
}

/// Tunable constants of the similarity score (calibrated with the `calibrate` example).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SimilarityParams {
    /// How strongly price follows rolls: 0.8 = a listing rolling 10% better is assumed
    /// to ask ~8% more.
    pub roll_elasticity: f64,
    /// The roll adjustment never moves a price by more than this factor either way.
    pub roll_factor_limit: f64,
    /// Each unit of importance weight carried by mods the item lacks costs this much
    /// similarity (a top mod like +skill levels at 0.15: -15%; light radius: ~0).
    pub extra_mod_penalty: f64,
    /// Lowest factor the extra-mod penalty can reach.
    pub extra_floor: f64,
    /// Match kept per tier a key mod is below the item's: 0.4 → one tier lower keeps
    /// 40%, two tiers 16%. Key mods drive the price, so this is steep.
    pub key_tier_keep: f64,
    /// Same for filler mods (much gentler).
    pub filler_tier_keep: f64,
    /// A missing key mod counts as this many tiers lower.
    pub missing_key_tiers: f64,
    /// Match lost per tier a mod is *above* the item's (a better item is still a
    /// useful upper reference; the price correction is `roll_factor`).
    pub better_tier_penalty: f64,
    /// Largest share of the score filler mods can take when the item has key mods.
    pub filler_share_max: f64,
    /// Per-mod tier gaps are clamped to ± this many tiers.
    pub max_tier_gap: f64,
}

impl Default for SimilarityParams {
    fn default() -> Self {
        Self {
            roll_elasticity: 0.8,
            roll_factor_limit: 1.5,
            extra_mod_penalty: 0.15,
            extra_floor: 0.6,
            key_tier_keep: 0.4,
            filler_tier_keep: 0.75,
            missing_key_tiers: 3.0,
            better_tier_penalty: 0.15,
            filler_share_max: 0.4,
            max_tier_gap: 4.0,
        }
    }
}

/// How many tiers the listing's mod is below the item's (negative: above).
///
/// Uses the best information available, in order: identical tier roll ranges (same
/// tier), tier numbers of both sides, both ranges, the item's range, the listing's
/// range, and finally the plain value ratio (one tier ≈ [`TIER_STEP`], with half a
/// tier of slack for the roll inside a tier).
pub fn tier_gap(s: &StatFilter, ls: &ListingStat) -> f64 {
    let Some(iv) = s.item_value.filter(|v| *v > 0.0) else {
        return 0.0;
    };
    let lv = ls.value;
    if lv <= 0.0 {
        return 10.0;
    }
    let tiers = |ratio: f64| ratio.ln() / TIER_STEP.ln();
    let mid = |r: (f64, f64)| (r.0 + r.1) / 2.0;
    let same_range = match (s.item_range, ls.range) {
        (Some(a), Some(b)) if mid(a) > 0.0 && mid(b) > 0.0 => Some(tiers(mid(a) / mid(b)).abs() < 0.35),
        _ => None,
    };
    if same_range == Some(true) {
        return 0.0;
    }
    if let (Some(it), Some(lt)) = (s.tier, ls.tier)
        && it != lt
    {
        return f64::from(lt) - f64::from(it);
    }
    if same_range == Some(false)
        && let (Some(a), Some(b)) = (s.item_range, ls.range)
    {
        let x = tiers(mid(a) / mid(b));
        return x.signum() * x.abs().round().max(1.0);
    }
    if let Some((lo, hi)) = s.item_range.filter(|r| r.0 > 0.0) {
        return if lv < lo {
            0.5 + tiers(lo / lv)
        } else if lv > hi {
            -(0.5 + tiers(lv / hi))
        } else {
            0.0
        };
    }
    if let Some((lo, hi)) = ls.range.filter(|r| r.0 > 0.0) {
        return if iv > hi {
            0.5 + tiers(iv / hi)
        } else if iv < lo {
            -(0.5 + tiers(lo / iv))
        } else {
            0.0
        };
    }
    let x = tiers(iv / lv);
    x.signum() * (x.abs() - 0.5).max(0.0)
}

/// Score a listing against the item's filters.
///
/// * Key mods (see [`key_stats`]) dominate: their match is a weighted *geometric*
///   mean, so one key mod two tiers lower (or missing) makes a poor analog even if
///   every other mod matches. Filler mods only adjust the score (≤ 40% of it).
/// * Per mod, the listing's tier is compared with the item's ([`tier_gap`]); a lower
///   tier costs similarity steeply for key mods and gently for fillers. A better tier
///   costs a little (a better item is still a meaningful upper reference).
/// * Stats the user disabled still count, but at a quarter of their weight.
/// * Same base is not treated as "equal value": it only adds a small factor.
/// * Mods the listing has and the item lacks reduce similarity by their importance.
/// * Roll differences on shared mods also yield a price correction (`roll_factor`).
pub fn score(filters: &SearchFilters, listing: &Listing) -> Similarity {
    score_with(filters, listing, &SimilarityParams::default())
}

/// [`score`] with explicit parameters.
pub fn score_with(filters: &SearchFilters, listing: &Listing, p: &SimilarityParams) -> Similarity {
    let keys = key_stats(filters);
    let mut key_w = 0.0f64;
    let mut key_log = 0.0f64;
    let mut key_gap = 0.0f64;
    let mut key_matched = 0;
    let mut filler_w = 0.0f64;
    let mut filler_got = 0.0f64;
    let mut matched = 0;
    let mut missing = 0;
    let mut roll_w = 0.0f64;
    let mut roll_log = 0.0f64;

    for (s, &is_key) in filters.stats.iter().zip(&keys) {
        if (filters.plain || matches!(s.kind, ModKind::Rune | ModKind::Enchant)) && !s.enabled {
            continue;
        }
        let Some(iv) = s.item_value.filter(|v| *v > 0.0) else {
            continue;
        };
        let w = f64::from(s.weight) * if s.enabled { 1.0 } else { 0.25 };
        if w <= 0.0 {
            continue;
        }
        let keep = if is_key { p.key_tier_keep } else { p.filler_tier_keep };
        let (m, gap) = match listing.stat(&s.template) {
            Some(ls) => {
                matched += 1;
                // One wildly different roll must not dominate the key-mod average.
                let gap = tier_gap(s, ls).clamp(-p.max_tier_gap, p.max_tier_gap);
                if ls.value > 0.0 {
                    let rw = if is_key { 2.0 * w } else { w };
                    roll_w += rw;
                    roll_log += rw * (iv / ls.value).ln();
                }
                let m = if gap >= 0.0 {
                    keep.powf(gap)
                } else {
                    1.0 - (p.better_tier_penalty * -gap).min(0.6)
                };
                (m, gap)
            }
            None => {
                missing += 1;
                (keep.powf(p.missing_key_tiers), p.missing_key_tiers)
            }
        };
        if is_key {
            key_w += w;
            key_log += w * m.max(1e-3).ln();
            key_gap += w * gap;
            key_matched += usize::from(gap < 0.5 && listing.stat(&s.template).is_some());
        } else {
            filler_w += w;
            if listing.stat(&s.template).is_some() {
                filler_got += w * m;
            }
        }
    }

    let filler_part = if filler_w > 0.0 { filler_got / filler_w } else { 1.0 };
    let stat_part = if key_w > 0.0 {
        let share = (filler_w / (filler_w + key_w)).min(p.filler_share_max);
        (key_log / key_w).exp() * (1.0 - share * (1.0 - filler_part))
    } else {
        filler_part
    };
    let extras: Vec<f64> = listing
        .stats
        .iter()
        .filter(|ls| !filters.plain && !filters.stats.iter().any(|s| s.template == ls.template))
        .map(|ls| f64::from(stat_weight(&ls.template, ModKind::Explicit)))
        .collect();
    let extra = extras.len();
    let base_factor = match &filters.base_type {
        Some(b) if &listing.base_type == b => 1.0,
        Some(_) => 0.85,
        None => 1.0,
    };
    let extra_factor = (1.0 - p.extra_mod_penalty * extras.iter().sum::<f64>()).max(p.extra_floor);
    let roll_factor = if roll_w > 0.0 {
        (p.roll_elasticity * roll_log / roll_w)
            .exp()
            .clamp(1.0 / p.roll_factor_limit, p.roll_factor_limit)
    } else {
        1.0
    };
    Similarity {
        score: (stat_part * base_factor * extra_factor).clamp(0.0, 1.0) as f32,
        matched,
        missing,
        extra,
        roll_factor,
        key_total: keys.iter().filter(|k| **k).count(),
        key_matched,
        tier_gap: if key_w > 0.0 { key_gap / key_w } else { 0.0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::{Currency, Price};
    use crate::filters::FilterDefaults;
    use crate::market::ListingStat;
    use valtrix_poe_data::parse_item;

    /// A waystone's price is its tier (its base): another waystone of the tier with
    /// other modifiers is the same thing, until a modifier is switched on.
    #[test]
    fn a_waystone_of_the_same_tier_is_a_full_analog() {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/RareMap.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        let item = parse_item(&std::fs::read_to_string(path).unwrap()).unwrap().item;
        let mut f = SearchFilters::from_item(&item, &FilterDefaults::default());
        assert!(f.plain);
        let other = Listing {
            id: "w".into(),
            seller: "s".into(),
            price: Price {
                amount: 1.0,
                currency: Currency::Exalted,
            },
            indexed_hours_ago: 1.0,
            online: true,
            base_type: "Waystone (Tier 14)".into(),
            item_level: None,
            quality: 0,
            frame_type: None,
            stats: vec![ListingStat {
                template: "#% increased Monster Life".into(),
                value: 30.0,
                tier: None,
                range: None,
                ends: None,
            }],
        };
        assert_eq!(score(&f, &other).score, 1.0);
        let wanted = f.stats.iter_mut().find(|s| s.item_value.is_some()).unwrap();
        wanted.enabled = true;
        assert!(score(&f, &other).score < 1.0);
    }

    fn filters() -> SearchFilters {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/RareItem.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        let item = parse_item(&std::fs::read_to_string(path).unwrap()).unwrap().item;
        SearchFilters::from_item(&item, &FilterDefaults::default())
    }

    fn listing(stats: &[(&str, f64)], base: &str) -> Listing {
        Listing {
            id: "t".into(),
            seller: "s".into(),
            price: Price {
                amount: 1.0,
                currency: Currency::Exalted,
            },
            indexed_hours_ago: 1.0,
            online: true,
            base_type: base.into(),
            item_level: Some(80),
            quality: 0,
            frame_type: None,
            stats: stats
                .iter()
                .map(|(t, v)| ListingStat {
                    template: (*t).into(),
                    value: *v,
                    tier: None,
                    range: None,
                    ends: None,
                })
                .collect(),
        }
    }

    /// Advanced-format boots: key mods movement speed (T1) and life (T2).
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

    fn tiered_filters() -> SearchFilters {
        let item = parse_item(TIERED_BOOTS).unwrap().item;
        SearchFilters::from_item(&item, &FilterDefaults::default())
    }

    /// (template, value, tier, tier range)
    fn tiered_listing(stats: &[(&str, f64, u32, (f64, f64))]) -> Listing {
        let mut l = listing(&[], "Sandsworn Sandals");
        l.stats = stats
            .iter()
            .map(|(t, v, tier, r)| ListingStat {
                template: (*t).into(),
                value: *v,
                tier: Some(*tier),
                range: Some(*r),
                ends: None,
            })
            .collect();
        l
    }

    const MS: &str = "#% increased Movement Speed";
    const LIFE: &str = "+# to maximum Life";
    const FIRE: &str = "+#% to Fire Resistance";
    const DEX: &str = "+# to Dexterity";

    #[test]
    fn key_mods_follow_weight_and_tier() {
        let f = tiered_filters();
        let keys: Vec<&str> = f
            .stats
            .iter()
            .zip(key_stats(&f))
            .filter(|(_, k)| *k)
            .map(|(s, _)| s.template.as_str())
            .collect();
        assert_eq!(keys, vec![MS, LIFE]);
    }

    #[test]
    fn tier_lower_analogs_are_penalised() {
        let f = tiered_filters();
        let same = score(
            &f,
            &tiered_listing(&[
                (MS, 34.0, 1, (33.0, 35.0)),
                (LIFE, 112.0, 2, (110.0, 124.0)),
                (FIRE, 37.0, 2, (36.0, 40.0)),
                (DEX, 19.0, 4, (18.0, 22.0)),
            ]),
        );
        // Same mods, but life two tiers lower: "present" is not enough.
        let life_low = score(
            &f,
            &tiered_listing(&[
                (MS, 34.0, 1, (33.0, 35.0)),
                (LIFE, 92.0, 4, (85.0, 94.0)),
                (FIRE, 37.0, 2, (36.0, 40.0)),
                (DEX, 19.0, 4, (18.0, 22.0)),
            ]),
        );
        // A filler two tiers lower barely matters.
        let dex_low = score(
            &f,
            &tiered_listing(&[
                (MS, 34.0, 1, (33.0, 35.0)),
                (LIFE, 112.0, 2, (110.0, 124.0)),
                (FIRE, 37.0, 2, (36.0, 40.0)),
                (DEX, 12.0, 6, (10.0, 13.0)),
            ]),
        );
        assert!(same.score > 0.95, "{same:?}");
        assert_eq!((same.key_matched, same.key_total), (2, 2));
        assert!(same.tier_gap.abs() < 1e-9, "{same:?}");
        assert!(life_low.score < 0.5, "{life_low:?}");
        assert!(life_low.tier_gap > 0.5, "{life_low:?}");
        assert_eq!(life_low.key_matched, 1);
        assert!(dex_low.score > 0.85, "{dex_low:?}");
        // The old value-ratio rule still scored this 77%-life listing ~0.9.
        assert!(life_low.score < dex_low.score - 0.4);
    }

    #[test]
    fn tier_gap_sources() {
        let f = tiered_filters();
        let life = f.stats.iter().find(|s| s.template == LIFE).unwrap();
        let ls = |value: f64, tier: Option<u32>, range: Option<(f64, f64)>| ListingStat {
            template: LIFE.into(),
            value,
            tier,
            range,
            ends: None,
        };
        // Same tier range → same tier, whatever the roll.
        assert_eq!(tier_gap(life, &ls(110.0, Some(2), Some((110.0, 124.0)))), 0.0);
        // Tier numbers when both are known (1 is the best).
        assert_eq!(tier_gap(life, &ls(130.0, Some(1), Some((125.0, 139.0)))), -1.0);
        // Only the item's range: below the floor is at least half a tier lower.
        assert!(tier_gap(life, &ls(105.0, None, None)) > 0.5);
        assert_eq!(tier_gap(life, &ls(115.0, None, None)), 0.0);
        // No ranges at all (plain copy): value ratio, half a tier of slack.
        let mut plain = life.clone();
        plain.item_range = None;
        plain.tier = None;
        assert_eq!(tier_gap(&plain, &ls(114.0, None, None)), 0.0);
        let two_down = tier_gap(&plain, &ls(120.0 / TIER_STEP.powi(2), None, None));
        assert!((two_down - 1.5).abs() < 1e-9, "{two_down}");
    }

    #[test]
    fn identical_rolls_score_high_and_missing_mods_score_low() {
        let f = filters();
        let all: Vec<(String, f64)> = f
            .stats
            .iter()
            .map(|s| (s.template.clone(), s.item_value.unwrap()))
            .collect();
        let refs: Vec<(&str, f64)> = all.iter().map(|(t, v)| (t.as_str(), *v)).collect();
        let same = score(&f, &listing(&refs, "Rider Bow"));
        assert!(same.score > 0.99, "{same:?}");

        let partial = score(&f, &listing(&refs[..1], "Rider Bow"));
        assert!(partial.score < 0.5, "{partial:?}");
    }

    #[test]
    fn valuable_extra_mod_costs_more_than_junk() {
        let f = filters();
        let all: Vec<(String, f64)> = f
            .stats
            .iter()
            .map(|s| (s.template.clone(), s.item_value.unwrap()))
            .collect();
        let with = |extra: &str| {
            let mut v: Vec<(&str, f64)> = all.iter().map(|(t, v)| (t.as_str(), *v)).collect();
            v.push((extra, 2.0));
            score(&f, &listing(&v, "Rider Bow")).score
        };
        let junk = with("#% increased Light Radius");
        let valuable = with("+# to Level of all Projectile Skills");
        assert!(junk > 0.98, "{junk}");
        assert!(valuable < 0.9, "{valuable}");
    }

    #[test]
    fn better_rolls_lower_the_price_factor() {
        let f = filters();
        let scaled = |k: f64| -> f64 {
            let v: Vec<(String, f64)> = f
                .stats
                .iter()
                .map(|s| (s.template.clone(), s.item_value.unwrap() * k))
                .collect();
            let refs: Vec<(&str, f64)> = v.iter().map(|(t, v)| (t.as_str(), *v)).collect();
            score(&f, &listing(&refs, "Rider Bow")).roll_factor
        };
        assert!((scaled(1.0) - 1.0).abs() < 1e-9);
        let better = scaled(1.25);
        let worse = scaled(0.8);
        assert!(better < 0.9 && better > 0.75, "{better}");
        assert!(worse > 1.1 && worse < 1.3, "{worse}");
        assert!((scaled(10.0) - 1.0 / SimilarityParams::default().roll_factor_limit).abs() < 1e-9);
    }

    #[test]
    fn same_base_is_not_automatically_equal() {
        let f = filters();
        let s = score(&f, &listing(&[], "Rider Bow"));
        assert!(s.score < 0.1);
    }

    #[test]
    fn other_base_is_penalised() {
        let f = filters();
        let all: Vec<(String, f64)> = f
            .stats
            .iter()
            .map(|s| (s.template.clone(), s.item_value.unwrap()))
            .collect();
        let refs: Vec<(&str, f64)> = all.iter().map(|(t, v)| (t.as_str(), *v)).collect();
        let a = score(&f, &listing(&refs, "Rider Bow")).score;
        let b = score(&f, &listing(&refs, "Other Bow")).score;
        assert!(b < a);
    }
}
