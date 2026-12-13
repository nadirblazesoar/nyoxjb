// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Applying currency and essences to a [`CraftItem`]: preconditions, outcomes and an
//! equal-weight preview of what a currency could do.
//!
//! Mechanics follow the in-game descriptions and the 1.0 patch notes (see
//! `tools/craft_rules.json`). Where the game is not documented the simulator makes a
//! labelled assumption:
//! - new modifiers are drawn from the merged prefix + suffix pool, every eligible
//!   modifier (tier) with the same weight;
//! - the Vaal Orb picks one of its known outcomes with equal chance;
//! - a Perfect / corrupted essence whose side is full removes a modifier of that side.

use crate::data::{ModIdx, data};
use crate::item::{CraftItem, Rarity, RolledMod, Side};
use crate::pool::{Draw, FamilyShare, PoolOdds, base_pool, candidates, odds};
use crate::rng::Rng;
use crate::rules::{CurrencyDef, CurrencyKind, OmenEffect, rules};

/// Something that can be used on the item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Index into [`crate::rules::Rules::currencies`].
    Currency(usize),
    /// Index into [`crate::data::CraftData::essences`].
    Essence(usize),
}

impl Action {
    pub fn currency_id(id: &str) -> Option<Self> {
        rules().currency_index(id).map(Self::Currency)
    }

    /// Official English item name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Currency(i) => &rules().currencies[i].name,
            Self::Essence(i) => &data().essences[i].name,
        }
    }

    pub fn currency(self) -> Option<&'static CurrencyDef> {
        match self {
            Self::Currency(i) => rules().currencies.get(i),
            Self::Essence(_) => None,
        }
    }
}

/// Why an action cannot be used on the item now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    Corrupted,
    /// The item must have one of these rarities.
    NeedRarity(&'static [Rarity]),
    /// No open prefix / suffix (on that side, if an omen restricts it).
    NoOpenAffix(Option<Side>),
    /// Nothing eligible to add.
    NoCandidates,
    /// No modifier that may be removed / changed (fractured ones are locked).
    NothingToRemove,
    ItemLevelTooLow {
        need: u32,
    },
    NeedFracturable {
        have: usize,
        need: usize,
    },
    AlreadyFractured,
    /// The essence has no modifier for this item class.
    EssenceNotForClass,
    /// The item already has a modifier of the essence modifier's group.
    GroupTaken,
    NothingToReroll,
}

/// Vaal Orb outcome (probabilities are not published).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaalOutcome {
    NoChange,
    Enchant,
    Socket,
    RerollAffixes,
}

/// One change, for the history log.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Rarity(Rarity),
    Added(RolledMod),
    Removed(RolledMod),
    /// Number of modifiers whose values were rerolled.
    Rerolled(usize),
    Fractured(RolledMod),
    Corrupted(VaalOutcome),
    Enchanted(RolledMod),
    Socket,
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub item: CraftItem,
    pub events: Vec<Event>,
    /// Omens (indices into [`crate::rules::Rules::omens`]) the action consumed.
    pub omens_used: Vec<usize>,
}

/// What an action could do, with equal-weight odds.
#[derive(Debug, Clone, Default)]
pub struct Preview {
    /// Pool a new modifier is drawn from (averaged over the possible removals).
    pub adds: Option<PoolOdds>,
    /// How many modifiers are added.
    pub add_count: usize,
    /// How many modifiers could be removed / chosen (each equally likely).
    pub removes_from: Option<usize>,
    /// The guaranteed modifier of an essence.
    pub guaranteed: Option<ModIdx>,
    pub omens_used: Vec<usize>,
}

/// Omen effects that apply to `action` (index, effect).
fn omen_effects(action: Action, omens: &[usize]) -> Vec<(usize, OmenEffect)> {
    let r = rules();
    omens
        .iter()
        .filter_map(|&i| {
            let o = r.omens.get(i)?;
            let applies = match action {
                Action::Currency(c) => o.applies_to_kind(r.currencies[c].kind),
                Action::Essence(e) => data().essences[e].swaps() && o.applies_to_essence_swap(),
            };
            applies.then_some((i, o.effect))
        })
        .collect()
}

