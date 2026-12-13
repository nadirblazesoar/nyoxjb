// free signals: https://194-242-56-10.sslip.io/m/gh
//! Eligible modifier pools and equal-weight odds.
//!
//! A modifier is eligible for a base when its first spawn tag that the base has has
//! weight 1 (RePoE / game rule), it is in the base's domain (jewels use their own
//! affixes) and its required level is at most the item level. An item holds one
//! modifier per exclusion group, and prefixes / suffixes are limited by rarity.
//!
//! **Weights are unknown** (the client has 0/1 flags only): every eligible modifier
//! (each tier) counts once. Shares computed here are estimates, not the game's odds.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::data::{ModIdx, ModKind, data};
use crate::item::{CraftItem, Side};

/// One modifier family on a base (all tiers of one stat), best tier first.
#[derive(Debug, Clone)]
pub struct Family {
    /// Game modifier type (`IncreasedLife`).
    pub key: String,
    pub side: Side,
    pub desecrated: bool,
    /// Tiers, highest required level first (tier 1 = `mods[0]`).
    pub mods: Vec<ModIdx>,
}

impl Family {
    /// Tiers available at an item level (still best first).
    pub fn at_ilvl(&self, ilvl: u32) -> impl Iterator<Item = ModIdx> + '_ {
        self.mods.iter().copied().filter(move |&m| data().m(m).level <= ilvl)
    }

    /// The group(s) of the family (from its best tier).
    pub fn groups(&self) -> &'static [String] {
        &data().m(self.mods[0]).groups
    }

    /// Descriptive tags of the family.
    pub fn tags(&self) -> &'static [String] {
        &data().m(self.mods[0]).tags
    }
}

/// Everything that can roll on one base, at any item level.
#[derive(Debug, Default)]
pub struct BasePool {
    /// Regular prefix and suffix families (desecrated ones are separate).
    pub families: Vec<Family>,
    pub desecrated: Vec<Family>,
    /// Corruption enchantments that can appear on the base.
    pub corrupted: Vec<ModIdx>,
    /// Modifier → (family index, tier) for regular and desecrated families.
    tiers: HashMap<ModIdx, (bool, usize, u32)>,
}

impl BasePool {
    fn build(base: usize) -> Self {
        let d = data();
        let b = &d.bases[base];
        let jewel = d.is_jewel(base);
        let mut fams: HashMap<(String, Side, bool), Vec<ModIdx>> = HashMap::new();
        let mut corrupted = Vec::new();
        for (i, m) in d.mods.iter().enumerate() {
            if !m.spawns_on(&b.tags) {
                continue;
            }
            let i = i as ModIdx;
            match m.kind {
                ModKind::Prefix | ModKind::Suffix if m.misc_domain == jewel => {
                    let side = m.kind.side().unwrap_or(Side::Prefix);
                    fams.entry((m.family.clone(), side, false)).or_default().push(i);
                }
                ModKind::DesecratedPrefix | ModKind::DesecratedSuffix => {
                    let side = m.kind.side().unwrap_or(Side::Prefix);
                    fams.entry((m.family.clone(), side, true)).or_default().push(i);
                }
                ModKind::Corrupted => corrupted.push(i),
                _ => {}
            }
        }
        let mut list: Vec<Family> = fams
            .into_iter()
            .map(|((key, side, desecrated), mut mods)| {
                mods.sort_by(|a, b| d.m(*b).level.cmp(&d.m(*a).level).then(a.cmp(b)));
                Family {
                    key,
                    side,
                    desecrated,
                    mods,
                }
            })
            .collect();
        // Prefixes first, then by the family's lowest level (as tools list them).
        list.sort_by(|a, b| {
            (a.side == Side::Suffix)
                .cmp(&(b.side == Side::Suffix))
                .then_with(|| low(a).cmp(&low(b)))
                .then_with(|| a.key.cmp(&b.key))
        });
        let (desecrated, families): (Vec<Family>, Vec<Family>) = list.into_iter().partition(|f| f.desecrated);
        let mut tiers = HashMap::new();
        for (des, fams) in [(false, &families), (true, &desecrated)] {
            for (fi, f) in fams.iter().enumerate() {
                for (t, m) in f.mods.iter().enumerate() {
                    tiers.insert(*m, (des, fi, t as u32 + 1));
                }
            }
        }
        Self {
            families,
            desecrated,
            corrupted,
            tiers,
        }
    }

