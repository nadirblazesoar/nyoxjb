//! Build comparison: the user's build against a target build, as a practical guide
//! to move toward the target — key numbers with deltas, skills gem by gem, gear by
//! slot (mods the target item has that the user's lacks), the passive tree split into
//! shared / take / refund nodes, a "how close" score per area and a prioritised list
//! of next steps.
//!
//! Everything is computed from the two parsed builds: Path of Building's own numbers
//! (no damage is recalculated here) and the bundled passive tree data. The scores are
//! heuristics meant to show progress, not a game fact.

use std::collections::{HashMap, HashSet};

use crate::data::{NodeKind, PassiveTree, passive_tree};
use crate::model::{Attribute, Character, Gem, Item, ModKind, Rarity, SkillGroup, WeaponSets};

/// Resistance cap without extra maximum resistance.
pub const RES_CAP: f64 = 75.0;

// ---------------------------------------------------------------------------
// Key numbers
// ---------------------------------------------------------------------------

/// A number both builds are compared on (higher is better for all of them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatKey {
    Life,
    EnergyShield,
    Mana,
    Spirit,
    Ehp,
    Armour,
    Evasion,
    FireRes,
    ColdRes,
    LightningRes,
    ChaosRes,
    /// The main skill's DPS (Path of Building's selected skill, else the best one).
    Dps,
    Str,
    Dex,
    Int,
}

impl StatKey {
    pub const ALL: [StatKey; 15] = [
        Self::Life,
        Self::EnergyShield,
        Self::Mana,
        Self::Spirit,
        Self::Ehp,
        Self::Armour,
        Self::Evasion,
        Self::FireRes,
        Self::ColdRes,
        Self::LightningRes,
        Self::ChaosRes,
        Self::Dps,
        Self::Str,
        Self::Dex,
        Self::Int,
    ];

    pub fn is_resist(self) -> bool {
        matches!(
            self,
            Self::FireRes | Self::ColdRes | Self::LightningRes | Self::ChaosRes
        )
    }

    /// The build's value (`None` when the source has no such number).
    pub fn value(self, ch: &Character) -> Option<f64> {
        let st = &ch.stats;
        let v = match self {
            Self::Life => st.life,
            Self::EnergyShield => st.energy_shield,
            Self::Mana => st.mana,
            Self::Spirit => st.spirit,
            Self::Ehp => st.get("TotalEHP"),
            Self::Armour => st.armour,
            Self::Evasion => st.evasion,
            Self::FireRes => st.fire_res,
            Self::ColdRes => st.cold_res,
            Self::LightningRes => st.lightning_res,
            Self::ChaosRes => st.chaos_res,
            Self::Dps => main_dps(ch),
            Self::Str => st.get("Str").or(st.get("str")),
            Self::Dex => st.get("Dex").or(st.get("dex")),
            Self::Int => st.get("Int").or(st.get("int")),
        };
        v.filter(|v| v.is_finite())
    }
}

/// One key number of both builds.
#[derive(Debug, Clone, PartialEq)]
pub struct StatDelta {
    pub key: StatKey,
    pub mine: Option<f64>,
    pub target: Option<f64>,
}

impl StatDelta {
    /// `mine - target` (negative = behind the target).
    pub fn delta(&self) -> Option<f64> {
        Some(self.mine? - self.target?)
    }

    /// How far toward the target the build is, 0..1 (`None` when the target has no
    /// positive number to reach). Resistances count up to the cap only.
    pub fn progress(&self) -> Option<f64> {
        let mut target = self.target.filter(|t| *t > 0.0)?;
        let mut mine = self.mine.unwrap_or(0.0).max(0.0);
        if self.key.is_resist() && self.key != StatKey::ChaosRes {
            target = target.min(RES_CAP);
            mine = mine.min(RES_CAP);
        }
        Some((mine / target).clamp(0.0, 1.0))
    }
}

/// The main skill: Path of Building's selected group, else the one with the best DPS.
pub fn main_group(ch: &Character) -> Option<&SkillGroup> {
    ch.skills
        .iter()
        .find(|g| g.main_skill)
        .or_else(|| ch.top_dps().map(|(i, _)| &ch.skills[i]))
        .or(ch.skills.first())
}

/// The main skill's name (its active gem).
pub fn main_skill_name(ch: &Character) -> Option<&str> {
    main_group(ch).and_then(SkillGroup::main).map(|g| g.name.as_str())
}

fn main_dps(ch: &Character) -> Option<f64> {
    let g = main_group(ch)?;
    g.calc
        .as_ref()
        .and_then(|c| c.combined)
        .or(g.best_dps().map(|d| d.dps))
        .filter(|v| *v > 0.0)
}

// ---------------------------------------------------------------------------
// Skills
// ---------------------------------------------------------------------------

/// A support gem in a compared skill.
#[derive(Debug, Clone, PartialEq, Eq, Copy)]
pub enum GemState {
    /// Both builds use it.
    Shared,
    /// Only the target uses it: add it.
    Missing,
    /// Only the user's build uses it.
    Extra,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GemDiff {
    pub name: String,
    pub state: GemState,
    pub mine: Option<Gem>,
    pub target: Option<Gem>,
}

impl GemDiff {
    /// The target's level is higher than the user's.
    pub fn level_behind(&self) -> Option<(u32, u32)> {
        let (m, t) = (self.mine.as_ref()?.level?, self.target.as_ref()?.level?);
        (t > m).then_some((m, t))
    }

    /// The target's quality is higher than the user's (by 5 % or more).
    pub fn quality_behind(&self) -> Option<(u32, u32)> {
        let m = self.mine.as_ref()?.quality.unwrap_or(0);
        let t = self.target.as_ref()?.quality?;
        (t >= m + 5).then_some((m, t))
    }
}

/// One skill (socket group) of either build, matched by its active gem.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillDiff {
    /// The active gem's name.
    pub name: String,
    /// Index into the target's / the user's `skills`.
    pub target: Option<usize>,
    pub mine: Option<usize>,
    /// The active gem itself (level / quality of both).
    pub active: GemDiff,
    /// Supports (and further gems of the group), target order first.
    pub supports: Vec<GemDiff>,
    /// The target's main skill.
    pub main: bool,
    /// Weapon sets the group is enabled in, in the user's / the target's build.
    pub sets_mine: Option<WeaponSets>,
    pub sets_target: Option<WeaponSets>,
}