fn has(effects: &[(usize, OmenEffect)], e: OmenEffect) -> bool {
    effects.iter().any(|(_, x)| *x == e)
}

fn add_side(effects: &[(usize, OmenEffect)]) -> Option<Side> {
    if has(effects, OmenEffect::AddPrefix) {
        Some(Side::Prefix)
    } else if has(effects, OmenEffect::AddSuffix) {
        Some(Side::Suffix)
    } else {
        None
    }
}

fn remove_side(effects: &[(usize, OmenEffect)]) -> Option<Side> {
    if has(effects, OmenEffect::RemovePrefix) {
        Some(Side::Prefix)
    } else if has(effects, OmenEffect::RemoveSuffix) {
        Some(Side::Suffix)
    } else {
        None
    }
}

/// Indices of affixes that may be removed (not fractured), optionally one side only.
fn removable(item: &CraftItem, side: Option<Side>) -> Vec<usize> {
    item.affixes
        .iter()
        .enumerate()
        .filter(|(_, m)| m.removable() && side.is_none_or(|s| m.side == Some(s)))
        .map(|(i, _)| i)
        .collect()
}

/// Omen of Whittling: only the lowest-level removable modifiers.
fn lowest(item: &CraftItem, idx: Vec<usize>) -> Vec<usize> {
    let min = idx.iter().map(|&i| item.affixes[i].level()).min();
    idx.into_iter()
        .filter(|&i| Some(item.affixes[i].level()) == min)
        .collect()
}

fn need(item: &CraftItem, ok: &'static [Rarity]) -> Result<(), Blocked> {
    if ok.contains(&item.rarity) {
        Ok(())
    } else {
        Err(Blocked::NeedRarity(ok))
    }
}

/// Item and draw settings right before the new modifier is added, plus the removal
/// choices (for actions that remove first).
struct Plan {
    /// The item after rarity changes, before random removals / additions.
    staged: CraftItem,
    draw: Draw,
    adds: usize,
    /// Affix indices one of which is removed first (empty: no removal).
    remove_from: Vec<usize>,
    removes: usize,
    effects: Vec<(usize, OmenEffect)>,
    guaranteed: Option<ModIdx>,
    clear: bool,
}

