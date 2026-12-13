// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! What to do next with an item: how good its modifiers are, the ways to get a wanted
//! modifier (currency, essences, omens) with the chance per use, the risk for the other
//! wanted modifiers and the expected cost, and a whole craft played many times.
//!
//! Like all odds here, every number assumes equal weights among the eligible
//! modifiers. Where the exact chance is not computed (two additions, Alchemy) the
//! number is an approximation or a sample and the way says so.

use std::collections::BTreeMap;

use crate::craft::{Action, apply, check, stages};
use crate::data::{ModIdx, data};
use crate::item::{CraftItem, Rarity, RolledMod, Side};
use crate::plan::{Goal, goals_met};
use crate::pool::{Family, base_pool, candidates};
use crate::rng::Rng;
use crate::rules::{CurrencyKind, OmenEffect, rules};

/// Samples for the actions whose odds are not computed exactly.
const SAMPLES: u32 = 300;

// ---------------------------------------------------------------------------
// The item as it is
// ---------------------------------------------------------------------------

/// The best tier of a family an item level allows (1 = the best tier) and the item
/// level at which a better one unlocks. `None`: no tier at this level.
pub fn tier_cap(f: &Family, ilvl: u32) -> Option<(u32, Option<u32>)> {
    let d = data();
    let idx = f.mods.iter().position(|&m| d.m(m).level <= ilvl)?;
    let unlock = (idx > 0).then(|| d.m(f.mods[idx - 1]).level);
    Some((idx as u32 + 1, unlock))
}

/// One prefix or suffix of the item.
#[derive(Debug, Clone, PartialEq)]
pub struct ModReport {
    /// Index into [`CraftItem::affixes`].
    pub affix: usize,
    /// Tier (1 = best) and the number of tiers; `None` for an unknown modifier.
    pub tier: Option<(u32, u32)>,
    /// Where the roll sits in its range, 0..1.
    pub roll: Option<f64>,
    /// The best tier this item level allows.
    pub cap: Option<u32>,
    /// Item level at which a better tier than `cap` unlocks.
    pub cap_unlock: Option<u32>,
}

/// What the advice does not model on this item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// Desecrated modifiers: desecration is not simulated.
    Desecrated,
    /// Socketed runes and soul cores are kept as text only.
    Sockets,
    /// Modifiers the bundled data does not know.
    UnknownMods,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    pub mods: Vec<ModReport>,
    pub gaps: Vec<Gap>,
}

pub fn assess(item: &CraftItem) -> Assessment {
    let pool = base_pool(item.base);
    let mods = item
        .affixes
        .iter()
        .enumerate()
        .map(|(affix, m)| {
            let cap =
                m.id.and_then(|id| pool.family_of(id))
                    .and_then(|f| tier_cap(f, item.ilvl));
            ModReport {
                affix,
                tier: m.id.and_then(|id| pool.tier(id)),
                roll: m.roll_quality(),
                cap: cap.map(|c| c.0),
                cap_unlock: cap.and_then(|c| c.1),
            }
        })
        .collect();
    let mut gaps = Vec::new();
    if item.has_desecrated() {
        gaps.push(Gap::Desecrated);
    }
    if !item.runes.is_empty() || item.extra_sockets > 0 {
        gaps.push(Gap::Sockets);
    }
    if item.affixes.iter().any(|m| m.id.is_none()) {
        gaps.push(Gap::UnknownMods);
    }
    Assessment { mods, gaps }
}

// ---------------------------------------------------------------------------
// Ways to a wanted modifier
// ---------------------------------------------------------------------------

/// One way to get a wanted modifier: a currency or an essence, with omens.
#[derive(Debug, Clone, PartialEq)]
pub struct Way {
    pub action: Action,
    /// Indices into [`crate::rules::Rules::omens`].
    pub omens: Vec<usize>,
    /// Chance (0..1) that one use puts the wanted modifier on the item.
    pub chance: f64,
    /// Chance that one use takes another wanted modifier off the item.
    pub lose: f64,
    /// How many times in a row it can be tried (`None`: as often as needed).
    pub tries: Option<usize>,
    /// Price of one use (the currency and its omens) in exalted orbs.
    pub unit_ex: Option<f64>,
    /// `false`: an approximation or a sample, not the exact equal-weight chance.
    pub exact: bool,
}

