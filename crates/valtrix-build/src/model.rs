// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Character model shown by the Build page, and the parser for poe.ninja character
//! JSON a user pastes (the app never downloads it: poe.ninja's character endpoints are
//! internal and not for third-party use).
//!
//! The JSON is what poe.ninja's own character page uses (`charModel`): the game's
//! item JSON per equipped item (`items` / `flasks` / `jewels`, each `{itemSlot,
//! itemData}`), socketed skills with their supports and poe.ninja's DPS estimates
//! (`skills`), allocated keystones, passive hashes and computed `defensiveStats`.
//! Every field is optional here: a missing or renamed field degrades the view, it
//! never fails the whole character.

use serde::Deserialize;
use serde_json::Value;

use crate::damage::Element;

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("unexpected poe.ninja response: {0}")]
    Json(#[from] serde_json::Error),
    #[error("poe.ninja response has no character")]
    NoCharacter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Gem,
    Currency,
    Other,
}

impl Rarity {
    fn from_frame(frame: Option<i64>) -> Self {
        match frame {
            Some(0) => Self::Normal,
            Some(1) => Self::Magic,
            Some(2) => Self::Rare,
            Some(3) => Self::Unique,
            Some(4) => Self::Gem,
            Some(5) => Self::Currency,
            _ => Self::Other,
        }
    }
}

/// Mod groups in the order the game shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKind {
    Enchant,
    Rune,
    Implicit,
    Fractured,
    Explicit,
    Desecrated,
    Crafted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The game's inventory slot id (`Helm`, `BodyArmour`, `Weapon`, `Ring2`, `Flask`, …).
    pub slot: String,
    /// Unique / rare name; empty for normal and magic items.
    pub name: String,
    pub type_line: String,
    pub base_type: String,
    pub rarity: Rarity,
    pub icon: Option<String>,
    pub item_level: Option<u32>,
    /// Character level needed to equip.
    pub level_req: Option<u32>,
    pub corrupted: bool,
    pub mods: Vec<(ModKind, String)>,
    /// Display lines of item properties (`Energy Shield: 312`, …).
    pub properties: Vec<String>,
    /// Socketed runes / soul cores (type lines).
    pub socketed: Vec<String>,
}

impl Item {
    /// The line shown in the item's colour: the name, or the type line when unnamed.
    pub fn title(&self) -> &str {
        if self.name.is_empty() {
            &self.type_line
        } else {
            &self.name
        }
    }

    /// Second line (base type) when the title is a name.
    pub fn subtitle(&self) -> Option<&str> {
        let base = if self.base_type.is_empty() {
            &self.type_line
        } else {
            &self.base_type
        };
        (!self.name.is_empty() && !base.is_empty()).then_some(base.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gem {
    pub name: String,
    /// PoB `gemId` (`Metadata/Items/Gems/SkillGemX`), when known.
    pub gem_id: String,
    /// PoB `skillId` / granted effect id, when known.
    pub skill_id: String,
    pub level: Option<u32>,
    pub quality: Option<u32>,
    pub support: bool,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkillDps {
    pub name: String,
    /// Hit DPS (poe.ninja's first damage number).
    pub dps: f64,
    pub dot_dps: Option<f64>,
}

/// Path of Building's numbers for the selected main skill (its `<PlayerStat>`s).
/// PoB's export has no per-element damage split: only hit DPS and the damage over
/// time parts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MainSkillCalc {
    /// `CombinedDPS` (hit + damage over time), else `TotalDPS`.
    pub combined: Option<f64>,
    /// `TotalDPS`: hit damage per second.
    pub hit: Option<f64>,
    /// `TotalDot`: the skill's own damage over time.
    pub dot: Option<f64>,
    pub ignite: Option<f64>,
    pub bleed: Option<f64>,
    pub poison: Option<f64>,
    pub average_hit: Option<f64>,
    /// Uses (attacks / casts) per second.
    pub speed: Option<f64>,
    pub crit_chance: Option<f64>,
}

/// Damage Valtrix's embedded Path of Building engine calculated for a skill group,
/// as if it were the build's main skill (same configuration, items and tree).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EngineCalc {
    /// `TotalDPS`: hit damage per second.
    pub hit: f64,
    /// `CombinedDPS`: hits, damage over time and ailments together.
    pub combined: f64,
    pub dot: f64,
    pub ignite: f64,
    pub bleed: f64,
    pub poison: f64,
    /// Minion hit DPS, for skills that summon.
    pub minion: f64,
    /// Average hit per damage type, largest first; types without damage left out.
    pub split: Vec<(Element, f64)>,
    /// The skill's other numbers.
    pub facts: SkillFacts,
}

/// What Path of Building shows about a skill besides its damage (0 = not there).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SkillFacts {
    /// Uses per second.
    pub speed: f64,
    pub crit_chance: f64,
    /// Critical damage multiplier (2.0 = 200%).
    pub crit_multi: f64,
    pub hit_chance: f64,
    /// Average damage of one use.
    pub average: f64,
    pub mana_cost: f64,
    pub life_cost: f64,
    /// Seconds.
    pub cooldown: f64,
    pub duration: f64,
    /// Area radius in metres.
    pub radius: f64,
    pub projectiles: f64,
    /// Chances per hit, %.
    pub ignite: f64,
    pub bleed: f64,
    pub poison: f64,
    pub shock: f64,
    pub freeze: f64,
    pub electrocute: f64,
}

impl EngineCalc {
    /// The skill's number: combined DPS, else hit DPS, else its minions' DPS.
    pub fn dps(&self) -> Option<f64> {
        [self.combined, self.hit, self.minion]
            .into_iter()
            .find(|v| v.is_finite() && *v > 0.0)
    }