fn plan(item: &CraftItem, action: Action, omens: &[usize]) -> Result<Plan, Blocked> {
    if item.corrupted {
        return Err(Blocked::Corrupted);
    }
    let effects = omen_effects(action, omens);
    let mut p = Plan {
        staged: item.clone(),
        draw: Draw::default(),
        adds: 0,
        remove_from: Vec::new(),
        removes: 0,
        effects,
        guaranteed: None,
        clear: false,
    };
    match action {
        Action::Essence(e) => plan_essence(item, e, &mut p)?,
        Action::Currency(c) => {
            let def = &rules().currencies[c];
            if let Some(floor) = def.min_mod_level {
                if item.ilvl < floor {
                    return Err(Blocked::ItemLevelTooLow { need: floor });
                }
                p.draw.min_level = Some(floor);
            }
            p.draw.side = add_side(&p.effects);
            match def.kind {
                CurrencyKind::Transmute => {
                    need(item, &[Rarity::Normal])?;
                    p.staged.rarity = Rarity::Magic;
                    p.adds = 1;
                }
                CurrencyKind::Augment => {
                    need(item, &[Rarity::Magic])?;
                    p.adds = 1;
                }
                CurrencyKind::Regal => {
                    need(item, &[Rarity::Magic])?;
                    p.staged.rarity = Rarity::Rare;
                    p.adds = 1;
                }
                CurrencyKind::Exalt => {
                    need(item, &[Rarity::Rare])?;
                    p.adds = if has(&p.effects, OmenEffect::AddTwo) { 2 } else { 1 };
                }
                CurrencyKind::Chaos => {
                    need(item, &[Rarity::Rare])?;
                    let mut idx = removable(item, remove_side(&p.effects));
                    if has(&p.effects, OmenEffect::RemoveLowest) {
                        idx = lowest(item, idx);
                    }
                    if idx.is_empty() {
                        return Err(Blocked::NothingToRemove);
                    }
                    p.remove_from = idx;
                    p.removes = 1;
                    p.adds = 1;
                }
                CurrencyKind::Alchemy => {
                    need(item, &[Rarity::Normal, Rarity::Magic])?;
                    p.staged.rarity = Rarity::Rare;
                    p.staged.affixes.clear();
                    p.staged.name = None;
                    p.clear = true;
                    p.adds = 4;
                }
                CurrencyKind::Annul => {
                    need(item, &[Rarity::Magic, Rarity::Rare])?;
                    let idx = removable(item, remove_side(&p.effects));
                    if idx.is_empty() {
                        return Err(Blocked::NothingToRemove);
                    }
                    p.removes = if has(&p.effects, OmenEffect::RemoveTwo) {
                        2.min(idx.len())
                    } else {
                        1
                    };
                    p.remove_from = idx;
                }
                CurrencyKind::Divine => {
                    let any = item
                        .affixes
                        .iter()
                        .chain(&item.implicits)
                        .any(|m| m.removable() && m.id.is_some_and(|i| data().m(i).range_count() > 0));
                    if !any {
                        return Err(Blocked::NothingToReroll);
                    }
                }
                CurrencyKind::Fracture => {
                    need(item, &[Rarity::Rare])?;
                    if item.has_fractured() {
                        return Err(Blocked::AlreadyFractured);
                    }
                    let have = fracturable(item).len();
                    let need_n = def.min_fracturable.unwrap_or(4);
                    if have < need_n {
                        return Err(Blocked::NeedFracturable { have, need: need_n });
                    }
                    p.remove_from = fracturable(item);
                }
                CurrencyKind::Vaal => {}
            }
        }
    }
    // Adding currencies need something to add (on the staged item).
    if p.adds > 0 && p.removes == 0 {
        if let Some(side) = p.draw.side
            && p.staged.open(side) == 0
        {
            return Err(Blocked::NoOpenAffix(Some(side)));
        }
        if p.staged.open(Side::Prefix) + p.staged.open(Side::Suffix) == 0 {
            return Err(Blocked::NoOpenAffix(None));
        }
        if candidates(&p.staged, p.draw).is_empty() {
            return Err(Blocked::NoCandidates);
        }
    }
    Ok(p)
}

fn fracturable(item: &CraftItem) -> Vec<usize> {
    item.affixes
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.desecrated && !m.fractured)
        .map(|(i, _)| i)
        .collect()
}

fn plan_essence(item: &CraftItem, e: usize, p: &mut Plan) -> Result<(), Blocked> {
    let ess = &data().essences[e];
    let m = ess.mod_for_class(item.class()).ok_or(Blocked::EssenceNotForClass)?;
    let side = data().m(m).kind.side().unwrap_or(Side::Prefix);
    p.guaranteed = Some(m);
    if ess.swaps() {
        need(item, &[Rarity::Rare])?;
        // Crystallisation omens pick the side; a full side must make room itself.
        let mut restrict = remove_side(&p.effects);
        if restrict.is_none() && item.open(side) == 0 {
            restrict = Some(side);
        }
        let idx = removable(item, restrict);
        if idx.is_empty() {
            return Err(Blocked::NothingToRemove);
        }
        if restrict.is_some_and(|s| s != side) && item.open(side) == 0 {
            return Err(Blocked::NoOpenAffix(Some(side)));
        }
        p.remove_from = idx;
        p.removes = 1;
    } else {
        need(item, &[Rarity::Magic])?;
        p.staged.rarity = Rarity::Rare;
        if p.staged.open(side) == 0 {
            return Err(Blocked::NoOpenAffix(Some(side)));
        }
    }
    if item.group_taken(m) {
        return Err(Blocked::GroupTaken);
    }
    Ok(())
}

/// What an action draws from, for exact odds (see [`crate::advice`]).
pub(crate) struct Stages {
    /// The item right before a new modifier is drawn: one per equally likely removal,
    /// or the single staged item.
    pub scenarios: Vec<CraftItem>,
    pub draw: Draw,
    pub adds: usize,
    pub removes: usize,
    pub guaranteed: Option<ModIdx>,
    /// Alchemy omens fill one side first: the draw changes between additions.
    pub side_fill: bool,
    /// Every current modifier is dropped first (Alchemy).
    pub clear: bool,
}