impl Way {
    /// Expected number of uses until the modifier appears.
    pub fn uses(&self) -> f64 {
        1.0 / self.chance.max(1e-9)
    }

    /// Expected cost until the modifier appears, in exalted orbs.
    pub fn cost_ex(&self) -> Option<f64> {
        self.unit_ex.map(|u| u * self.uses())
    }

    /// Lower is better: the expected cost (or uses when there is no price), raised by
    /// the risk for the other wanted modifiers.
    fn rank(&self) -> f64 {
        self.cost_ex().unwrap_or_else(|| self.uses()) * (1.0 + 3.0 * self.lose)
    }
}

/// Where a wanted modifier stands on the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalStatus {
    Met,
    /// Not on the item; see the ways.
    Open,
    /// The family is on the item at a worse tier (affix index, its tier).
    WorseTier {
        affix: usize,
        tier: u32,
    },
    /// No free slot on its side: something has to go first.
    SideFull,
    /// The wanted tier needs this item level.
    NeedsItemLevel(u32),
    /// The family cannot roll on this base.
    NotOnBase,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GoalAdvice {
    /// Index into the goals the advice was asked for.
    pub goal: usize,
    pub status: GoalStatus,
    /// Best first.
    pub ways: Vec<Way>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Advice {
    pub goals: Vec<GoalAdvice>,
}

impl Advice {
    /// The best next step: the wanted modifier to go for and how.
    pub fn next(&self) -> Option<(usize, &Way)> {
        self.goals
            .iter()
            .filter_map(|g| g.ways.first().map(|w| (g.goal, w)))
            .min_by(|a, b| a.1.rank().total_cmp(&b.1.rank()))
    }

    pub fn all_met(&self) -> bool {
        self.goals.iter().all(|g| g.status == GoalStatus::Met)
    }
}

/// Would this modifier be the wanted one on this base?
fn hits(base: usize, m: ModIdx, g: &Goal) -> bool {
    let pool = base_pool(base);
    pool.family_of(m).is_some_and(|f| f.key == g.family && f.side == g.side)
        && pool.tier(m).is_some_and(|(t, _)| t <= g.max_tier)
}

fn status(item: &CraftItem, g: &Goal) -> GoalStatus {
    if g.met(item) {
        return GoalStatus::Met;
    }
    let Some(f) = g.family(item.base) else {
        return GoalStatus::NotOnBase;
    };
    // The worst tier that still counts must exist at this item level.
    let worst = f.mods[(g.max_tier.max(1) as usize - 1).min(f.mods.len() - 1)];
    let need = data().m(worst).level;
    if need > item.ilvl {
        return GoalStatus::NeedsItemLevel(need);
    }
    let pool = base_pool(item.base);
    let same = item.affixes.iter().enumerate().find_map(|(i, m)| {
        let id = m.id?;
        let fam = pool.family_of(id)?;
        (fam.key == g.family && fam.side == g.side).then(|| (i, pool.tier(id).map_or(0, |t| t.0)))
    });
    if let Some((affix, tier)) = same {
        return GoalStatus::WorseTier { affix, tier };
    }
    if item.rarity != Rarity::Normal && item.open(g.side) == 0 {
        return GoalStatus::SideFull;
    }
    GoalStatus::Open
}

/// Omen slots: two omens of the same slot do not go together.
fn slot(e: OmenEffect) -> u8 {
    match e {
        OmenEffect::AddPrefix | OmenEffect::AddSuffix => 0,
        OmenEffect::RemovePrefix | OmenEffect::RemoveSuffix => 1,
        OmenEffect::AddTwo | OmenEffect::RemoveTwo => 2,
        OmenEffect::RemoveLowest => 3,
        OmenEffect::MaxPrefixes | OmenEffect::MaxSuffixes => 4,
    }
}

/// No omen, each obtainable omen of the action, and the pairs that go together.
fn omen_sets(action: Action) -> Vec<Vec<usize>> {
    let r = rules();
    let fit: Vec<usize> = r
        .omens
        .iter()
        .enumerate()
        .filter(|(_, o)| {
            o.obtainable
                && match action {
                    Action::Currency(c) => o.applies_to_kind(r.currencies[c].kind),
                    Action::Essence(e) => data().essences[e].swaps() && o.applies_to_essence_swap(),
                }
        })
        .map(|(i, _)| i)
        .collect();
    let mut sets = vec![Vec::new()];
    sets.extend(fit.iter().map(|&i| vec![i]));
    for (k, &a) in fit.iter().enumerate() {
        for &b in &fit[k + 1..] {
            if slot(r.omens[a].effect) != slot(r.omens[b].effect) {
                sets.push(vec![a, b]);
            }
        }
    }
    sets
}

/// One action with one omen set, judged for every goal at once.
struct Eval {
    action: Action,
    omens: Vec<usize>,
    /// Per goal: chance that one use makes it met.
    chance: Vec<f64>,
    lose: f64,
    tries: Option<usize>,
    exact: bool,
}

fn evaluate(item: &CraftItem, goals: &[Goal], action: Action, omens: &[usize]) -> Option<Eval> {
    let st = stages(item, action, omens).ok()?;
    let kind = action.currency().map(|c| c.kind);
    if matches!(
        kind,
        Some(CurrencyKind::Divine | CurrencyKind::Fracture | CurrencyKind::Vaal | CurrencyKind::Annul)
    ) {
        // They never add a chosen modifier.
        return None;
    }
    let before: Vec<bool> = goals.iter().map(|g| g.met(item)).collect();
    let met_before = before.iter().filter(|m| **m).count();
    let tries = match (action, kind) {
        (_, Some(CurrencyKind::Chaos)) => None,
        (Action::Essence(e), _) if data().essences[e].swaps() => None,
        (_, Some(CurrencyKind::Exalt)) => {
            let staged = &st.scenarios[0];
            let open = match st.draw.side {
                Some(s) => staged.open(s),
                None => staged.open(Side::Prefix) + staged.open(Side::Suffix),
            };
            Some((open / st.adds.max(1)).max(1))
        }
        _ => Some(1),
    };
    // Alchemy (four additions, the old modifiers dropped) is sampled.
    if st.clear || st.side_fill || st.adds > 2 || st.removes > 1 {
        let mut rng = Rng::new(0x00AD_71CE_5EED_0001);
        let mut got = vec![0u32; goals.len()];
        let mut lost = 0u32;
        for _ in 0..SAMPLES {
            let out = apply(item, action, omens, &mut rng).ok()?.item;
            let mut fewer = false;
            for (i, g) in goals.iter().enumerate() {
                let met = g.met(&out);
                got[i] += u32::from(met && !before[i]);
                fewer |= before[i] && !met;
            }
            lost += u32::from(fewer);
        }
        return Some(Eval {
            action,
            omens: omens.to_vec(),
            chance: got.iter().map(|&n| f64::from(n) / f64::from(SAMPLES)).collect(),
            lose: f64::from(lost) / f64::from(SAMPLES),
            tries,
            exact: false,
        });
    }
    let n = st.scenarios.len() as f64;
    let mut chance = vec![0.0; goals.len()];
    let mut lose = 0.0;
    for scenario in &st.scenarios {
        if goals_met(scenario, goals) < met_before {
            lose += 1.0 / n;
        }
        let mut it = scenario.clone();
        if let Some(g) = st.guaranteed {
            for (i, goal) in goals.iter().enumerate() {
                if hits(item.base, g, goal) {
                    chance[i] += 1.0 / n;
                }
            }
            it.affixes.push(RolledMod::middle(g));
        }
        if st.adds == 0 {
            continue;
        }
        let cands = candidates(&it, st.draw);
        if cands.is_empty() {
            continue;
        }
        for (i, goal) in goals.iter().enumerate() {
            if goal.met(&it) {
                continue;
            }
            let k = cands.iter().filter(|&&m| hits(item.base, m, goal)).count();
            let p = k as f64 / cands.len() as f64;
            // Two additions: the second draw sees nearly the same pool.
            let p = if st.adds == 2 { 1.0 - (1.0 - p) * (1.0 - p) } else { p };
            chance[i] += p / n;
        }
    }
    Some(Eval {
        action,
        omens: omens.to_vec(),
        chance,
        lose,
        tries,
        exact: st.adds < 2,
    })
}

/// Everything that can be used on the item now, judged for the goals.
fn evaluate_all(item: &CraftItem, goals: &[Goal]) -> Vec<Eval> {
    let d = data();
    let class = item.class();
    let currencies = (0..rules().currencies.len()).map(Action::Currency);
    // Only the essences whose modifier is wanted.
    let essences = d.essences.iter().enumerate().filter_map(|(i, e)| {
        let m = e.mod_for_class(class)?;
        goals
            .iter()
            .any(|g| hits(item.base, m, g))
            .then_some(Action::Essence(i))
    });
    let mut out = Vec::new();
    for action in currencies.chain(essences) {
        if check(item, action, &[]).is_err() {
            continue;
        }
        for omens in omen_sets(action) {
            out.extend(evaluate(item, goals, action, &omens));
        }
    }
    out
}

/// Price of one use in exalted orbs: the currency and every omen.
fn unit_price(action: Action, omens: &[usize], price: &dyn Fn(&str) -> Option<f64>) -> Option<f64> {
    let mut sum = price(action.name())?;
    for &o in omens {
        sum += price(&rules().omens[o].name)?;
    }
    Some(sum)
}

/// For every wanted modifier: where it stands and the ways to get it, best first.
/// `price`: the price of an item in exalted orbs by its official English name.
pub fn advise(item: &CraftItem, goals: &[Goal], price: &dyn Fn(&str) -> Option<f64>) -> Advice {
    let evals = if goals.iter().any(|g| !g.met(item)) {
        evaluate_all(item, goals)
    } else {
        Vec::new()
    };
    let goals = goals
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let status = status(item, g);
            let mut ways: Vec<Way> = if matches!(
                status,
                GoalStatus::Met | GoalStatus::NotOnBase | GoalStatus::NeedsItemLevel(_)
            ) {
                Vec::new()
            } else {
                evals
                    .iter()
                    .filter(|e| e.chance[i] > 1e-9)
                    .map(|e| Way {
                        action: e.action,
                        omens: e.omens.clone(),
                        chance: e.chance[i].min(1.0),
                        lose: e.lose,
                        tries: e.tries,
                        unit_ex: unit_price(e.action, &e.omens, price),
                        exact: e.exact,
                    })
                    .collect()
            };
            ways.sort_by(|a, b| a.rank().total_cmp(&b.rank()).then(a.omens.len().cmp(&b.omens.len())));
            GoalAdvice { goal: i, status, ways }
        })
        .collect();
    Advice { goals }
}