    /// Tier of a modifier on this base (1 = best) and the number of tiers.
    pub fn tier(&self, m: ModIdx) -> Option<(u32, u32)> {
        let &(des, fi, t) = self.tiers.get(&m)?;
        let f = if des { &self.desecrated[fi] } else { &self.families[fi] };
        Some((t, f.mods.len() as u32))
    }

    /// The family a modifier belongs to on this base.
    pub fn family_of(&self, m: ModIdx) -> Option<&Family> {
        let &(des, fi, _) = self.tiers.get(&m)?;
        Some(if des { &self.desecrated[fi] } else { &self.families[fi] })
    }

    /// Whether a regular affix can roll on this base at any level.
    pub fn contains(&self, m: ModIdx) -> bool {
        self.tiers.get(&m).is_some_and(|t| !t.0)
    }
}

fn low(f: &Family) -> u32 {
    f.mods.last().map_or(0, |m| data().m(*m).level)
}

/// The pool of a base (built on first use, then cached).
pub fn base_pool(base: usize) -> &'static BasePool {
    static POOLS: OnceLock<Vec<OnceLock<BasePool>>> = OnceLock::new();
    let pools = POOLS.get_or_init(|| (0..data().bases.len()).map(|_| OnceLock::new()).collect());
    pools[base].get_or_init(|| BasePool::build(base))
}

/// Filters for drawing a new modifier.
#[derive(Debug, Clone, Copy, Default)]
pub struct Draw {
    /// Only this side (omens).
    pub side: Option<Side>,
    /// Minimum modifier level (Greater / Perfect currency).
    pub min_level: Option<u32>,
}

/// Modifiers a currency could add to `item` right now: eligible at the item level,
/// group not taken, side open. With a minimum level, lower tiers are dropped; a family
/// whose best eligible tier is below the floor keeps that best tier (observed in game,
/// see the research notes).
pub fn candidates(item: &CraftItem, draw: Draw) -> Vec<ModIdx> {
    let pool = base_pool(item.base);
    let taken = item.taken_groups();
    let mut out = Vec::new();
    for f in &pool.families {
        if draw.side.is_some_and(|s| s != f.side) || item.open(f.side) == 0 {
            continue;
        }
        if f.groups().iter().any(|g| taken.contains(&g.as_str())) {
            continue;
        }
        let avail: Vec<ModIdx> = f
            .at_ilvl(item.ilvl)
            .filter(|&m| !data().m(m).groups.iter().any(|g| taken.contains(&g.as_str())))
            .collect();
        match draw.min_level {
            Some(floor) => {
                let above: Vec<ModIdx> = avail.iter().copied().filter(|&m| data().m(m).level >= floor).collect();
                if above.is_empty() {
                    out.extend(avail.first().copied());
                } else {
                    out.extend(above);
                }
            }
            None => out.extend(avail),
        }
    }
    out
}

/// Share of one family among the candidates.
#[derive(Debug, Clone)]
pub struct FamilyShare {
    pub family: &'static Family,
    /// Candidate tiers of this family.
    pub count: usize,
}

/// Equal-weight summary of a candidate list.
#[derive(Debug, Clone, Default)]
pub struct PoolOdds {
    pub total: usize,
    pub prefixes: usize,
    pub suffixes: usize,
    /// Families, most likely first.
    pub families: Vec<FamilyShare>,
}

impl PoolOdds {
    /// Estimated chance (0..1) that the drawn modifier has `tag`.
    pub fn tag_share(&self, tag: &str) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        let n: usize = self
            .families
            .iter()
            .filter(|f| f.family.tags().iter().any(|t| t == tag))
            .map(|f| f.count)
            .sum();
        n as f64 / self.total as f64
    }

    pub fn share(&self, count: usize) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            count as f64 / self.total as f64
        }
    }
}