    /// Share of the average hit per damage type (0..1), largest first.
    pub fn shares(&self) -> Vec<(Element, f64)> {
        let total: f64 = self.split.iter().map(|(_, v)| v).sum();
        if total <= 0.0 {
            return Vec::new();
        }
        self.split.iter().map(|&(e, v)| (e, v / total)).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkillGroup {
    pub gems: Vec<Gem>,
    pub dps: Vec<SkillDps>,
    /// Item slot the skill comes from (`Belt`), for item-granted skills.
    pub slot: String,
    /// User label from Path of Building.
    pub label: String,
    /// Path of Building's selected main skill (its numbers are in [`Self::calc`]).
    pub main_skill: bool,
    pub calc: Option<MainSkillCalc>,
    /// Weapon sets the group is enabled in (all when the source does not say).
    pub weapon_sets: WeaponSets,
    /// 1-based position among the `<Skill>` elements of the Path of Building skill
    /// set (0 when the build does not come from Path of Building).
    pub pob_index: usize,
    /// Numbers from the embedded Path of Building engine, once calculated.
    pub engine: Option<EngineCalc>,
}

/// Weapon sets a skill group is enabled in: Path of Building (PoE 2) keeps
/// `set1` / `set2` / `set3` per skill group (bit 0 = set I, bit 1 = set II, bit 2 = the
/// third set some builds get). See `pob::weapon_sets` for how they are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WeaponSets(u8);

impl Default for WeaponSets {
    fn default() -> Self {
        Self::ALL
    }
}

impl WeaponSets {
    pub const ALL: Self = Self(0b111);

    /// The sets that are on; none on means all (as Path of Building does).
    pub fn new(i: bool, ii: bool, iii: bool) -> Self {
        let bits = u8::from(i) | u8::from(ii) << 1 | u8::from(iii) << 2;
        if bits == 0 { Self::ALL } else { Self(bits) }
    }

    /// Only weapon set `set` (1–3).
    pub fn only(set: u8) -> Self {
        match set {
            1..=3 => Self(1 << (set - 1)),
            _ => Self::ALL,
        }
    }

    /// Whether the group is on in weapon set `set` (1–3).
    pub fn contains(self, set: u8) -> bool {
        (1..=3).contains(&set) && self.0 & (1 << (set - 1)) != 0
    }

    /// Whether the group is on in every one of the build's `count` sets (2 or 3).
    pub fn all_of(self, count: u8) -> bool {
        (1..=count).all(|s| self.contains(s))
    }

    /// The sets among the first `count` the group is on (Path of Building's
    /// `GetSocketGroupWeaponSetLabel`: a group only on a set the build lacks still names it).
    pub fn sets(self, count: u8) -> Vec<u8> {
        let within: Vec<u8> = (1..=count).filter(|s| self.contains(*s)).collect();
        if within.is_empty() {
            (1..=3).filter(|s| self.contains(*s)).collect()
        } else {
            within
        }
    }
}

impl SkillGroup {
    /// The active skill gem (first non-support).
    pub fn main(&self) -> Option<&Gem> {
        self.main_index().map(|i| &self.gems[i])
    }

    /// Every gem except [`Self::main`].
    pub fn supports(&self) -> impl Iterator<Item = &Gem> {
        let main = self.main_index();
        self.gems
            .iter()
            .enumerate()
            .filter(move |(i, _)| Some(*i) != main)
            .map(|(_, g)| g)
    }

    fn main_index(&self) -> Option<usize> {
        self.gems
            .iter()
            .position(|g| !g.support)
            .or((!self.gems.is_empty()).then_some(0))
    }

    pub fn best_dps(&self) -> Option<&SkillDps> {
        self.dps.iter().max_by(|a, b| a.dps.total_cmp(&b.dps))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Keystone {
    pub name: String,
    pub icon: Option<String>,
    pub stats: Vec<String>,
}

/// poe.ninja's computed defences (missing numbers stay `None`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub life: Option<f64>,
    pub energy_shield: Option<f64>,
    pub mana: Option<f64>,
    pub spirit: Option<f64>,
    pub ward: Option<f64>,
    pub armour: Option<f64>,
    pub evasion: Option<f64>,
    pub fire_res: Option<f64>,
    pub cold_res: Option<f64>,
    pub lightning_res: Option<f64>,
    pub chaos_res: Option<f64>,
    pub block: Option<f64>,
    pub deflect: Option<f64>,
    /// Every computed stat as the source lists it (PoB `PlayerStat` names), in order.
    pub all: Vec<(String, f64)>,
}

impl Stats {
    /// From computed stats by their Path of Building names.
    pub fn from_pairs(all: Vec<(String, f64)>) -> Self {
        let st = |k: &str| {
            all.iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| *v)
                .filter(|v| v.is_finite())
        };
        Self {
            life: st("Life"),
            energy_shield: st("EnergyShield"),
            mana: st("Mana"),
            spirit: st("Spirit"),
            ward: st("Ward"),
            armour: st("Armour"),
            evasion: st("Evasion"),
            fire_res: st("FireResist"),
            cold_res: st("ColdResist"),
            lightning_res: st("LightningResist"),
            chaos_res: st("ChaosResist"),
            block: st("EffectiveBlockChance").or(st("BlockChance")),
            deflect: st("DeflectChance"),
            all,
        }
    }

    /// A computed stat by its PoB name (`TotalEHP`, `FireMaximumHitTaken`, …).
    pub fn get(&self, name: &str) -> Option<f64> {
        self.all
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| *v)
            .filter(|v| v.is_finite())
    }
}

/// Allocated passive tree.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeSpec {
    /// Tree version (`1_0`), when known.
    pub version: String,
    /// PoB class id (0 = unknown).
    pub class_id: u32,
    /// Ascendancy id within the class (0 = none).
    pub ascendancy_id: u32,
    /// Allocated node ids.
    pub nodes: Vec<u32>,
    /// Attribute chosen on allocated "+5 to any Attribute" nodes (PoB
    /// `<Overrides><AttributeOverride strNodes dexNodes intNodes>`).
    pub attributes: Vec<(u32, Attribute)>,
    /// Passives allocated for one weapon set only: (node id, set 1–3). They are in
    /// [`Self::nodes`] as well (PoB `<Spec><WeaponSet1 nodes>`).
    pub weapon_sets: Vec<(u32, u8)>,
}

/// A quest's permanent reward, as Path of Building's configuration has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestReward {
    /// `Act 2`, `Interlude 3`.
    pub act: String,
    pub area: String,
    /// The quest or boss (`Medallion`, `Beira`).
    pub info: String,
    /// The reward's lines; empty = not taken / nothing chosen.
    pub stats: Vec<String>,
    /// The reward is a choice between options.
    pub choice: bool,
}