/// The ways to one wanted modifier (the other goals count for the risk).
pub fn ways_to(item: &CraftItem, goals: &[Goal], goal: usize, price: &dyn Fn(&str) -> Option<f64>) -> Vec<Way> {
    advise(item, goals, price)
        .goals
        .into_iter()
        .find(|g| g.goal == goal)
        .map(|g| g.ways)
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// The whole craft, played many times
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrategyOpts {
    pub runs: u32,
    /// A run gives up after this many uses.
    pub max_uses: u32,
    /// A run gives up when it has spent more than this (exalted orbs).
    pub budget_ex: Option<f64>,
    pub seed: u64,
}

impl Default for StrategyOpts {
    fn default() -> Self {
        Self {
            runs: 300,
            max_uses: 2000,
            budget_ex: None,
            seed: 0x57A7_E6E5_0000_0001,
        }
    }
}

/// How the craft went over many runs, always taking the best next step.
#[derive(Debug, Clone, PartialEq)]
pub struct Strategy {
    pub runs: u32,
    /// Share of the runs that got every wanted modifier.
    pub success: f64,
    /// Uses in the successful runs.
    pub median_uses: u32,
    pub p90_uses: u32,
    /// Cost of the successful runs in exalted orbs (`None`: something had no price).
    pub median_ex: Option<f64>,
    pub p90_ex: Option<f64>,
    /// What an average successful run used: official name → count.
    pub spent: Vec<(&'static str, f64)>,
}

fn percentile<T: Copy>(sorted: &[T], q: f64) -> Option<T> {
    let last = sorted.len().checked_sub(1)?;
    Some(sorted[((last as f64) * q).round() as usize])
}

/// Plays the craft `opts.runs` times: each time the best next step is used until the
/// number of wanted modifiers changes or it cannot be used any more, then the advice is
/// asked again. `None` when there is nothing to do or no way to start.
pub fn strategy(
    item: &CraftItem,
    goals: &[Goal],
    price: &dyn Fn(&str) -> Option<f64>,
    opts: StrategyOpts,
) -> Option<Strategy> {
    if goals.is_empty() || goals.iter().all(|g| g.met(item)) {
        return None;
    }
    advise(item, goals, price).next()?;
    let mut rng = Rng::new(opts.seed);
    let (mut uses_ok, mut cost_ok) = (Vec::new(), Vec::new());
    let mut spent: BTreeMap<&'static str, f64> = BTreeMap::new();
    let mut priced = true;
    for _ in 0..opts.runs.max(1) {
        let mut it = item.clone();
        let (mut uses, mut cost) = (0u32, 0.0);
        let mut used: BTreeMap<&'static str, u32> = BTreeMap::new();
        let mut run_priced = true;
        let done = 'run: loop {
            let met = goals_met(&it, goals);
            if met == goals.len() {
                break true;
            }
            let advice = advise(&it, goals, price);
            let Some((_, way)) = advice.next() else {
                break false;
            };
            let way = way.clone();
            loop {
                if uses >= opts.max_uses || opts.budget_ex.is_some_and(|b| cost > b) {
                    break 'run false;
                }
                let Ok(out) = apply(&it, way.action, &way.omens, &mut rng) else {
                    break;
                };
                it = out.item;
                uses += 1;
                *used.entry(way.action.name()).or_default() += 1;
                for &o in &way.omens {
                    *used.entry(rules().omens[o].name.as_str()).or_default() += 1;
                }
                match way.unit_ex {
                    Some(u) => cost += u,
                    None => run_priced = false,
                }
                if goals_met(&it, goals) != met {
                    break;
                }
            }
        };
        if done {
            uses_ok.push(uses);
            cost_ok.push(cost);
            priced &= run_priced;
            for (name, n) in used {
                *spent.entry(name).or_default() += f64::from(n);
            }
        }
    }
    let runs = opts.runs.max(1);
    let ok = uses_ok.len();
    uses_ok.sort_unstable();
    cost_ok.sort_by(f64::total_cmp);
    let mut spent: Vec<(&'static str, f64)> = spent.into_iter().map(|(k, v)| (k, v / ok.max(1) as f64)).collect();
    spent.sort_by(|a, b| b.1.total_cmp(&a.1));
    Some(Strategy {
        runs,
        success: ok as f64 / f64::from(runs),
        median_uses: percentile(&uses_ok, 0.5).unwrap_or(0),
        p90_uses: percentile(&uses_ok, 0.9).unwrap_or(0),
        median_ex: percentile(&cost_ok, 0.5).filter(|_| priced),
        p90_ex: percentile(&cost_ok, 0.9).filter(|_| priced),
        spent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pool::Draw;

    fn no_price(_: &str) -> Option<f64> {
        None
    }

    fn flat_price(name: &str) -> Option<f64> {
        Some(if name.starts_with("Omen") { 20.0 } else { 1.0 })
    }

    fn ring(ilvl: u32, rarity: Rarity) -> CraftItem {
        let b = data().base_by_name("Ruby Ring").unwrap();
        let mut it = CraftItem::new(b, ilvl, &mut Rng::new(1));
        it.rarity = rarity;
        it
    }

    fn goal(item: &CraftItem, family: &str, max_tier: u32) -> Goal {
        let f = base_pool(item.base)
            .families
            .iter()
            .find(|f| f.key == family)
            .unwrap_or_else(|| panic!("no family {family}"));
        Goal {
            family: f.key.clone(),
            side: f.side,
            max_tier,
        }
    }

    fn push(item: &mut CraftItem, id: &str) {
        item.affixes
            .push(RolledMod::roll(data().mod_by_id(id).unwrap(), &mut Rng::new(3)));
    }

    fn cur(id: &str) -> Action {
        Action::currency_id(id).unwrap()
    }

    #[test]
    fn assessment_knows_tiers_and_the_item_level_cap() {
        let mut it = ring(20, Rarity::Rare);
        push(&mut it, "Strength1");
        let a = assess(&it);
        let m = &a.mods[0];
        let (tier, of) = m.tier.unwrap();
        assert_eq!(tier, of, "Strength1 is the worst tier");
        let cap = m.cap.unwrap();
        assert!(cap > 1 && cap <= tier, "item level 20 does not reach T1: {cap}");
        assert!(m.cap_unlock.unwrap() > 20);
        assert!(m.roll.is_some());
        assert!(a.gaps.is_empty());
        // At a high item level nothing is capped.
        let mut high = ring(82, Rarity::Rare);
        push(&mut high, "Strength1");
        let m = &assess(&high).mods[0];
        assert_eq!((m.cap, m.cap_unlock), (Some(1), None));
        high.affixes
            .push(RolledMod::unknown("Some new line".into(), Some(Side::Prefix)));
        high.runes.push(RolledMod::unknown("rune".into(), None));
        assert_eq!(assess(&high).gaps, vec![Gap::Sockets, Gap::UnknownMods]);
    }

    #[test]
    fn exalt_chance_is_the_share_of_the_pool() {
        let it = ring(82, Rarity::Rare);
        let goals = [goal(&it, "Strength", 3)];
        let adv = advise(&it, &goals, &no_price);
        assert_eq!(adv.goals[0].status, GoalStatus::Open);
        let plain = adv.goals[0]
            .ways
            .iter()
            .find(|w| w.action == cur("exalt") && w.omens.is_empty())
            .unwrap();
        let c = candidates(&it, Draw::default());
        let k = c.iter().filter(|&&m| hits(it.base, m, &goals[0])).count();
        assert!(k > 0);
        assert!((plain.chance - k as f64 / c.len() as f64).abs() < 1e-12);
        assert!(plain.exact);
        assert_eq!(plain.tries, Some(6));
        assert_eq!(plain.lose, 0.0);
        // The suffix omen draws from the suffixes only: a better chance.
        let suffix = rules()
            .omens
            .iter()
            .position(|o| o.effect == OmenEffect::AddSuffix && o.applies_to_kind(CurrencyKind::Exalt))
            .unwrap();
        let with = adv.goals[0]
            .ways
            .iter()
            .find(|w| w.action == cur("exalt") && w.omens == [suffix])
            .unwrap();
        assert!(with.chance > plain.chance);
        // The prefix omen cannot give a suffix at all.
        assert!(adv.goals[0].ways.iter().all(|w| {
            w.omens
                .iter()
                .all(|&o| rules().omens[o].effect != OmenEffect::AddPrefix)
                || w.action != cur("exalt")
        }));
        // Best first.
        let ranks: Vec<f64> = adv.goals[0].ways.iter().map(Way::rank).collect();
        assert!(ranks.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(adv.next().unwrap().0, 0);
        assert_eq!(ways_to(&it, &goals, 0, &no_price), adv.goals[0].ways);
    }

    #[test]
    fn prices_change_the_order() {
        let it = ring(82, Rarity::Rare);
        let goals = [goal(&it, "Strength", 3)];
        // Without prices the omen wins (fewer uses); a costly omen loses to the plain orb.
        let free = advise(&it, &goals, &no_price);
        assert!(!free.goals[0].ways[0].omens.is_empty());
        let paid = advise(&it, &goals, &flat_price);
        let best = &paid.goals[0].ways[0];
        assert!(best.omens.is_empty(), "{best:?}");
        assert!((best.cost_ex().unwrap() - best.uses()).abs() < 1e-9);
    }

    #[test]
    fn chaos_risks_the_other_goal() {
        let mut it = ring(82, Rarity::Rare);
        for id in ["Strength8", "Dexterity5", "Intelligence5"] {
            push(&mut it, id);
        }
        let goals = [goal(&it, "Strength", 1), goal(&it, "IncreasedLife", 8)];
        let adv = advise(&it, &goals, &no_price);
        assert_eq!(adv.goals[0].status, GoalStatus::Met);
        assert!(adv.goals[0].ways.is_empty());
        let life = &adv.goals[1];
        assert_eq!(life.status, GoalStatus::Open);
        let chaos = life
            .ways
            .iter()
            .find(|w| w.action == cur("chaos") && w.omens.is_empty())
            .unwrap();
        // One of the three modifiers is the wanted Strength.
        assert!((chaos.lose - 1.0 / 3.0).abs() < 1e-9, "{chaos:?}");
        assert_eq!(chaos.tries, None);
        // Removing only prefixes never touches the suffix.
        let safe = life.ways.iter().find(|w| {
            w.action == cur("exalt")
                || w.omens
                    .iter()
                    .any(|&o| rules().omens[o].effect == OmenEffect::RemovePrefix)
        });
        assert!(safe.is_some_and(|w| w.lose == 0.0));
        assert!(!adv.all_met());
    }

    #[test]
    fn statuses() {
        let mut it = ring(20, Rarity::Rare);
        let top = goal(&it, "Strength", 1);
        let need = data().m(top.family(it.base).unwrap().mods[0]).level;
        assert_eq!(status(&it, &top), GoalStatus::NeedsItemLevel(need));
        assert!(
            advise(&it, std::slice::from_ref(&top), &no_price).goals[0]
                .ways
                .is_empty()
        );
        it.ilvl = 82;
        push(&mut it, "Strength1");
        let tiers = top.family(it.base).unwrap().mods.len() as u32;
        assert_eq!(status(&it, &top), GoalStatus::WorseTier { affix: 0, tier: tiers });
        // Only a Chaos Orb that removes it can bring the better tier.
        let ways = advise(&it, std::slice::from_ref(&top), &no_price).goals[0].ways.clone();
        assert!(!ways.is_empty());
        assert!(ways.iter().all(|w| w.tries.is_none()), "{ways:?}");
        let mut full = ring(82, Rarity::Rare);
        for id in ["Dexterity5", "Intelligence5", "FireResist3"] {
            push(&mut full, id);
        }
        assert_eq!(status(&full, &top), GoalStatus::SideFull);
        let none = Goal {
            family: "NoSuchFamily".into(),
            side: Side::Prefix,
            max_tier: 1,
        };
        assert_eq!(status(&full, &none), GoalStatus::NotOnBase);
    }

    #[test]
    fn an_essence_is_a_sure_way() {
        let d = data();
        let b = d.base_by_name("Rusted Cuirass").unwrap();
        let mut it = CraftItem::new(b, 82, &mut Rng::new(2));
        it.rarity = Rarity::Magic;
        let (ess, m) = d
            .essences
            .iter()
            .enumerate()
            .find_map(|(i, e)| {
                let m = e.mod_for_class("Body Armour")?;
                (!e.swaps() && base_pool(b).tier(m).is_some()).then_some((i, m))
            })
            .unwrap();
        let pool = base_pool(b);
        let f = pool.family_of(m).unwrap();
        let g = Goal {
            family: f.key.clone(),
            side: f.side,
            max_tier: pool.tier(m).unwrap().0,
        };
        let ways = advise(&it, std::slice::from_ref(&g), &no_price).goals[0].ways.clone();
        let sure = ways.iter().find(|w| w.action == Action::Essence(ess)).unwrap();
        assert!((sure.chance - 1.0).abs() < 1e-12);
        assert_eq!(ways[0].chance, 1.0, "a sure way comes first");
    }

    #[test]
    fn strategy_reaches_the_goals_and_repeats() {
        let it = ring(82, Rarity::Normal);
        let goals = [goal(&it, "Strength", 6), goal(&it, "IncreasedLife", 8)];
        let opts = StrategyOpts {
            runs: 40,
            ..Default::default()
        };
        let started = std::time::Instant::now();
        let a = strategy(&it, &goals, &flat_price, opts).unwrap();
        eprintln!("strategy: 40 runs in {:?}: {a:?}", started.elapsed());
        assert!(a.success > 0.9, "{a:?}");
        assert!(a.median_uses >= 2 && a.median_uses <= a.p90_uses);
        assert!(a.median_ex.unwrap() <= a.p90_ex.unwrap());
        assert!(!a.spent.is_empty());
        assert_eq!(a, strategy(&it, &goals, &flat_price, opts).unwrap());
        // A tight budget fails some runs.
        let tight = strategy(
            &it,
            &goals,
            &flat_price,
            StrategyOpts {
                budget_ex: Some(3.0),
                ..opts
            },
        )
        .unwrap();
        assert!(tight.success < a.success);
        // Nothing to do.
        assert!(strategy(&it, &[], &no_price, opts).is_none());
    }

    #[test]
    fn alchemy_is_sampled() {
        let it = ring(82, Rarity::Normal);
        let goals = [goal(&it, "IncreasedLife", 8)];
        let ways = advise(&it, &goals, &no_price).goals[0].ways.clone();
        let alch = ways.iter().find(|w| w.action == cur("alch")).unwrap();
        assert!(!alch.exact);
        assert!(alch.chance > 0.0 && alch.chance < 1.0);
        let transmute = ways
            .iter()
            .find(|w| w.action == cur("transmute") && w.omens.is_empty())
            .unwrap();
        // Four modifiers give the wanted one more often than one.
        assert!(alch.chance > transmute.chance);
    }
}