impl SkillDiff {
    pub fn missing(&self) -> impl Iterator<Item = &GemDiff> {
        self.supports.iter().filter(|g| g.state == GemState::Missing)
    }

    /// Both builds use the skill, on different weapon sets (of the two every build has).
    pub fn sets_differ(&self) -> bool {
        match (self.sets_mine, self.sets_target) {
            (Some(m), Some(t)) => m.sets(2) != t.sets(2),
            _ => false,
        }
    }
}

fn key(name: &str) -> String {
    name.trim().trim_end_matches(" Support").to_lowercase()
}

fn diff_skills(mine: &Character, target: &Character) -> Vec<SkillDiff> {
    let main_t = main_group(target).map(|g| g as *const SkillGroup);
    let by_name = |ch: &Character| -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for (i, g) in ch.skills.iter().enumerate() {
            if let Some(a) = g.main() {
                m.entry(key(&a.name)).or_insert(i);
            }
        }
        m
    };
    let mine_idx = by_name(mine);
    let mut used = HashSet::new();
    let mut out = Vec::new();
    // Target skills, the main skill first.
    let mut order: Vec<usize> = (0..target.skills.len()).collect();
    order.sort_by_key(|i| Some(&target.skills[*i] as *const SkillGroup) != main_t);
    for ti in order {
        let tg = &target.skills[ti];
        let Some(ta) = tg.main() else {
            continue;
        };
        let mi = mine_idx.get(&key(&ta.name)).copied().filter(|i| !used.contains(i));
        if let Some(i) = mi {
            used.insert(i);
        }
        let mg = mi.map(|i| &mine.skills[i]);
        let mut supports = Vec::new();
        let mine_sup: Vec<&Gem> = mg.map(|g| g.supports().collect()).unwrap_or_default();
        for s in tg.supports() {
            let m = mine_sup.iter().find(|m| key(&m.name) == key(&s.name));
            supports.push(GemDiff {
                name: s.name.clone(),
                state: if m.is_some() {
                    GemState::Shared
                } else {
                    GemState::Missing
                },
                mine: m.map(|g| (*g).clone()),
                target: Some(s.clone()),
            });
        }
        for m in &mine_sup {
            if !tg.supports().any(|s| key(&s.name) == key(&m.name)) {
                supports.push(GemDiff {
                    name: m.name.clone(),
                    state: GemState::Extra,
                    mine: Some((*m).clone()),
                    target: None,
                });
            }
        }
        let ma = mg.and_then(SkillGroup::main);
        out.push(SkillDiff {
            name: ta.name.clone(),
            target: Some(ti),
            mine: mi,
            active: GemDiff {
                name: ta.name.clone(),
                state: if ma.is_some() {
                    GemState::Shared
                } else {
                    GemState::Missing
                },
                mine: ma.cloned(),
                target: Some(ta.clone()),
            },
            supports,
            main: Some(tg as *const SkillGroup) == main_t,
            sets_mine: mg.map(|g| g.weapon_sets),
            sets_target: Some(tg.weapon_sets),
        });
    }
    // Skills only the user's build has.
    for (i, g) in mine.skills.iter().enumerate() {
        if used.contains(&i) {
            continue;
        }
        let Some(a) = g.main() else {
            continue;
        };
        out.push(SkillDiff {
            name: a.name.clone(),
            target: None,
            mine: Some(i),
            active: GemDiff {
                name: a.name.clone(),
                state: GemState::Extra,
                mine: Some(a.clone()),
                target: None,
            },
            supports: g
                .supports()
                .map(|s| GemDiff {
                    name: s.name.clone(),
                    state: GemState::Extra,
                    mine: Some(s.clone()),
                    target: None,
                })
                .collect(),
            main: false,
            sets_mine: Some(g.weapon_sets),
            sets_target: None,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Gear
// ---------------------------------------------------------------------------

/// A target item's mod the user's item lacks or rolls lower.
#[derive(Debug, Clone, PartialEq)]
pub struct ModDiff {
    pub kind: ModKind,
    /// The target's line.
    pub text: String,
    /// The line with numbers replaced by `#` (how mods are matched).
    pub template: String,
    /// The user's line of the same mod, when it has one.
    pub mine_text: Option<String>,
}

/// One equipment slot of both builds.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotDiff {
    /// Item slot id (`Helm`, `Ring2`, …).
    pub slot: String,
    pub mine: Option<Item>,
    pub target: Option<Item>,
    /// Target mods the user's item does not have.
    pub missing: Vec<ModDiff>,
    /// Target mods the user's item has with a clearly lower roll.
    pub lower: Vec<ModDiff>,
    /// Target mods the user's item has with about the same roll or a better one.
    pub have: Vec<ModDiff>,
    /// Target mods matched (any roll).
    pub matched: usize,
    /// The same unique on both sides.
    pub same_unique: bool,
    /// How close the user's item is, 0..1.
    pub score: f32,
}

/// Equipment slots compared, in paper-doll order.
const GEAR_SLOTS: [&str; 12] = [
    "Weapon",
    "Offhand",
    "Weapon2",
    "Offhand2",
    "Helm",
    "BodyArmour",
    "Gloves",
    "Boots",
    "Belt",
    "Amulet",
    "Ring",
    "Ring2",
];

/// A mod line → (template with `#` for each number, the numbers).
/// `+92 to maximum Life` → (`+# to maximum Life`, [92]).
pub fn mod_template(text: &str) -> (String, Vec<f64>) {
    let mut out = String::with_capacity(text.len());
    let mut nums = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut String, nums: &mut Vec<f64>| {
        if !cur.is_empty() {
            if let Ok(v) = cur.parse::<f64>() {
                nums.push(v);
            }
            out.push('#');
            cur.clear();
        }
    };
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let digit_follows = chars.get(i + 1).is_some_and(char::is_ascii_digit);
        if c.is_ascii_digit() || (c == '.' && !cur.is_empty() && digit_follows) {
            cur.push(c);
        } else {
            flush(&mut cur, &mut out, &mut nums);
            out.push(c);
        }
    }
    flush(&mut cur, &mut out, &mut nums);
    (out.trim().to_lowercase(), nums)
}

fn magnitude(nums: &[f64]) -> Option<f64> {
    (!nums.is_empty()).then(|| nums.iter().sum::<f64>() / nums.len() as f64)
}

fn diff_slot(slot: &str, mine: Option<&Item>, target: Option<&Item>) -> SlotDiff {
    let mut d = SlotDiff {
        slot: slot.to_owned(),
        mine: mine.cloned(),
        target: target.cloned(),
        missing: Vec::new(),
        lower: Vec::new(),
        have: Vec::new(),
        matched: 0,
        same_unique: false,
        score: 1.0,
    };
    let Some(t) = target else {
        return d;
    };
    let Some(m) = mine else {
        d.score = 0.0;
        d.missing = t
            .mods
            .iter()
            .map(|(kind, text)| ModDiff {
                kind: *kind,
                text: text.clone(),
                template: mod_template(text).0,
                mine_text: None,
            })
            .collect();
        return d;
    };
    d.same_unique = t.rarity == Rarity::Unique && m.rarity == Rarity::Unique && t.name.eq_ignore_ascii_case(&m.name);
    let mut mine_mods: Vec<(String, Option<f64>, &str, bool)> = m
        .mods
        .iter()
        .map(|(_, text)| {
            let (tpl, nums) = mod_template(text);
            (tpl, magnitude(&nums), text.as_str(), false)
        })
        .collect();
    let mut credit = 0.0f32;
    for (kind, text) in &t.mods {
        let (tpl, nums) = mod_template(text);
        let tv = magnitude(&nums);
        let hit = mine_mods.iter_mut().find(|(mt, _, _, used)| !*used && *mt == tpl);
        match hit {
            Some(h) => {
                h.3 = true;
                d.matched += 1;
                let ratio = match (h.1, tv) {
                    (Some(mv), Some(tv)) if tv > 0.0 => (mv / tv).clamp(0.0, 1.0) as f32,
                    _ => 1.0,
                };
                credit += ratio;
                let diff = ModDiff {
                    kind: *kind,
                    text: text.clone(),
                    template: tpl,
                    mine_text: Some(h.2.to_owned()),
                };
                if ratio < 0.85 {
                    d.lower.push(diff);
                } else {
                    d.have.push(diff);
                }
            }
            None => d.missing.push(ModDiff {
                kind: *kind,
                text: text.clone(),
                template: tpl,
                mine_text: None,
            }),
        }
    }
    let mod_score = if t.mods.is_empty() {
        1.0
    } else {
        credit / t.mods.len() as f32
    };
    d.score = if d.same_unique {
        1.0
    } else if t.rarity == Rarity::Unique {
        // A unique is its own item: matching some of its mods is only half-way there.
        mod_score * 0.5
    } else {
        mod_score
    };
    d
}

fn diff_gear(mine: &Character, target: &Character) -> Vec<SlotDiff> {
    fn find<'a>(ch: &'a Character, slot: &str) -> Option<&'a Item> {
        ch.equipment.iter().find(|i| i.slot == slot)
    }
    let mut out: Vec<SlotDiff> = Vec::new();
    for slot in GEAR_SLOTS {
        let (m, t) = (find(mine, slot), find(target, slot));
        if m.is_none() && t.is_none() {
            continue;
        }
        out.push(diff_slot(slot, m, t));
    }
    // Rings are interchangeable: pair them the way that matches best.
    let (r1, r2) = (find(mine, "Ring"), find(mine, "Ring2"));
    let (t1, t2) = (find(target, "Ring"), find(target, "Ring2"));
    if r1.is_some() || r2.is_some() {
        let straight = diff_slot("Ring", r1, t1).score + diff_slot("Ring2", r2, t2).score;
        let swapped = diff_slot("Ring", r2, t1).score + diff_slot("Ring2", r1, t2).score;
        if swapped > straight + 1e-3 {
            for d in &mut out {
                match d.slot.as_str() {
                    "Ring" => *d = diff_slot("Ring", r2, t1),
                    "Ring2" => *d = diff_slot("Ring2", r1, t2),
                    _ => {}
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Passive tree
// ---------------------------------------------------------------------------

/// Attribute points chosen on attribute passives: Strength, Dexterity, Intelligence.
pub type AttrPoints = [u32; 3];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeDiff {
    /// Nodes both builds allocate.
    pub shared: Vec<u32>,
    /// Nodes only the target allocates.
    pub take: Vec<u32>,
    /// Nodes only the user's build allocates.
    pub refund: Vec<u32>,
    pub take_keystones: Vec<u32>,
    pub refund_keystones: Vec<u32>,
    pub take_notables: Vec<u32>,
    pub refund_notables: Vec<u32>,
    /// Ascendancy notables only the target has.
    pub take_ascendancy: Vec<u32>,
    pub refund_ascendancy: Vec<u32>,
    /// Both builds have a tree.
    pub both: bool,
    pub same_class: bool,
    pub same_ascendancy: bool,
    pub attr_mine: AttrPoints,
    pub attr_target: AttrPoints,
}

fn attr_points(tree: &PassiveTree, ch: &Character) -> AttrPoints {
    let mut out = [0; 3];
    let Some(spec) = &ch.tree else {
        return out;
    };
    let choice: HashMap<u32, Attribute> = spec.attributes.iter().copied().collect();
    for id in &spec.nodes {
        let Some(n) = tree.node(*id).filter(|n| n.kind == NodeKind::Attribute) else {
            continue;
        };
        let amount = u32::from(n.attribute_amount.max(1));
        match choice.get(id) {
            Some(Attribute::Strength) => out[0] += amount,
            Some(Attribute::Dexterity) => out[1] += amount,
            Some(Attribute::Intelligence) => out[2] += amount,
            None => {}
        }
    }
    out
}

/// Base class of a build (`Witch`), from the class field or the tree.
fn base_class(tree: &PassiveTree, ch: &Character) -> String {
    if !ch.base_class.is_empty() {
        return ch.base_class.to_lowercase();
    }
    if let Some(c) = ch.tree.as_ref().and_then(|s| tree.class(s.class_id)) {
        return c.name.to_lowercase();
    }
    match tree.find_ascendancy(&ch.class) {
        Some((c, _, _)) => c.name.to_lowercase(),
        None => ch.class.to_lowercase(),
    }
}

fn diff_tree_with(tree: &PassiveTree, mine: &Character, target: &Character) -> TreeDiff {
    let nodes = |ch: &Character| -> HashSet<u32> {
        ch.tree
            .as_ref()
            .map(|s| s.nodes.iter().copied().collect())
            .unwrap_or_default()
    };
    let (m, t) = (nodes(mine), nodes(target));
    let mut d = TreeDiff {
        both: !m.is_empty() && !t.is_empty(),
        same_class: base_class(tree, mine) == base_class(tree, target),
        same_ascendancy: mine.class.eq_ignore_ascii_case(&target.class),
        attr_mine: attr_points(tree, mine),
        attr_target: attr_points(tree, target),
        ..Default::default()
    };
    let counted = |id: &u32| {
        tree.node(*id)
            .is_none_or(|n| !matches!(n.kind, NodeKind::ClassStart | NodeKind::AscendancyStart))
    };
    let sorted = |set: Vec<u32>| {
        let mut v: Vec<u32> = set.into_iter().filter(counted).collect();
        v.sort_unstable();
        v
    };
    d.shared = sorted(m.intersection(&t).copied().collect());
    d.take = sorted(t.difference(&m).copied().collect());
    d.refund = sorted(m.difference(&t).copied().collect());
    let classify = |ids: &[u32], keystones: &mut Vec<u32>, notables: &mut Vec<u32>, asc: &mut Vec<u32>| {
        for id in ids {
            let Some(n) = tree.node(*id) else {
                continue;
            };
            match (n.kind, n.ascendancy > 0) {
                (NodeKind::Notable, true) => asc.push(*id),
                (NodeKind::Keystone, _) => keystones.push(*id),
                (NodeKind::Notable, false) => notables.push(*id),
                _ => {}
            }
        }
    };
    classify(
        &d.take,
        &mut d.take_keystones,
        &mut d.take_notables,
        &mut d.take_ascendancy,
    );
    classify(
        &d.refund,
        &mut d.refund_keystones,
        &mut d.refund_notables,
        &mut d.refund_ascendancy,
    );
    d
}

// ---------------------------------------------------------------------------
// Next steps
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    Low,
    Medium,
    High,
}

/// One thing to do to get closer to the target.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The target uses another ascendancy of the same class.
    Ascendancy {
        target: String,
    },
    /// A resistance is below the cap and below the target's.
    Resist {
        key: StatKey,
        mine: f64,
        target: f64,
    },
    /// Life / energy shield / spirit / … clearly below the target's.
    Stat {
        key: StatKey,
        mine: f64,
        target: f64,
    },
    /// An active skill the target uses and the user's build does not.
    AddSkill {
        skill: String,
        main: bool,
    },
    AddSupport {
        skill: String,
        support: String,
        main: bool,
    },
    /// A support the target does not use in that skill.
    RemoveSupport {
        skill: String,
        support: String,
    },
    GemLevel {
        gem: String,
        mine: u32,
        target: u32,
    },
    GemQuality {
        gem: String,
        mine: u32,
        target: u32,
    },
    /// A skill both builds use, enabled on other weapon sets in the target
    /// (`sets`: the target's sets, 1 = I, 2 = II).
    WeaponSets {
        skill: String,
        sets: Vec<u8>,
    },
    /// A keystone / notable to allocate (`take`) or to refund.
    Keystone {
        node: u32,
        take: bool,
    },
    Notable {
        node: u32,
        take: bool,
        ascendancy: bool,
    },
    /// The remaining small passives (counts).
    Passives {
        take: usize,
        refund: usize,
    },
    /// The target's unique the user's build lacks.
    Unique {
        slot: String,
        name: String,
    },
    /// A slot whose item is far from the target's.
    Gear {
        slot: String,
        missing: usize,
        score: f32,
    },
    Level {
        mine: u32,
        target: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct NextStep {
    pub step: Step,
    pub priority: Priority,
    /// Stable id (to remember a step as done).
    pub id: String,
}

impl Step {
    /// Order of the step kinds within a priority (most actionable first).
    fn rank(&self) -> u8 {
        match self {
            Self::Ascendancy { .. } => 0,
            Self::Resist { .. } => 1,
            Self::AddSupport { .. } => 2,
            Self::AddSkill { .. } => 3,
            Self::Keystone { .. } => 4,
            Self::Unique { .. } => 5,
            Self::Gear { .. } => 6,
            Self::Stat { .. } => 7,
            Self::GemLevel { .. } => 8,
            Self::Notable { .. } => 9,
            Self::WeaponSets { .. } => 10,
            Self::GemQuality { .. } => 11,
            Self::RemoveSupport { .. } => 12,
            Self::Passives { .. } => 13,
            Self::Level { .. } => 14,
        }
    }

    fn id(&self) -> String {
        match self {
            Self::Ascendancy { target } => format!("asc:{target}"),
            Self::Resist { key, .. } | Self::Stat { key, .. } => format!("stat:{key:?}"),
            Self::AddSkill { skill, .. } => format!("skill:{}", key(skill)),
            Self::AddSupport { skill, support, .. } => format!("sup:{}:{}", key(skill), key(support)),
            Self::RemoveSupport { skill, support } => format!("unsup:{}:{}", key(skill), key(support)),
            Self::GemLevel { gem, .. } => format!("lvl:{}", key(gem)),
            Self::GemQuality { gem, .. } => format!("q:{}", key(gem)),
            Self::WeaponSets { skill, .. } => format!("sets:{}", key(skill)),
            Self::Keystone { node, take } | Self::Notable { node, take, .. } => {
                format!("{}:{node}", if *take { "take" } else { "refund" })
            }
            Self::Passives { .. } => "passives".into(),
            Self::Unique { slot, .. } => format!("unique:{slot}"),
            Self::Gear { slot, .. } => format!("gear:{slot}"),
            Self::Level { .. } => "level".into(),
        }
    }
}

fn steps(
    mine: &Character,
    target: &Character,
    stats: &[StatDelta],
    skills: &[SkillDiff],
    gear: &[SlotDiff],
    tree: &TreeDiff,
) -> Vec<NextStep> {
    let mut out: Vec<(Step, Priority)> = Vec::new();
    if tree.same_class && !tree.same_ascendancy && !target.class.is_empty() {
        out.push((
            Step::Ascendancy {
                target: target.class.clone(),
            },
            Priority::High,
        ));
    }
    for s in stats {
        let (Some(m), Some(t)) = (s.mine, s.target) else {
            continue;
        };
        if s.key.is_resist() {
            let cap = if s.key == StatKey::ChaosRes { t } else { t.min(RES_CAP) };
            if m < cap - 0.5 {
                let p = if s.key == StatKey::ChaosRes {
                    Priority::Medium
                } else {
                    Priority::High
                };
                out.push((
                    Step::Resist {
                        key: s.key,
                        mine: m,
                        target: t,
                    },
                    p,
                ));
            }
            continue;
        }
        let pool = matches!(
            s.key,
            StatKey::Life | StatKey::EnergyShield | StatKey::Spirit | StatKey::Ehp
        );
        // A pool the target relies on (not the 1 life of a CI build).
        if pool && t >= 20.0 && m < t * 0.9 {
            out.push((
                Step::Stat {
                    key: s.key,
                    mine: m,
                    target: t,
                },
                Priority::Medium,
            ));
        }
    }
    for sk in skills.iter().filter(|s| s.target.is_some()) {
        if sk.mine.is_none() {
            out.push((
                Step::AddSkill {
                    skill: sk.name.clone(),
                    main: sk.main,
                },
                if sk.main { Priority::High } else { Priority::Medium },
            ));
            continue;
        }
        for g in sk.missing() {
            out.push((
                Step::AddSupport {
                    skill: sk.name.clone(),
                    support: g.name.clone(),
                    main: sk.main,
                },
                if sk.main { Priority::High } else { Priority::Medium },
            ));
        }
        for g in std::iter::once(&sk.active).chain(sk.supports.iter()) {
            if let Some((m, t)) = g.level_behind() {
                let p = if sk.main && g.name == sk.name {
                    Priority::Medium
                } else {
                    Priority::Low
                };
                out.push((
                    Step::GemLevel {
                        gem: g.name.clone(),
                        mine: m,
                        target: t,
                    },
                    p,
                ));
            }
            if let Some((m, t)) = g.quality_behind() {
                out.push((
                    Step::GemQuality {
                        gem: g.name.clone(),
                        mine: m,
                        target: t,
                    },
                    Priority::Low,
                ));
            }
        }
        if let Some(t) = sk.sets_target.filter(|_| sk.sets_differ()) {
            out.push((
                Step::WeaponSets {
                    skill: sk.name.clone(),
                    sets: t.sets(2),
                },
                Priority::Low,
            ));
        }
        for g in sk.supports.iter().filter(|g| g.state == GemState::Extra) {
            out.push((
                Step::RemoveSupport {
                    skill: sk.name.clone(),
                    support: g.name.clone(),
                },
                Priority::Low,
            ));
        }
    }
    if tree.both {
        for &node in &tree.take_keystones {
            out.push((Step::Keystone { node, take: true }, Priority::High));
        }
        for &node in &tree.refund_keystones {
            out.push((Step::Keystone { node, take: false }, Priority::Medium));
        }
        if tree.same_ascendancy {
            for &node in &tree.take_ascendancy {
                out.push((
                    Step::Notable {
                        node,
                        take: true,
                        ascendancy: true,
                    },
                    Priority::High,
                ));
            }
            for &node in &tree.refund_ascendancy {
                out.push((
                    Step::Notable {
                        node,
                        take: false,
                        ascendancy: true,
                    },
                    Priority::Medium,
                ));
            }
        }
        for &node in &tree.take_notables {
            out.push((
                Step::Notable {
                    node,
                    take: true,
                    ascendancy: false,
                },
                Priority::Medium,
            ));
        }
        for &node in &tree.refund_notables {
            out.push((
                Step::Notable {
                    node,
                    take: false,
                    ascendancy: false,
                },
                Priority::Low,
            ));
        }
        let named = |ids: &[u32]| {
            ids.iter()
                .filter(|id| {
                    passive_tree()
                        .node(**id)
                        .is_none_or(|n| !matches!(n.kind, NodeKind::Keystone | NodeKind::Notable))
                })
                .count()
        };
        let (take, refund) = (named(&tree.take), named(&tree.refund));
        if take + refund > 0 {
            out.push((Step::Passives { take, refund }, Priority::Low));
        }
    }
    for g in gear {
        let Some(t) = &g.target else {
            continue;
        };
        if t.rarity == Rarity::Unique && !g.same_unique {
            out.push((
                Step::Unique {
                    slot: g.slot.clone(),
                    name: t.name.clone(),
                },
                Priority::Medium,
            ));
        } else if g.score < 0.7 {
            out.push((
                Step::Gear {
                    slot: g.slot.clone(),
                    missing: g.missing.len(),
                    score: g.score,
                },
                if g.score < 0.4 { Priority::Medium } else { Priority::Low },
            ));
        }
    }
    if target.level > mine.level {
        out.push((
            Step::Level {
                mine: mine.level,
                target: target.level,
            },
            Priority::Low,
        ));
    }
    // Most important first; gear slots by how far they are.
    out.sort_by(|(a, pa), (b, pb)| {
        pb.cmp(pa).then(a.rank().cmp(&b.rank())).then_with(|| match (a, b) {
            (Step::Gear { score: x, .. }, Step::Gear { score: y, .. }) => x.total_cmp(y),
            _ => std::cmp::Ordering::Equal,
        })
    });
    let mut seen = HashSet::new();
    out.into_iter()
        .filter_map(|(step, priority)| {
            let id = step.id();
            seen.insert(id.clone()).then_some(NextStep { step, priority, id })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

/// How close the user's build is to the target, 0..1 per area.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Scores {
    pub skills: f32,
    pub tree: f32,
    pub gear: f32,
    pub stats: f32,
    pub overall: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    pub stats: Vec<StatDelta>,
    pub skills: Vec<SkillDiff>,
    pub gear: Vec<SlotDiff>,
    pub tree: TreeDiff,
    pub steps: Vec<NextStep>,
    pub scores: Scores,
}

impl Comparison {
    pub fn new(mine: &Character, target: &Character) -> Self {
        Self::with_tree(passive_tree(), mine, target)
    }

    fn with_tree(tree: &PassiveTree, mine: &Character, target: &Character) -> Self {
        let stats: Vec<StatDelta> = StatKey::ALL
            .iter()
            .map(|&key| StatDelta {
                key,
                mine: key.value(mine),
                target: key.value(target),
            })
            .filter(|d| d.mine.is_some() || d.target.is_some())
            .collect();
        let skills = diff_skills(mine, target);
        let gear = diff_gear(mine, target);
        let tree_diff = diff_tree_with(tree, mine, target);
        let steps = steps(mine, target, &stats, &skills, &gear, &tree_diff);
        let scores = scores(&stats, &skills, &gear, &tree_diff);
        Self {
            stats,
            skills,
            gear,
            tree: tree_diff,
            steps,
            scores,
        }
    }

    pub fn stat(&self, key: StatKey) -> Option<&StatDelta> {
        self.stats.iter().find(|s| s.key == key)
    }
}

fn mean(values: impl Iterator<Item = (f32, f32)>) -> Option<f32> {
    let (mut sum, mut w) = (0.0, 0.0);
    for (v, k) in values {
        sum += v * k;
        w += k;
    }
    (w > 0.0).then(|| sum / w)
}

fn scores(stats: &[StatDelta], skills: &[SkillDiff], gear: &[SlotDiff], tree: &TreeDiff) -> Scores {
    // Skills: the active gem is half of a skill, its supports the other half; the
    // main skill counts double.
    let skills_score = mean(skills.iter().filter(|s| s.target.is_some()).map(|s| {
        let total = s.supports.iter().filter(|g| g.state != GemState::Extra).count();
        let have = s.supports.iter().filter(|g| g.state == GemState::Shared).count();
        let sup = if total == 0 { 1.0 } else { have as f32 / total as f32 };
        let v = if s.mine.is_some() { 0.5 + 0.5 * sup } else { 0.0 };
        (v, if s.main { 2.0 } else { 1.0 })
    }))
    .unwrap_or(1.0);
    // Tree: shared nodes out of everything that differs; refunds weigh half.
    let tree_score = if tree.both {
        let (s, t, r) = (
            tree.shared.len() as f32,
            tree.take.len() as f32,
            tree.refund.len() as f32,
        );
        if s + t + r > 0.0 { s / (s + t + 0.5 * r) } else { 1.0 }
    } else {
        0.0
    };
    let gear_score = mean(gear.iter().filter(|g| g.target.is_some()).map(|g| (g.score, 1.0))).unwrap_or(1.0);
    // Stats: defences and damage only (attributes follow the gear and tree).
    let stats_score = mean(
        stats
            .iter()
            .filter(|s| !matches!(s.key, StatKey::Str | StatKey::Dex | StatKey::Int | StatKey::Mana))
            .filter_map(|s| {
                s.progress()
                    .map(|p| (p as f32, if s.key == StatKey::Dps { 2.0 } else { 1.0 }))
            }),
    )
    .unwrap_or(1.0);
    let overall = mean(
        [
            (skills_score, 0.3),
            (tree_score, if tree.both { 0.25 } else { 0.0 }),
            (gear_score, 0.25),
            (stats_score, 0.2),
        ]
        .into_iter(),
    )
    .unwrap_or(0.0);
    Scores {
        skills: skills_score,
        tree: tree_score,
        gear: gear_score,
        stats: stats_score,
        overall,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{SkillGroup, Stats, TreeSpec};

    fn gem(name: &str, support: bool, level: u32, quality: Option<u32>) -> Gem {
        Gem {
            name: name.into(),
            gem_id: String::new(),
            skill_id: String::new(),
            level: Some(level),
            quality,
            support,
            icon: None,
        }
    }

    fn group(gems: Vec<Gem>, main: bool) -> SkillGroup {
        SkillGroup {
            gems,
            main_skill: main,
            ..Default::default()
        }
    }

    fn item(slot: &str, rarity: Rarity, name: &str, mods: &[&str]) -> Item {
        Item {
            slot: slot.into(),
            name: name.into(),
            type_line: "Ruby Ring".into(),
            base_type: String::new(),
            rarity,
            icon: None,
            item_level: None,
            level_req: None,
            corrupted: false,
            mods: mods.iter().map(|m| (ModKind::Explicit, (*m).to_owned())).collect(),
            properties: Vec::new(),
            socketed: Vec::new(),
        }
    }

    fn character(class: &str, base: &str, level: u32) -> Character {
        Character {
            name: String::new(),
            account: String::new(),
            league: String::new(),
            class: class.into(),
            base_class: base.into(),
            level,
            equipment: Vec::new(),
            flasks: Vec::new(),
            jewels: Vec::new(),
            skills: Vec::new(),
            keystones: Vec::new(),
            passives: 0,
            tree_version: String::new(),
            tree: None,
            stats: Stats::default(),
            weapon_set: 1,
            pob_xml: None,
            notes: String::new(),
            quests: Vec::new(),
        }
    }

    #[test]
    fn templates_match_rolls() {
        assert_eq!(
            mod_template("+92 to maximum Life"),
            ("+# to maximum life".to_owned(), vec![92.0])
        );
        assert_eq!(mod_template("Adds 10 to 20.5 Fire Damage").0, "adds # to # fire damage");
        assert_eq!(mod_template("Adds 10 to 20.5 Fire Damage").1, vec![10.0, 20.5]);
        assert_eq!(mod_template("Gains 0.20 charges per Second").1, vec![0.2]);
        // A full stop after a number is not part of it.
        assert_eq!(mod_template("Lose 5.").0, "lose #.");
    }

    #[test]
    fn stat_deltas_and_progress() {
        let mut a = character("Infernalist", "Witch", 80);
        let mut b = character("Infernalist", "Witch", 90);
        a.stats.life = Some(2000.0);
        b.stats.life = Some(4000.0);
        a.stats.fire_res = Some(60.0);
        b.stats.fire_res = Some(90.0);
        let c = Comparison::new(&a, &b);
        let life = c.stat(StatKey::Life).unwrap();
        assert_eq!(life.delta(), Some(-2000.0));
        assert_eq!(life.progress(), Some(0.5));
        // Resistances count to the cap only: 60 of 75.
        assert_eq!(c.stat(StatKey::FireRes).unwrap().progress(), Some(0.8));
        assert!(c.stat(StatKey::Armour).is_none());
        assert!(c.steps.iter().any(|s| matches!(
            s.step,
            Step::Resist {
                key: StatKey::FireRes,
                ..
            }
        ) && s.priority == Priority::High));
        assert!(c.steps.iter().any(|s| s.step
            == Step::Stat {
                key: StatKey::Life,
                mine: 2000.0,
                target: 4000.0
            }));
        assert!(c.steps.iter().any(|s| s.step == Step::Level { mine: 80, target: 90 }));
    }

    #[test]
    fn skills_gem_by_gem() {
        let mut a = character("Infernalist", "Witch", 90);
        let mut b = a.clone();
        a.skills = vec![
            group(
                vec![
                    gem("Fireball", false, 18, None),
                    gem("Fire Penetration", true, 1, None),
                    gem("Pinpoint Critical", true, 1, None),
                ],
                true,
            ),
            group(vec![gem("Frost Bomb", false, 10, None)], false),
        ];
        b.skills = vec![
            group(vec![gem("Flame Wall", false, 20, None)], false),
            group(
                vec![
                    gem("Fireball", false, 20, Some(20)),
                    gem("Fire Penetration Support", true, 1, None),
                    gem("Controlled Destruction", true, 1, None),
                ],
                true,
            ),
        ];
        let c = Comparison::new(&a, &b);
        // The target's main skill comes first and is matched by name.
        let fb = &c.skills[0];
        assert!(fb.main && fb.mine == Some(0) && fb.target == Some(1));
        let states: Vec<(&str, GemState)> = fb.supports.iter().map(|g| (g.name.as_str(), g.state)).collect();
        assert_eq!(
            states,
            [
                ("Fire Penetration Support", GemState::Shared),
                ("Controlled Destruction", GemState::Missing),
                ("Pinpoint Critical", GemState::Extra),
            ]
        );
        assert_eq!(fb.active.level_behind(), Some((18, 20)));
        assert_eq!(fb.active.quality_behind(), Some((0, 20)));
        // Flame Wall is missing; Frost Bomb is only in the user's build.
        assert!(c.skills[1].mine.is_none() && c.skills[1].name == "Flame Wall");
        assert!(c.skills[2].target.is_none() && c.skills[2].name == "Frost Bomb");
        let ids: Vec<&str> = c.steps.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"sup:fireball:controlled destruction"));
        assert!(ids.contains(&"skill:flame wall"));
        assert!(ids.contains(&"lvl:fireball"));
        assert!(ids.contains(&"unsup:fireball:pinpoint critical"));
        // The main skill's missing support outranks the other skill.
        let pos = |id: &str| ids.iter().position(|i| *i == id).unwrap();
        assert!(pos("sup:fireball:controlled destruction") < pos("skill:flame wall"));
        // Fireball: active + 1 of 2 supports = 0.75, counted twice; Flame Wall 0.
        assert!((c.scores.skills - 0.5).abs() < 1e-4, "{}", c.scores.skills);
    }

    #[test]
    fn weapon_sets_per_skill() {
        let mut a = character("Infernalist", "Witch", 90);
        let mut b = a.clone();
        a.skills = vec![group(vec![gem("Fireball", false, 20, None)], true)];
        b.skills = a.skills.clone();
        b.skills[0].weapon_sets = WeaponSets::only(2);
        let c = Comparison::new(&a, &b);
        let fb = &c.skills[0];
        assert_eq!(fb.sets_mine.map(|s| s.sets(2)), Some(vec![1, 2]));
        assert_eq!(fb.sets_target.map(|s| s.sets(2)), Some(vec![2]));
        assert!(fb.sets_differ());
        let step = c.steps.iter().find(|s| s.id == "sets:fireball").unwrap();
        assert_eq!(
            step.step,
            Step::WeaponSets {
                skill: "Fireball".into(),
                sets: vec![2]
            }
        );
        // A third set does not count as a difference.
        b.skills[0].weapon_sets = WeaponSets::new(true, true, false);
        let c = Comparison::new(&a, &b);
        assert!(!c.skills[0].sets_differ() && c.steps.iter().all(|s| s.id != "sets:fireball"));
    }

    #[test]
    fn gear_by_slot_and_rings_paired() {
        let mut a = character("Infernalist", "Witch", 90);
        let mut b = a.clone();
        a.equipment = vec![
            item("Ring", Rarity::Rare, "A", &["+30% to Cold Resistance"]),
            item(
                "Ring2",
                Rarity::Rare,
                "B",
                &["+71 to maximum Life", "+28% to Fire Resistance"],
            ),
            item("Helm", Rarity::Rare, "C", &["+40 to maximum Energy Shield"]),
        ];
        b.equipment = vec![
            item(
                "Ring",
                Rarity::Rare,
                "D",
                &["+92 to maximum Life", "+40% to Fire Resistance", "+12 to Strength"],
            ),
            item("Ring2", Rarity::Rare, "E", &["+35% to Cold Resistance"]),
            item(
                "Helm",
                Rarity::Unique,
                "Crown of Eyes",
                &["+82 to maximum Energy Shield"],
            ),
        ];
        let c = Comparison::new(&a, &b);
        let ring = c.gear.iter().find(|g| g.slot == "Ring").unwrap();
        // The life ring was paired with the target's life ring.
        assert_eq!(ring.mine.as_ref().unwrap().name, "B");
        assert_eq!(ring.matched, 2);
        assert_eq!(ring.have.len() + ring.lower.len(), 2);
        assert_eq!(ring.missing.len(), 1);
        assert_eq!(ring.missing[0].text, "+12 to Strength");
        // 71 of 92 life and 28 of 40 fire res are lower rolls.
        assert_eq!(ring.lower.len(), 2);
        assert!(ring.score > 0.4 && ring.score < 0.6, "{}", ring.score);
        let helm = c.gear.iter().find(|g| g.slot == "Helm").unwrap();
        assert!(!helm.same_unique && helm.score <= 0.5);
        assert!(c.steps.iter().any(|s| s.step
            == Step::Unique {
                slot: "Helm".into(),
                name: "Crown of Eyes".into()
            }));
    }

    #[test]
    fn tree_take_and_refund() {
        let tree = passive_tree();
        let pick = |kind: NodeKind, n: usize| -> Vec<u32> {
            tree.nodes
                .iter()
                .filter(|x| x.kind == kind && x.ascendancy == 0)
                .take(n)
                .map(|x| x.id)
                .collect()
        };
        let keystones = pick(NodeKind::Keystone, 2);
        let notables = pick(NodeKind::Notable, 3);
        let small = pick(NodeKind::Normal, 4);
        let spec = |nodes: Vec<u32>| TreeSpec {
            nodes,
            ..Default::default()
        };
        let mut a = character("Infernalist", "Witch", 90);
        let mut b = a.clone();
        a.tree = Some(spec(vec![keystones[0], notables[0], notables[1], small[0], small[1]]));
        b.tree = Some(spec(vec![
            keystones[1],
            notables[0],
            notables[2],
            small[0],
            small[2],
            small[3],
        ]));
        let c = Comparison::new(&a, &b);
        let t = &c.tree;
        assert!(t.both && t.same_class && t.same_ascendancy);
        assert_eq!(t.shared.len(), 2);
        assert_eq!(t.take.len(), 4);
        assert_eq!(t.refund.len(), 3);
        assert_eq!(t.take_keystones, [keystones[1]]);
        assert_eq!(t.refund_keystones, [keystones[0]]);
        assert_eq!(t.take_notables, [notables[2]]);
        assert_eq!(t.refund_notables, [notables[1]]);
        // 2 shared / (2 + 4 + 1.5).
        assert!((c.scores.tree - 2.0 / 7.5).abs() < 1e-4);
        // A keystone to take is a high-priority step; small passives are summed up.
        let first = &c.steps[0];
        assert_eq!(
            (first.step.clone(), first.priority),
            (
                Step::Keystone {
                    node: keystones[1],
                    take: true
                },
                Priority::High
            )
        );
        assert!(c.steps.iter().any(|s| s.step == Step::Passives { take: 2, refund: 1 }));
    }

    #[test]
    fn ascendancy_and_identical_builds() {
        let a = character("Infernalist", "Witch", 90);
        let b = character("Blood Mage", "Witch", 90);
        let c = Comparison::new(&a, &b);
        assert_eq!(
            c.steps[0].step,
            Step::Ascendancy {
                target: "Blood Mage".into()
            }
        );
        // The same build: nothing to do, everything matches.
        let pob = crate::pob::parse_xml(include_str!("../../../tests/fixtures/build/pob-build.xml")).unwrap();
        let same = Comparison::new(&pob, &pob);
        assert!(same.steps.is_empty(), "{:?}", same.steps);
        assert!((same.scores.overall - 1.0).abs() < 1e-4, "{:?}", same.scores);
    }

    #[test]
    fn fixture_builds_compare() {
        let mine = crate::pob::parse_xml(include_str!("../../../tests/fixtures/build/pob-build.xml")).unwrap();
        let target = crate::pob::parse_xml(include_str!("../../../tests/fixtures/build/pob-target.xml")).unwrap();
        let c = Comparison::new(&mine, &target);
        assert!(c.scores.overall > 0.2 && c.scores.overall < 0.95, "{:?}", c.scores);
        assert!(!c.tree.take.is_empty() && !c.tree.refund.is_empty());
        assert!(
            c.steps
                .iter()
                .any(|s| matches!(s.step, Step::AddSupport { main: true, .. }))
        );
        assert!(c.gear.iter().any(|g| !g.missing.is_empty()));
        // Steps are ordered by priority.
        assert!(c.steps.windows(2).all(|w| w[0].priority >= w[1].priority));
        // The target keeps Flame Wall on weapon set I only.
        let fw = c.skills.iter().find(|k| k.name == "Flame Wall").unwrap();
        assert!(fw.sets_differ());
        assert!(c.steps.iter().any(|s| s.id == "sets:flame wall"));
    }
}