pub(crate) fn stages(item: &CraftItem, action: Action, omens: &[usize]) -> Result<Stages, Blocked> {
    let p = plan(item, action, omens)?;
    let scenarios = if p.removes == 1 {
        p.remove_from
            .iter()
            .map(|&i| {
                let mut it = p.staged.clone();
                it.affixes.remove(i);
                it
            })
            .collect()
    } else {
        vec![p.staged.clone()]
    };
    Ok(Stages {
        scenarios,
        draw: p.draw,
        adds: p.adds,
        removes: p.removes,
        guaranteed: p.guaranteed,
        side_fill: has(&p.effects, OmenEffect::MaxPrefixes) || has(&p.effects, OmenEffect::MaxSuffixes),
        clear: p.clear,
    })
}

/// Whether `action` can be used on `item` with these active omens.
pub fn check(item: &CraftItem, action: Action, omens: &[usize]) -> Result<(), Blocked> {
    plan(item, action, omens).map(|_| ())
}

/// What `action` could do (equal weights; see the module docs).
pub fn preview(item: &CraftItem, action: Action, omens: &[usize]) -> Result<Preview, Blocked> {
    let p = plan(item, action, omens)?;
    let mut out = Preview {
        add_count: p.adds,
        guaranteed: p.guaranteed,
        omens_used: p.effects.iter().map(|(i, _)| *i).collect(),
        ..Default::default()
    };
    if !p.remove_from.is_empty() {
        out.removes_from = Some(p.remove_from.len());
    }
    if p.adds > 0 {
        let scenarios: Vec<CraftItem> = if p.removes > 0 {
            p.remove_from
                .iter()
                .map(|&i| {
                    let mut it = p.staged.clone();
                    it.affixes.remove(i);
                    it
                })
                .collect()
        } else {
            vec![p.staged.clone()]
        };
        let n = scenarios.len() as f64;
        let mut merged: Vec<(f64, PoolOdds)> = Vec::new();
        for it in &scenarios {
            let c = candidates(it, p.draw);
            merged.push((1.0 / n, odds(it.base, &c)));
        }
        out.adds = Some(merge(merged));
    }
    Ok(out)
}

/// Average of several pools (weights sum to 1).
fn merge(pools: Vec<(f64, PoolOdds)>) -> PoolOdds {
    if pools.len() == 1 {
        return pools.into_iter().next().map(|(_, o)| o).unwrap_or_default();
    }
    let mut shares: Vec<(&'static crate::pool::Family, f64)> = Vec::new();
    let (mut total, mut pre, mut suf) = (0.0, 0.0, 0.0);
    for (w, o) in &pools {
        total += w * o.total as f64;
        pre += w * o.prefixes as f64;
        suf += w * o.suffixes as f64;
        for f in &o.families {
            let s = w * o.share(f.count);
            match shares.iter_mut().find(|(x, _)| std::ptr::eq(*x, f.family)) {
                Some(e) => e.1 += s,
                None => shares.push((f.family, s)),
            }
        }
    }
    let total_r = total.round().max(1.0) as usize;
    // Re-express shares as counts out of the rounded total (display only).
    let mut families: Vec<FamilyShare> = shares
        .into_iter()
        .map(|(family, s)| FamilyShare {
            family,
            count: (s * total_r as f64).round().max(1.0) as usize,
        })
        .collect();
    families.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.family.key.cmp(&b.family.key)));
    PoolOdds {
        total: total_r,
        prefixes: pre.round() as usize,
        suffixes: suf.round() as usize,
        families,
    }
}

