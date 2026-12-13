// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Planning a craft: the wanted modifiers and what a currency is likely to do.
//!
//! Outcomes are sampled with a generator of their own, so they never tell what the
//! session's next use will give. Like all odds here they assume equal weights.

use crate::craft::{Action, Blocked, Event, apply, check};
use crate::data::ModIdx;
use crate::item::{CraftItem, RolledMod, Side};
use crate::pool::{Draw, Family, base_pool, candidates};
use crate::rng::Rng;
use crate::sim::Simulator;
use crate::stats::ItemStats;

/// A wanted modifier: a family and the worst tier that still counts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Goal {
    /// [`Family::key`].
    pub family: String,
    pub side: Side,
    /// 1 = only the best tier.
    pub max_tier: u32,
}

impl Goal {
    pub fn family(&self, base: usize) -> Option<&'static Family> {
        base_pool(base)
            .families
            .iter()
            .find(|f| f.key == self.family && f.side == self.side)
    }

    /// Whether this modifier on this base is the wanted one.
    pub fn met_by(&self, base: usize, m: &RolledMod) -> bool {
        let pool = base_pool(base);
        m.id.is_some_and(|id| {
            pool.family_of(id)
                .is_some_and(|f| f.key == self.family && f.side == self.side)
                && pool.tier(id).is_some_and(|(t, _)| t <= self.max_tier)
        })
    }

    pub fn met(&self, item: &CraftItem) -> bool {
        item.affixes.iter().any(|m| self.met_by(item.base, m))
    }
}

pub fn goals_met(item: &CraftItem, goals: &[Goal]) -> usize {
    goals.iter().filter(|g| g.met(item)).count()
}

/// What using a currency once could lead to.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Outlook {
    /// Lowest, average and highest [`ItemStats::score`]; `None` when the item has none.
    pub score: Option<[f64; 3]>,
    /// Chance (0..1) that the score goes up.
    pub better: f64,
    /// Chance that more wanted modifiers are on the item.
    pub goal_up: f64,
    /// Chance that fewer are.
    pub goal_down: f64,
}

pub fn outlook(
    item: &CraftItem,
    action: Action,
    omens: &[usize],
    goals: &[Goal],
    samples: u32,
) -> Result<Outlook, Blocked> {
    check(item, action, omens)?;
    let mut rng = Rng::new(0x0D1C_E5EE_D000_0001);
    let now = ItemStats::of(item);
    let met = goals_met(item, goals);
    let (mut lo, mut sum, mut hi) = (f64::INFINITY, 0.0, 0.0f64);
    let (mut better, mut up, mut down, mut n) = (0u32, 0u32, 0u32, 0u32);
    for _ in 0..samples.max(1) {
        let out = apply(item, action, omens, &mut rng)?.item;
        let v = ItemStats::of(&out).score();
        lo = lo.min(v);
        hi = hi.max(v);
        sum += v;
        better += u32::from(v > now.score() + 1e-6);
        let m = goals_met(&out, goals);
        up += u32::from(m > met);
        down += u32::from(m < met);
        n += 1;
    }
    let share = |k: u32| f64::from(k) / f64::from(n);
    Ok(Outlook {
        score: now.metric().map(|_| [lo, sum / f64::from(n), hi]),
        better: share(better),
        goal_up: share(up),
        goal_down: share(down),
    })
}

/// A modifier that could be added and what it gives the item's score at a middle roll.
#[derive(Debug, Clone, Copy)]
pub struct Gain {
    pub id: ModIdx,
    pub gain: f64,
}

/// The modifiers that fit the item now and raise its score most: the best tier the item
/// level allows of each family, best first.
pub fn best_additions(item: &CraftItem, side: Option<Side>) -> Vec<Gain> {
    let now = ItemStats::of(item);
    if now.metric().is_none() {
        return Vec::new();
    }
    let pool = base_pool(item.base);
    let mut seen: Vec<*const Family> = Vec::new();
    let mut out = Vec::new();
    for id in candidates(item, Draw { side, min_level: None }) {
        let Some(f) = pool.family_of(id) else { continue };
        // Candidates come best tier first.
        if seen.contains(&(f as *const Family)) {
            continue;
        }
        seen.push(f);
        let mut it = item.clone();
        it.affixes.push(RolledMod::middle(id));
        let gain = ItemStats::of(&it).score() - now.score();
        if gain > 0.0 {
            out.push(Gain { id, gain });
        }
    }
    out.sort_by(|a, b| b.gain.total_cmp(&a.gain));
    out
}

/// Result of [`repeat`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repeated {
    pub uses: u32,
    pub reached: bool,
    pub omens_used: Vec<usize>,
}