/// An attribute passive's choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Attribute {
    Strength,
    Dexterity,
    Intelligence,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    pub name: String,
    pub account: String,
    pub league: String,
    /// Ascendancy when there is one, else the base class.
    pub class: String,
    /// Base class (`Shadow`), when known separately from [`Self::class`].
    pub base_class: String,
    pub level: u32,
    pub equipment: Vec<Item>,
    pub flasks: Vec<Item>,
    pub jewels: Vec<Item>,
    pub skills: Vec<SkillGroup>,
    pub keystones: Vec<Keystone>,
    pub passives: usize,
    /// Passive tree version (`0_4`), when known.
    pub tree_version: String,
    pub tree: Option<TreeSpec>,
    pub stats: Stats,
    /// Active weapon set (1 or 2) when the source says; 0 = unknown.
    pub weapon_set: u8,
    /// The Path of Building XML the build was read from (for the damage engine).
    pub pob_xml: Option<std::sync::Arc<str>>,
    /// The author's notes (Path of Building's Notes tab), colour codes removed.
    pub notes: String,
    /// Quest rewards (Path of Building builds whose configuration has them).
    pub quests: Vec<QuestReward>,
}

impl Character {
    /// The highest DPS entry over all skills: (skill group index, entry).
    pub fn top_dps(&self) -> Option<(usize, &SkillDps)> {
        self.skills
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.best_dps().map(|d| (i, d)))
            .max_by(|a, b| a.1.dps.total_cmp(&b.1.dps))
    }

    /// Increased rarity of items found, summed from the worn items and jewels (Path
    /// of Building does not compute it). Flasks and charms only give it during
    /// their effect and are left out. With two weapon sets, the larger total.
    pub fn item_rarity(&self) -> f64 {
        let total = |swap: bool| -> f64 {
            self.equipment
                .iter()
                .filter(|i| matches!(i.slot.as_str(), "Weapon2" | "Offhand2") == swap || !is_weapon_slot(&i.slot))
                .chain(&self.jewels)
                .flat_map(|i| &i.mods)
                .filter_map(|(_, m)| rarity_mod(m))
                .sum()
        };
        total(false).max(total(true))
    }
}