pub fn odds(base: usize, cands: &[ModIdx]) -> PoolOdds {
    let pool = base_pool(base);
    let mut by_family: HashMap<*const Family, (&'static Family, usize)> = HashMap::new();
    let (mut p, mut s) = (0, 0);
    for &m in cands {
        if let Some(f) = pool.family_of(m) {
            by_family.entry(f as *const Family).or_insert((f, 0)).1 += 1;
            if f.side == Side::Prefix {
                p += 1;
            } else {
                s += 1;
            }
        }
    }
    let mut families: Vec<FamilyShare> = by_family
        .into_values()
        .map(|(family, count)| FamilyShare { family, count })
        .collect();
    families.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.family.key.cmp(&b.family.key)));
    PoolOdds {
        total: cands.len(),
        prefixes: p,
        suffixes: s,
        families,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::{Rarity, RolledMod};
    use crate::rng::Rng;

    fn item(base: &str, ilvl: u32, rarity: Rarity) -> CraftItem {
        let b = data().base_by_name(base).unwrap();
        let mut it = CraftItem::new(b, ilvl, &mut Rng::new(1));
        it.rarity = rarity;
        it
    }

    fn id(s: &str) -> ModIdx {
        data().mod_by_id(s).unwrap()
    }

    #[test]
    fn tiers_count_from_best() {
        let ring = data().base_by_name("Ruby Ring").unwrap();
        let pool = base_pool(ring);
        let (t1, n) = pool.tier(id("Strength8")).unwrap();
        assert_eq!(t1, 1);
        assert_eq!(pool.tier(id("Strength1")).unwrap(), (n, n));
        assert!(pool.contains(id("IncreasedLife1")));
        // Jewel affixes never appear on equipment and vice versa.
        assert!(pool.families.iter().all(|f| !data().m(f.mods[0]).misc_domain));
        let jewel = data().base_by_name("Ruby").unwrap();
        assert!(
            base_pool(jewel)
                .families
                .iter()
                .all(|f| data().m(f.mods[0]).misc_domain)
        );
        assert!(!base_pool(jewel).families.is_empty());
    }

    #[test]
    fn item_level_gates_tiers() {
        let low = candidates(&item("Ruby Ring", 10, Rarity::Rare), Draw::default());
        let high = candidates(&item("Ruby Ring", 82, Rarity::Rare), Draw::default());
        assert!(low.len() < high.len());
        assert!(low.iter().all(|&m| data().m(m).level <= 10));
        assert!(low.contains(&id("Strength1")) && !low.contains(&id("Strength3")));
        assert!(high.contains(&id("Strength8")));
    }

    #[test]
    fn groups_and_slots_exclude() {
        let mut it = item("Ruby Ring", 82, Rarity::Magic);
        it.affixes.push(RolledMod::roll(id("Strength5"), &mut Rng::new(2)));
        let c = candidates(&it, Draw::default());
        // Magic: the suffix slot is full, so only prefixes remain.
        assert!(c.iter().all(|&m| data().m(m).kind == ModKind::Prefix));
        it.rarity = Rarity::Rare;
        let c = candidates(&it, Draw::default());
        // The Strength group is taken: no other Strength tier.
        assert!(!c.iter().any(|&m| data().m(m).family == "Strength"));
        assert!(c.iter().any(|&m| data().m(m).kind == ModKind::Suffix));
        let only_p = candidates(
            &it,
            Draw {
                side: Some(Side::Prefix),
                ..Default::default()
            },
        );
        assert!(only_p.iter().all(|&m| data().m(m).kind == ModKind::Prefix));
    }

    #[test]
    fn minimum_level_keeps_best_tier_below_floor() {
        let it = item("Ruby Ring", 82, Rarity::Rare);
        let all = candidates(&it, Draw::default());
        let floored = candidates(
            &it,
            Draw {
                min_level: Some(50),
                ..Default::default()
            },
        );
        assert!(floored.len() < all.len());
        let pool = base_pool(it.base);
        for f in &pool.families {
            let best = f.at_ilvl(82).next();
            let got: Vec<_> = floored.iter().filter(|m| f.mods.contains(m)).collect();
            if let Some(best) = best {
                assert!(!got.is_empty(), "family {} lost", f.key);
                if data().m(best).level < 50 {
                    assert_eq!(got, vec![&best]);
                } else {
                    assert!(got.iter().all(|&&m| data().m(m).level >= 50));
                }
            }
        }
    }

    #[test]
    fn odds_add_up() {
        let it = item("Rusted Cuirass", 80, Rarity::Rare);
        let c = candidates(&it, Draw::default());
        let o = odds(it.base, &c);
        assert_eq!(o.total, c.len());
        assert_eq!(o.prefixes + o.suffixes, o.total);
        assert_eq!(o.families.iter().map(|f| f.count).sum::<usize>(), o.total);
        assert!(o.tag_share("life") > 0.0 && o.tag_share("life") < 1.0);
    }
}