/// Uses a currency again and again until one more wanted modifier is on the item, the
/// currency cannot be used any more, or `max` uses. It becomes one step of the history.
pub fn repeat(
    sim: &mut Simulator,
    action: Action,
    omens: &[usize],
    goals: &[Goal],
    max: u32,
) -> Result<Repeated, Blocked> {
    let start = sim.current().clone();
    let target = goals_met(&start, goals) + 1;
    let mut item = start.clone();
    let mut uses = 0;
    let mut omens_used = Vec::new();
    let mut reached = false;
    while uses < max && !reached {
        match apply(&item, action, omens, sim.rng_mut()) {
            Ok(o) => {
                item = o.item;
                omens_used = o.omens_used;
            }
            Err(e) if uses == 0 => return Err(e),
            Err(_) => break,
        }
        uses += 1;
        reached = goals_met(&item, goals) >= target;
    }
    // The difference from the start: the mods that came and went are noise.
    let gone = start.affixes.iter().filter(|m| !item.affixes.contains(m));
    let new = item.affixes.iter().filter(|m| !start.affixes.contains(m));
    let events = gone
        .cloned()
        .map(Event::Removed)
        .chain(new.cloned().map(Event::Added))
        .collect();
    sim.push(item, action, events, omens_used.clone(), uses);
    Ok(Repeated {
        uses,
        reached,
        omens_used,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::data;

    fn rare(base: &str) -> Simulator {
        let b = data().base_by_name(base).unwrap();
        let mut s = Simulator::new(CraftItem::new(b, 82, &mut Rng::new(5)), 5);
        s.apply(Action::currency_id("alch").unwrap(), &[]).unwrap();
        s
    }

    fn phys_goal(base: &str, max_tier: u32) -> Goal {
        let b = data().base_by_name(base).unwrap();
        let f = base_pool(b)
            .families
            .iter()
            .find(|f| data().m(f.mods[0]).templates == ["#% increased Physical Damage"])
            .unwrap();
        Goal {
            family: f.key.clone(),
            side: f.side,
            max_tier,
        }
    }

    #[test]
    fn outlook_is_stable_and_consistent() {
        let s = rare("Elegant Glaive");
        let chaos = Action::currency_id("chaos").unwrap();
        let goals = [phys_goal("Elegant Glaive", 8)];
        let a = outlook(s.current(), chaos, &[], &goals, 400).unwrap();
        assert_eq!(a, outlook(s.current(), chaos, &[], &goals, 400).unwrap());
        let [lo, avg, hi] = a.score.unwrap();
        assert!(lo <= avg && avg <= hi && hi > lo, "{a:?}");
        assert!(a.better > 0.0 && a.better < 1.0);
        assert!(outlook(s.current(), Action::currency_id("transmute").unwrap(), &[], &[], 10).is_err());
        assert!(
            outlook(rare("Ruby Ring").current(), chaos, &[], &[], 10)
                .unwrap()
                .score
                .is_none()
        );
    }

    #[test]
    fn additions_are_sorted_and_fit() {
        let b = data().base_by_name("Elegant Glaive").unwrap();
        let mut it = CraftItem::new(b, 82, &mut Rng::new(1));
        it.rarity = crate::item::Rarity::Rare;
        let g = best_additions(&it, None);
        assert!(g.len() > 4);
        assert!(g.windows(2).all(|w| w[0].gain >= w[1].gain));
        let suffixes = best_additions(&it, Some(Side::Suffix));
        assert!(
            suffixes
                .iter()
                .all(|g| data().m(g.id).kind.side() == Some(Side::Suffix))
        );
    }

    #[test]
    fn repeat_until_the_goal() {
        let mut s = rare("Elegant Glaive");
        let goals = [phys_goal("Elegant Glaive", 8)];
        let chaos = Action::currency_id("chaos").unwrap();
        let before = goals_met(s.current(), &goals);
        let steps = s.steps().len();
        if before == 0 {
            let r = repeat(&mut s, chaos, &[], &goals, 5000).unwrap();
            assert!(r.reached, "{r:?}");
            assert_eq!(s.steps().len(), steps + 1);
            assert_eq!(s.spent()["Chaos Orb"], r.uses);
            assert_eq!(goals_met(s.current(), &goals), 1);
        }
        // Already there: it can only run out, and every use is counted.
        let r = repeat(&mut s, chaos, &[], &goals, 20).unwrap();
        assert!(!r.reached);
        assert_eq!(r.uses, 20);
        s.undo();
        assert_eq!(goals_met(s.current(), &goals), 1);
    }
}