/// Uses `action` on `item`. The input item is not changed.
pub fn apply(item: &CraftItem, action: Action, omens: &[usize], rng: &mut Rng) -> Result<Outcome, Blocked> {
    let p = plan(item, action, omens)?;
    let mut it = p.staged.clone();
    let mut events = Vec::new();
    if it.rarity != item.rarity {
        events.push(Event::Rarity(it.rarity));
    }
    if p.clear {
        events.extend(item.affixes.iter().cloned().map(Event::Removed));
    }
    let kind = action.currency().map(|c| c.kind);
    match kind {
        Some(CurrencyKind::Divine) => {
            let mut n = 0;
            for m in it.affixes.iter_mut().chain(it.implicits.iter_mut()) {
                if let Some(id) = m.id
                    && m.removable()
                    && data().m(id).range_count() > 0
                {
                    let fresh = RolledMod::roll(id, rng);
                    m.values = fresh.values;
                    n += 1;
                }
            }
            events.push(Event::Rerolled(n));
        }
        Some(CurrencyKind::Fracture) => {
            let i = p.remove_from[rng.below(p.remove_from.len())];
            it.affixes[i].fractured = true;
            events.push(Event::Fractured(it.affixes[i].clone()));
        }
        Some(CurrencyKind::Vaal) => vaal(&mut it, rng, &mut events),
        _ => {
            // Removals (Chaos, Annulment, Perfect / corrupted essences).
            let mut pool = p.remove_from.clone();
            for _ in 0..p.removes {
                if pool.is_empty() {
                    break;
                }
                let k = rng.below(pool.len());
                let idx = pool.remove(k);
                let removed = it.affixes.remove(idx);
                for x in &mut pool {
                    if *x > idx {
                        *x -= 1;
                    }
                }
                events.push(Event::Removed(removed));
            }
            if let Some(m) = p.guaranteed {
                let rolled = RolledMod::roll(m, rng);
                events.push(Event::Added(rolled.clone()));
                it.affixes.push(rolled);
            }
            add_random(&mut it, &p, rng, &mut events);
        }
    }
    Ok(Outcome {
        item: it,
        events,
        omens_used: p.effects.iter().map(|(i, _)| *i).collect(),
    })
}

fn add_random(it: &mut CraftItem, p: &Plan, rng: &mut Rng, events: &mut Vec<Event>) {
    let max_pre = has(&p.effects, OmenEffect::MaxPrefixes);
    let max_suf = has(&p.effects, OmenEffect::MaxSuffixes);
    for n in 0..p.adds {
        let mut draw = p.draw;
        // Alchemy omens: fill one side first, then one modifier on the other side.
        if max_pre || max_suf {
            let side = if max_pre { Side::Prefix } else { Side::Suffix };
            draw.side = Some(if it.open(side) > 0 && n + 1 < p.adds {
                side
            } else {
                side.other()
            });
        }
        let mut c = candidates(it, draw);
        if c.is_empty() && draw.side.is_some() && (max_pre || max_suf) {
            draw.side = None;
            c = candidates(it, draw);
        }
        if c.is_empty() {
            break;
        }
        let m = c[rng.below(c.len())];
        let rolled = RolledMod::roll(m, rng);
        events.push(Event::Added(rolled.clone()));
        it.affixes.push(rolled);
    }
}