fn is_weapon_slot(slot: &str) -> bool {
    matches!(slot, "Weapon" | "Offhand" | "Weapon2" | "Offhand2")
}

/// `15% increased Rarity of Items found` → 15 (`reduced` → negative); `None` for
/// other lines, including conditional ones (`… during Effect`).
fn rarity_mod(line: &str) -> Option<f64> {
    let l = line.trim().to_ascii_lowercase();
    let head = l.strip_suffix("rarity of items found")?.trim_end();
    let (num, sign) = match head.strip_suffix("increased") {
        Some(n) => (n, 1.0),
        None => (head.strip_suffix("reduced")?, -1.0),
    };
    let num = num.trim().strip_suffix('%')?.trim_start_matches('+');
    num.parse::<f64>().ok().map(|v| v * sign)
}

// ---------------------------------------------------------------------------
// Raw JSON
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawChar {
    name: String,
    account: String,
    league: String,
    class: String,
    level: u32,
    items: Vec<RawSlot>,
    flasks: Vec<RawSlot>,
    jewels: Vec<RawSlot>,
    skills: Vec<RawSkill>,
    keystones: Vec<RawKeystone>,
    passive_selection: Vec<Value>,
    #[serde(alias = "passiveTreeHashes")]
    hashes: Vec<Value>,
    passive_tree_name: String,
    defensive_stats: Value,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawSlot {
    item_data: RawItem,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawItem {
    name: String,
    type_line: String,
    base_type: String,
    frame_type: Option<i64>,
    icon: Option<String>,
    ilvl: Option<u32>,
    inventory_id: String,
    corrupted: bool,
    support: Option<bool>,
    enchant_mods: Vec<String>,
    rune_mods: Vec<String>,
    implicit_mods: Vec<String>,
    fractured_mods: Vec<String>,
    explicit_mods: Vec<String>,
    desecrated_mods: Vec<String>,
    crafted_mods: Vec<String>,
    properties: Vec<RawProperty>,
    socketed_items: Vec<RawItem>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawProperty {
    name: String,
    values: Vec<Value>,
    #[serde(rename = "displayMode")]
    display_mode: i64,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawSkill {
    all_gems: Vec<RawGem>,
    dps: Vec<RawDps>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawGem {
    name: String,
    level: Option<u32>,
    quality: Option<u32>,
    item_data: Option<RawItem>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct RawDps {
    name: String,
    damage: Vec<f64>,
    dps: Option<f64>,
    dot_dps: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawKeystone {
    name: String,
    icon: Option<String>,
    stats: Vec<String>,
}

/// Parses poe.ninja's character response: either `{ "charModel": {…} }` (as the
/// site's loader receives it) or the model object itself.
pub fn parse_character(text: &str) -> Result<Character, ParseError> {
    let mut v: Value = serde_json::from_str(text)?;
    if let Some(m) = v.get_mut("charModel") {
        v = m.take();
    }
    if !v.is_object() {
        return Err(ParseError::NoCharacter);
    }
    let raw: RawChar = serde_json::from_value(v)?;
    if raw.name.is_empty() && raw.items.is_empty() && raw.skills.is_empty() {
        return Err(ParseError::NoCharacter);
    }
    let stats = stats(&raw.defensive_stats);
    let hashes: Vec<u32> = raw
        .hashes
        .iter()
        .chain(raw.passive_selection.iter())
        .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
        .collect();
    let mut equipment: Vec<Item> = raw.items.into_iter().map(|s| item(s.item_data)).collect();
    equipment.sort_by_key(|i| slot_order(&i.slot));
    Ok(Character {
        name: raw.name,
        account: raw.account,
        league: raw.league,
        class: raw.class,
        level: raw.level,
        equipment,
        flasks: raw.flasks.into_iter().map(|s| item(s.item_data)).collect(),
        jewels: raw.jewels.into_iter().map(|s| item(s.item_data)).collect(),
        skills: raw
            .skills
            .into_iter()
            .map(skill)
            .filter(|s| !s.gems.is_empty())
            .collect(),
        keystones: raw
            .keystones
            .into_iter()
            .filter(|k| !k.name.is_empty())
            .map(|k| Keystone {
                name: k.name,
                icon: k.icon,
                stats: k.stats,
            })
            .collect(),
        passives: raw.passive_selection.len(),
        tree: (!hashes.is_empty()).then(|| TreeSpec {
            version: raw.passive_tree_name.clone(),
            nodes: hashes,
            ..Default::default()
        }),
        tree_version: raw.passive_tree_name,
        base_class: String::new(),
        stats,
        weapon_set: 0,
        pob_xml: None,
        notes: String::new(),
        quests: Vec::new(),
    })
}

fn item(r: RawItem) -> Item {
    let mut mods = Vec::new();
    for (kind, list) in [
        (ModKind::Enchant, r.enchant_mods),
        (ModKind::Rune, r.rune_mods),
        (ModKind::Implicit, r.implicit_mods),
        (ModKind::Fractured, r.fractured_mods),
        (ModKind::Explicit, r.explicit_mods),
        (ModKind::Desecrated, r.desecrated_mods),
        (ModKind::Crafted, r.crafted_mods),
    ] {
        mods.extend(list.into_iter().map(|m| (kind, strip_markup(&m))));
    }
    Item {
        slot: r.inventory_id,
        name: strip_markup(&r.name),
        type_line: strip_markup(&r.type_line),
        base_type: strip_markup(&r.base_type),
        rarity: Rarity::from_frame(r.frame_type),
        icon: r.icon.filter(|s| !s.is_empty()),
        item_level: r.ilvl,
        level_req: None,
        corrupted: r.corrupted,
        mods,
        properties: r.properties.iter().filter_map(property_line).collect(),
        socketed: r
            .socketed_items
            .into_iter()
            .map(|s| strip_markup(&s.type_line))
            .filter(|s| !s.is_empty())
            .collect(),
    }
}

/// `{name: "Energy Shield", values: [["312", 1]]}` → `Energy Shield: 312`;
/// `displayMode` 3 fills `{0}` placeholders in the name.
fn property_line(p: &RawProperty) -> Option<String> {
    let values: Vec<String> = p
        .values
        .iter()
        .filter_map(|v| v.get(0).and_then(Value::as_str).map(strip_markup))
        .collect();
    let name = strip_markup(&p.name);
    if name.is_empty() {
        return None;
    }
    if p.display_mode == 3 {
        let mut s = name;
        for (i, v) in values.iter().enumerate() {
            s = s.replace(&format!("{{{i}}}"), v);
        }
        return Some(s);
    }
    Some(if values.is_empty() {
        name
    } else {
        format!("{name}: {}", values.join(", "))
    })
}

fn skill(r: RawSkill) -> SkillGroup {
    SkillGroup {
        slot: String::new(),
        label: String::new(),
        main_skill: false,
        calc: None,
        weapon_sets: WeaponSets::ALL,
        pob_index: 0,
        engine: None,
        gems: r
            .all_gems
            .into_iter()
            .filter(|g| !g.name.is_empty())
            .map(|g| {
                let data = g.item_data.unwrap_or_default();
                Gem {
                    support: data.support.unwrap_or(false),
                    icon: data.icon.filter(|s| !s.is_empty()),
                    name: g.name,
                    gem_id: String::new(),
                    skill_id: String::new(),
                    level: g.level,
                    quality: g.quality.filter(|q| *q > 0),
                }
            })
            .collect(),
        dps: r
            .dps
            .into_iter()
            .filter_map(|d| {
                let dps = d.damage.first().copied().or(d.dps)?;
                (dps.is_finite() && dps > 0.0).then_some(SkillDps {
                    name: d.name,
                    dps,
                    dot_dps: d.dot_dps.filter(|v| *v > 0.0),
                })
            })
            .collect(),
    }
}

fn stats(v: &Value) -> Stats {
    let n = |k: &str| v.get(k).and_then(Value::as_f64);
    Stats {
        life: n("life"),
        energy_shield: n("energyShield"),
        mana: n("mana"),
        spirit: n("spirit"),
        ward: n("ward"),
        armour: n("armour"),
        evasion: n("evasionRating"),
        fire_res: n("fireResistance"),
        cold_res: n("coldResistance"),
        lightning_res: n("lightningResistance"),
        chaos_res: n("chaosResistance"),
        block: n("blockChance"),
        deflect: n("deflectChance"),
        all: v
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, v)| v.as_f64().map(|f| (ninja_stat_name(k), f)))
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// poe.ninja's `defensiveStats` keys → PoB `PlayerStat` names where they match.
fn ninja_stat_name(k: &str) -> String {
    match k {
        "life" => "Life",
        "energyShield" => "EnergyShield",
        "mana" => "Mana",
        "spirit" => "Spirit",
        "ward" => "Ward",
        "armour" => "Armour",
        "evasionRating" => "Evasion",
        "fireResistance" => "FireResist",
        "coldResistance" => "ColdResist",
        "lightningResistance" => "LightningResist",
        "chaosResistance" => "ChaosResist",
        "blockChance" => "EffectiveBlockChance",
        "deflectChance" => "DeflectChance",
        "strength" => "Str",
        "dexterity" => "Dex",
        "intelligence" => "Int",
        other => other,
    }
    .to_owned()
}

/// Paper-doll order for the equipment list.
pub(crate) fn slot_order(slot: &str) -> usize {
    const ORDER: [&str; 14] = [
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
        "Ring3",
        "Trinket",
    ];
    ORDER.iter().position(|s| *s == slot).unwrap_or(ORDER.len())
}

/// Removes the game's inline markup: `[Tag|Text]` → `Text`, `[Text]` → `Text`,
/// `<tag>{text}` → `text`.
pub fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '[' => {
                let mut inner = String::new();
                for c in chars.by_ref() {
                    if c == ']' {
                        break;
                    }
                    inner.push(c);
                }
                out.push_str(inner.rsplit('|').next().unwrap_or_default());
            }
            '<' => {
                // `<tag>{text}`: drop the tag, keep the text.
                for c in chars.by_ref() {
                    if c == '>' {
                        break;
                    }
                }
                if chars.peek() == Some(&'{') {
                    chars.next();
                    for c in chars.by_ref() {
                        if c == '}' {
                            break;
                        }
                        out.push(c);
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup() {
        assert_eq!(
            strip_markup("+30% to [Resistances|Fire Resistance]"),
            "+30% to Fire Resistance"
        );
        assert_eq!(strip_markup("[Spirit] +20"), "Spirit +20");
        assert_eq!(strip_markup("<unique>{Atziri's Disdain}"), "Atziri's Disdain");
        assert_eq!(strip_markup("plain"), "plain");
    }

    #[test]
    fn synthetic_fixture() {
        let c = parse_character(include_str!("../../../tests/fixtures/build/ninja-character.json")).unwrap();
        assert_eq!(
            (c.name.as_str(), c.class.as_str(), c.level),
            ("ExampleChar", "Infernalist", 92)
        );
        assert_eq!(c.equipment.len(), 10);
        // Paper-doll order: weapon first, offhand second.
        assert_eq!(c.equipment[0].slot, "Weapon");
        assert_eq!(c.equipment[1].slot, "Offhand");
        let helm = c.equipment.iter().find(|i| i.slot == "Helm").unwrap();
        assert_eq!(helm.rarity, Rarity::Unique);
        assert_eq!(helm.title(), "Crown of Eyes");
        assert_eq!(helm.subtitle(), Some("Hubris Circlet"));
        assert!(
            helm.mods
                .contains(&(ModKind::Explicit, "+18% to all Elemental Resistances".into()))
        );
        assert_eq!(helm.mods[0].0, ModKind::Rune);
        assert_eq!(helm.socketed, ["Greater Desert Rune"]);
        assert_eq!(helm.properties, ["Energy Shield: 248"]);
        let flask = &c.flasks[0];
        assert_eq!(
            (flask.title(), flask.subtitle()),
            ("Ultimate Life Flask of the Opulent", None)
        );
        assert_eq!(c.skills.len(), 5);
        let fb = &c.skills[0];
        assert_eq!(fb.main().unwrap().name, "Fireball");
        assert_eq!(fb.supports().count(), 5);
        assert_eq!(c.top_dps().map(|(i, d)| (i, d.dps)), Some((0, 412_880.0)));
        assert_eq!(c.stats.energy_shield, Some(8412.0));
        assert_eq!(c.stats.chaos_res, Some(100.0));
        assert_eq!(c.keystones.len(), 3);
        assert_eq!(c.passives, 118);
    }

    #[test]
    fn item_rarity_from_gear() {
        assert_eq!(rarity_mod("15% increased Rarity of Items found"), Some(15.0));
        assert_eq!(rarity_mod("10% reduced Rarity of Items found"), Some(-10.0));
        assert_eq!(rarity_mod("25% increased Rarity of Items found during Effect"), None);
        assert_eq!(rarity_mod("+80 to maximum Life"), None);

        let mut c = parse_character(r#"{"name":"A","level":3}"#).unwrap();
        let item = |slot: &str, line: &str| Item {
            slot: slot.to_owned(),
            name: String::new(),
            type_line: "X".into(),
            base_type: String::new(),
            rarity: Rarity::Rare,
            icon: None,
            item_level: None,
            level_req: None,
            corrupted: false,
            mods: vec![(ModKind::Explicit, line.to_owned())],
            properties: Vec::new(),
            socketed: Vec::new(),
        };
        c.equipment = vec![
            item("Ring", "20% increased Rarity of Items found"),
            item("Helm", "12% increased Rarity of Items found"),
            item("Weapon", "5% increased Rarity of Items found"),
            item("Weapon2", "7% increased Rarity of Items found"),
        ];
        c.flasks = vec![item("Charm", "25% increased Rarity of Items found during Effect")];
        // The larger of the two weapon sets, whichever is active.
        assert_eq!(c.item_rarity(), 39.0);
    }

    #[test]
    fn wrapper_and_bare_model() {
        let a = parse_character(r#"{"type":"found","charModel":{"name":"A","level":3}}"#).unwrap();
        assert_eq!((a.name.as_str(), a.level), ("A", 3));
        let b = parse_character(r#"{"name":"B","class":"Witch"}"#).unwrap();
        assert_eq!(b.class, "Witch");
        assert!(parse_character("[]").is_err());
        assert!(parse_character("{}").is_err());
        assert!(parse_character("<html>").is_err());
    }
}