fn vaal(it: &mut CraftItem, rng: &mut Rng, events: &mut Vec<Event>) {
    const OUTCOMES: [VaalOutcome; 4] = [
        VaalOutcome::NoChange,
        VaalOutcome::Enchant,
        VaalOutcome::Socket,
        VaalOutcome::RerollAffixes,
    ];
    let outcome = OUTCOMES[rng.below(OUTCOMES.len())];
    it.corrupted = true;
    events.push(Event::Corrupted(outcome));
    match outcome {
        VaalOutcome::NoChange => {}
        VaalOutcome::Enchant => {
            let pool = &base_pool(it.base).corrupted;
            if !pool.is_empty() {
                let m = RolledMod::roll(pool[rng.below(pool.len())], rng);
                events.push(Event::Enchanted(m.clone()));
                it.enchants.push(m);
            }
        }
        VaalOutcome::Socket => {
            it.extra_sockets += 1;
            events.push(Event::Socket);
        }
        VaalOutcome::RerollAffixes => {
            // 1–3 random unlocked affixes are replaced by random modifiers of their side.
            let n = 1 + rng.below(3);
            for _ in 0..n {
                let idx = removable(it, None);
                if idx.is_empty() {
                    break;
                }
                let i = idx[rng.below(idx.len())];
                let side = it.affixes[i].side;
                let removed = it.affixes.remove(i);
                let c = candidates(
                    it,
                    Draw {
                        side,
                        ..Default::default()
                    },
                );
                events.push(Event::Removed(removed));
                if !c.is_empty() {
                    let m = RolledMod::roll(c[rng.below(c.len())], rng);
                    events.push(Event::Added(m.clone()));
                    it.affixes.push(m);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::ModKind;

    fn base(name: &str, ilvl: u32) -> CraftItem {
        CraftItem::new(data().base_by_name(name).unwrap(), ilvl, &mut Rng::new(9))
    }

    fn cur(id: &str) -> Action {
        Action::currency_id(id).unwrap()
    }

    fn omen(id: &str) -> usize {
        rules().omens.iter().position(|o| o.id == id).unwrap()
    }

    fn run(item: &CraftItem, a: &str, rng: &mut Rng) -> CraftItem {
        apply(item, cur(a), &[], rng).unwrap().item
    }

    fn rare(rng: &mut Rng) -> CraftItem {
        let it = base("Rusted Cuirass", 82);
        run(&it, "alch", rng)
    }

    #[test]
    fn transmute_augment_regal_exalt_path() {
        let mut rng = Rng::new(42);
        let it = base("Rusted Cuirass", 82);
        assert_eq!(check(&it, cur("aug"), &[]), Err(Blocked::NeedRarity(&[Rarity::Magic])));
        let it = run(&it, "transmute", &mut rng);
        assert_eq!(it.rarity, Rarity::Magic);
        assert_eq!(it.affixes.len(), 1);
        let it = run(&it, "aug", &mut rng);
        assert_eq!(it.affixes.len(), 2);
        assert_eq!((it.count(Side::Prefix), it.count(Side::Suffix)), (1, 1));
        assert_eq!(check(&it, cur("aug"), &[]), Err(Blocked::NoOpenAffix(None)));
        assert!(check(&it, cur("transmute"), &[]).is_err());
        let mut it = run(&it, "regal", &mut rng);
        assert_eq!(it.rarity, Rarity::Rare);
        assert_eq!(it.affixes.len(), 3);
        while it.affixes.len() < 6 {
            it = run(&it, "exalt", &mut rng);
        }
        assert_eq!((it.count(Side::Prefix), it.count(Side::Suffix)), (3, 3));
        assert_eq!(check(&it, cur("exalt"), &[]), Err(Blocked::NoOpenAffix(None)));
        // No two modifiers share a group.
        let groups = it.taken_groups();
        let mut uniq = groups.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), groups.len());
    }

    #[test]
    fn alchemy_gives_four_and_chaos_swaps_one() {
        let mut rng = Rng::new(5);
        let it = rare(&mut rng);
        assert_eq!(it.rarity, Rarity::Rare);
        assert_eq!(it.affixes.len(), 4);
        let out = apply(&it, cur("chaos"), &[], &mut rng).unwrap();
        assert_eq!(out.item.affixes.len(), 4);
        assert_eq!(out.events.iter().filter(|e| matches!(e, Event::Removed(_))).count(), 1);
        assert_eq!(out.events.iter().filter(|e| matches!(e, Event::Added(_))).count(), 1);
        // Alchemy on a Rare is not allowed.
        assert!(check(&it, cur("alch"), &[]).is_err());
    }

    #[test]
    fn annul_respects_fractured() {
        let mut rng = Rng::new(11);
        let mut it = rare(&mut rng);
        for m in &mut it.affixes {
            m.fractured = true;
        }
        assert_eq!(check(&it, cur("annul"), &[]), Err(Blocked::NothingToRemove));
        assert_eq!(check(&it, cur("chaos"), &[]), Err(Blocked::NothingToRemove));
        it.affixes[0].fractured = false;
        let before = it.affixes.clone();
        let out = apply(&it, cur("annul"), &[], &mut rng).unwrap();
        assert_eq!(out.item.affixes.len(), 3);
        assert_eq!(out.events, vec![Event::Removed(before[0].clone())]);
    }

    #[test]
    fn greater_and_perfect_floors() {
        let low = base("Rusted Cuirass", 40);
        assert_eq!(
            check(&low, cur("greater_transmute"), &[]),
            Err(Blocked::ItemLevelTooLow { need: 44 })
        );
        assert_eq!(
            check(&low, cur("perfect_transmute"), &[]),
            Err(Blocked::ItemLevelTooLow { need: 70 })
        );
        let mut rng = Rng::new(3);
        let it = base("Rusted Cuirass", 82);
        for _ in 0..30 {
            let out = run(&it, "perfect_transmute", &mut rng);
            let m = &out.affixes[0];
            let pool = base_pool(it.base);
            let fam = pool.family_of(m.id.unwrap()).unwrap();
            let best = data().m(fam.at_ilvl(82).next().unwrap()).level;
            assert!(
                m.level() >= 70 || m.level() == best,
                "{} {}",
                data().m(m.id.unwrap()).id,
                m.level()
            );
        }
    }

    #[test]
    fn divine_rerolls_values_not_fractured() {
        let mut rng = Rng::new(8);
        let mut it = rare(&mut rng);
        it.affixes[0].fractured = true;
        let locked = it.affixes[0].clone();
        let mut changed = false;
        for _ in 0..10 {
            let out = run(&it, "divine", &mut rng);
            assert_eq!(out.affixes[0], locked);
            assert_eq!(out.affixes.len(), it.affixes.len());
            changed |= out.affixes != it.affixes;
            for (a, b) in out.affixes.iter().zip(&it.affixes) {
                assert_eq!(a.id, b.id);
            }
        }
        assert!(changed);
        assert_eq!(
            check(&base("Rusted Cuirass", 1), cur("divine"), &[]),
            Err(Blocked::NothingToReroll)
        );
    }

    #[test]
    fn fracturing_needs_four() {
        let mut rng = Rng::new(21);
        let mut it = rare(&mut rng);
        assert!(check(&it, cur("fracturing"), &[]).is_ok());
        it.affixes.pop();
        assert_eq!(
            check(&it, cur("fracturing"), &[]),
            Err(Blocked::NeedFracturable { have: 3, need: 4 })
        );
        let it = run(&it, "exalt", &mut rng);
        let out = run(&it, "fracturing", &mut rng);
        assert_eq!(out.affixes.iter().filter(|m| m.fractured).count(), 1);
        assert_eq!(check(&out, cur("fracturing"), &[]), Err(Blocked::AlreadyFractured));
    }

    #[test]
    fn vaal_corrupts_and_blocks() {
        let mut rng = Rng::new(2);
        let it = rare(&mut rng);
        let out = run(&it, "vaal", &mut rng);
        assert!(out.corrupted);
        for c in &rules().currencies {
            assert_eq!(check(&out, cur(&c.id), &[]), Err(Blocked::Corrupted), "{}", c.id);
        }
    }

    #[test]
    fn omens_steer_sides() {
        let mut rng = Rng::new(17);
        let it = rare(&mut rng);
        let p = [omen("sinistral_exaltation")];
        if it.open(Side::Prefix) > 0 {
            let out = apply(&it, cur("exalt"), &p, &mut rng).unwrap();
            assert_eq!(out.omens_used, vec![p[0]]);
            let added: Vec<_> = out
                .events
                .iter()
                .filter_map(|e| match e {
                    Event::Added(m) => Some(m.side),
                    _ => None,
                })
                .collect();
            assert_eq!(added, vec![Some(Side::Prefix)]);
        }
        // Erasure: Chaos removes only suffixes.
        let out = apply(&it, cur("chaos"), &[omen("dextral_erasure")], &mut rng).unwrap();
        let removed: Vec<_> = out
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Removed(m) => Some(m.side),
                _ => None,
            })
            .collect();
        assert_eq!(removed, vec![Some(Side::Suffix)]);
        // Omens for other currencies are ignored.
        let out = apply(&it, cur("annul"), &[omen("whittling")], &mut rng).unwrap();
        assert!(out.omens_used.is_empty());
        // Greater Exaltation adds two.
        let mut two = base("Rusted Cuirass", 82);
        two = run(&two, "transmute", &mut rng);
        two = run(&two, "regal", &mut rng);
        let out = apply(&two, cur("exalt"), &[omen("greater_exaltation")], &mut rng).unwrap();
        assert_eq!(out.item.affixes.len(), two.affixes.len() + 2);
        // Whittling removes the lowest level modifier.
        let out = apply(&it, cur("chaos"), &[omen("whittling")], &mut rng).unwrap();
        let min = it.affixes.iter().map(|m| m.level()).min().unwrap();
        let removed_level = out.events.iter().find_map(|e| match e {
            Event::Removed(m) => Some(m.level()),
            _ => None,
        });
        assert_eq!(removed_level, Some(min));
    }

    #[test]
    fn essences_upgrade_magic_and_swap_on_rare() {
        let d = data();
        let mut rng = Rng::new(4);
        let body = d.essences.iter().position(|e| e.name == "Essence of the Body").unwrap();
        let it = base("Rusted Cuirass", 82);
        assert_eq!(
            check(&it, Action::Essence(body), &[]),
            Err(Blocked::NeedRarity(&[Rarity::Magic]))
        );
        let magic = run(&it, "transmute", &mut rng);
        let out = apply(&magic, Action::Essence(body), &[], &mut rng);
        match out {
            Ok(out) => {
                assert_eq!(out.item.rarity, Rarity::Rare);
                let life = d.essences[body].mod_for_class("Body Armour").unwrap();
                assert!(out.item.affixes.iter().any(|m| m.id == Some(life)));
            }
            // The magic modifier may already be a life modifier.
            Err(e) => assert_eq!(e, Blocked::GroupTaken),
        }
        // A ring essence has no body armour modifier.
        let ring_only = d
            .essences
            .iter()
            .position(|e| !e.mods.contains_key("Body Armour"))
            .unwrap();
        assert_eq!(
            check(&magic, Action::Essence(ring_only), &[]),
            Err(Blocked::EssenceNotForClass)
        );
        // Perfect essence: Rare only, one out, one in.
        let perfect = d
            .essences
            .iter()
            .position(|e| e.swaps() && e.mods.contains_key("Body Armour"))
            .unwrap();
        let mut full = rare(&mut rng);
        while full.affixes.len() < 6 {
            full = run(&full, "exalt", &mut rng);
        }
        let g = d.essences[perfect].mod_for_class("Body Armour").unwrap();
        if !full.group_taken(g) {
            let out = apply(&full, Action::Essence(perfect), &[], &mut rng).unwrap();
            assert_eq!(out.item.affixes.len(), 6);
            assert!(out.item.affixes.iter().any(|m| m.id == Some(g)));
            let side = d.m(g).kind.side();
            let removed = out.events.iter().find_map(|e| match e {
                Event::Removed(m) => Some(m.side),
                _ => None,
            });
            assert_eq!(removed, Some(side));
        }
    }

    #[test]
    fn preview_matches_candidates() {
        let mut rng = Rng::new(31);
        let it = rare(&mut rng);
        let pv = preview(&it, cur("exalt"), &[]).unwrap();
        let c = candidates(&it, Draw::default());
        assert_eq!(pv.adds.as_ref().unwrap().total, c.len());
        assert_eq!(pv.add_count, 1);
        let pv = preview(&it, cur("chaos"), &[]).unwrap();
        assert_eq!(pv.removes_from, Some(4));
        assert!(pv.adds.unwrap().total > 0);
        assert!(preview(&it, cur("annul"), &[]).unwrap().adds.is_none());
        assert!(
            candidates(&it, Draw::default())
                .iter()
                .all(|&m| data().m(m).kind == ModKind::Prefix || data().m(m).kind == ModKind::Suffix)
        );
    }

    #[test]
    fn seeded_runs_repeat() {
        let script = [
            "transmute",
            "aug",
            "regal",
            "exalt",
            "chaos",
            "annul",
            "exalt",
            "divine",
        ];
        let go = |seed| {
            let mut rng = Rng::new(seed);
            let mut it = base("Ruby Ring", 75);
            for a in script {
                if let Ok(o) = apply(&it, cur(a), &[], &mut rng) {
                    it = o.item;
                }
            }
            it
        };
        assert_eq!(go(1234), go(1234));
        assert_ne!(go(1234), go(4321));
    }
}
