// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Runs the Path of Building (PoE 2) calculation engine in-process.
//!
//! Path of Building's export only carries numbers for the selected main skill. To show
//! the damage of every skill (and how it splits between damage types), Valtrix runs
//! Path of Building's own Lua code — its `HeadlessWrapper` — on an embedded LuaJIT and
//! asks for each skill group in turn.
//!
//! The Lua code is bundled (`assets/pob.pack`, Path of Building Community, MIT) and runs
//! sandboxed: files come from the pack, writes are dropped, there is no process, C
//! module or network access. Nothing touches the game.
//!
//! Starting the engine takes a couple of seconds and about 160 MB, so callers keep it
//! on a worker thread (with a roomy stack, see [`STACK_SIZE`]): [`Engine::load`] a
//! build, then ask for skill damage, defences, an item's value, passive power, support
//! gems or the calculation options (`src/api.lua`).

mod pack;

use std::sync::Arc;

use mlua::{Lua, LuaSerdeExt, Value};
use serde::Deserialize;

/// Version of the bundled Path of Building code.
pub const POB_VERSION: &str = "0.26.0";

/// Stack size for the thread that runs the engine.
pub const STACK_SIZE: usize = 16 << 20;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("engine pack: {0}")]
    Pack(&'static str),
    #[error("Path of Building: {0}")]
    Lua(String),
}

impl From<mlua::Error> for Error {
    fn from(e: mlua::Error) -> Self {
        // Keep the message, drop the Lua traceback.
        let text = e.to_string();
        let text = text.split("stack traceback:").next().unwrap_or_default();
        Error::Lua(strip_colors(text.trim()))
    }
}

/// Drops Path of Building's colour codes (`^1`, `^xRRGGBB`).
fn strip_colors(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '^' {
            match chars.peek() {
                Some(d) if d.is_ascii_digit() => {
                    chars.next();
                    continue;
                }
                Some('x') => {
                    chars.next();
                    for _ in 0..6 {
                        chars.next_if(char::is_ascii_hexdigit);
                    }
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out
}

/// Damage types, in Path of Building's order.
pub const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Damage types of [`Defence::max_hit`].
pub const HIT_TYPES: [&str; 5] = ["Physical", "Fire", "Cold", "Lightning", "Chaos"];

/// One `<Skill>` group of the build, calculated as if it were the main skill.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GroupCalc {
    /// 1-based position among the `<Skill>` elements of the active skill set.
    pub index: usize,
    /// The weapon set (1 or 2, 3 with a third set) the group was calculated with.
    #[serde(rename = "set")]
    pub weapon_set: u8,
    /// Path of Building's label for the group (its main skill's name).
    pub label: String,
    /// The active skill Path of Building calculated.
    pub skill: String,
    /// `TotalDPS`: hit damage per second.
    #[serde(rename = "total")]
    pub hit_dps: f64,
    /// `CombinedDPS`: hits, damage over time and ailments together.
    #[serde(rename = "combined")]
    pub combined_dps: f64,
    /// `TotalDot`: the skill's own damage over time.
    #[serde(rename = "dot")]
    pub dot_dps: f64,
    #[serde(rename = "ignite")]
    pub ignite_dps: f64,
    #[serde(rename = "bleed")]
    pub bleed_dps: f64,
    #[serde(rename = "poison")]
    pub poison_dps: f64,
    /// Minion hit DPS, for skills that summon.
    #[serde(rename = "minion")]
    pub minion_dps: f64,
    /// Average hit per damage type ([`DAMAGE_TYPES`] order).
    pub hit: [f64; 5],
    /// Set when the calculation failed for this group.
    pub error: Option<String>,
    /// The skill's other numbers.
    pub info: SkillInfo,
}

/// What Path of Building shows about a skill besides its damage (0 = not there).
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SkillInfo {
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
    /// Stun duration on the enemy, seconds.
    pub stun: f64,
}

/// The numbers compared when something changes: the main skill's damage and the
/// defences.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stats {
    /// Main skill `CombinedDPS` plus its minions'.
    pub dps: f64,
    /// `FullDPS` when the build counts several skills (else 0).
    pub full_dps: f64,
    pub life: f64,
    pub es: f64,
    pub mana: f64,
    pub spirit: f64,
    pub armour: f64,
    pub evasion: f64,
    /// `TotalEHP`: effective hit pool.
    pub ehp: f64,
    pub fire: f64,
    pub cold: f64,
    pub lightning: f64,
    pub chaos: f64,
    /// Effective block chance, %.
    pub block: f64,
    /// Movement speed multiplier (1.0 = base).
    #[serde(rename = "move")]
    pub move_speed: f64,
    pub str: f64,
    pub dex: f64,
    pub int: f64,
}

/// Defences of the build as saved.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Defence {
    pub stats: Stats,
    /// The biggest hit survived, per [`HIT_TYPES`].
    pub max_hit: [f64; 5],
    /// Physical damage reduction from armour and more, %.
    pub phys_reduction: f64,
    /// Chance to evade, %.
    pub evade: f64,
    pub deflect: f64,
    pub spell_block: f64,
    /// Resistances over the cap: fire, cold, lightning, chaos.
    pub resist_over: [f64; 4],
    pub life_regen: f64,
    pub es_regen: f64,
    pub net_regen: f64,
    pub life_unreserved: f64,
    pub mana_unreserved: f64,
    pub spirit_unreserved: f64,
}

/// An item put into one of the slots it fits.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SlotCompare {
    /// Path of Building's slot name (`Ring 1`, `Weapon 1`, `Jewel 26725`).
    pub slot: String,
    /// The item there now.
    pub replaced: Option<String>,
    /// The build with the new item.
    pub stats: Stats,
}

/// An item against the build's own gear.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ItemCompare {
    pub base: Stats,
    pub slots: Vec<SlotCompare>,
}

/// One passive (or the path to it) allocated.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NodeGain {
    /// Passive skill id (the tree's node id).
    pub id: u32,
    pub name: String,
    /// `Normal`, `Notable`, `Keystone`, `Socket`…
    pub kind: String,
    /// Points needed to reach it.
    pub dist: u32,
    /// For a path: every node on it, the target included.
    pub nodes: Vec<u32>,
    pub stats: Stats,
}

/// Passive power around the allocated tree.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NodePower {
    pub base: Stats,
    /// Each node on its own.
    pub nodes: Vec<NodeGain>,
    /// Each node with the whole path to it.
    pub paths: Vec<NodeGain>,
}

/// A support gem and the build with it (or, for a socketed one, without it).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SupportGain {
    pub name: String,
    pub stats: Stats,
}

/// Support gems for one skill group.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SupportRank {
    /// The group as the main skill.
    pub base: Stats,
    /// Supports socketed now.
    pub supports: usize,
    /// Each socketed support turned off.
    pub current: Vec<SupportGain>,
    /// Each compatible support added.
    pub candidates: Vec<SupportGain>,
    /// The active gem a level higher and with full quality.
    pub gem: Option<GemUp>,
}

/// The active gem of a skill group, improved.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GemUp {
    pub name: String,
    pub level: u32,
    pub quality: u32,
    /// One level higher.
    pub level_up: Option<Stats>,
    /// With 20% quality (absent when it has it).
    pub quality_max: Option<Stats>,
}

/// A notable anointed on the amulet.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Anoint {
    pub id: u32,
    pub name: String,
    pub stats: Stats,
}

/// Every notable that can be anointed, on the build without its current anoint.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Anoints {
    /// The build without an anoint.
    pub base: Stats,
    /// The build as it is.
    pub with_current: Stats,
    /// The notable anointed now.
    pub current: Option<String>,
    /// An amulet is worn.
    pub amulet: bool,
    pub nodes: Vec<Anoint>,
}

/// A passive to allocate (with the path to it) or refund (with what depends on it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub struct NodeAction {
    pub id: u32,
    pub alloc: bool,
}

/// The build after a list of [`NodeAction`]s.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TreeWhatIf {
    pub base: Stats,
    pub stats: Stats,
    /// Every allocated passive afterwards.
    pub nodes: Vec<u32>,
    /// Passive points used before and after.
    pub used_before: u32,
    pub used: u32,
}

/// A modifier behind a number, summed per source.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SourceRow {
    /// `BASE`, `INC` or `MORE`.
    pub kind: String,
    /// `Item`, `Tree`, `Skill`, `Base`, `Config`…
    pub source: String,
    /// The item's, passive's or skill's name.
    pub name: String,
    pub value: f64,
}

/// Where one number of the sheet comes from.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StatSources {
    /// `Life`, `FireResist`, `Damage`…
    pub key: String,
    pub rows: Vec<SourceRow>,
}

/// A modifier's weight in a weighted trade search.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ModWeight {
    /// Trade stat id (`explicit.stat_…`).
    pub id: String,
    pub text: String,
    /// Per point of the modifier.
    pub weight: f64,
    /// Of a middle roll.
    pub gain: f64,
}

/// A weighted trade search for a slot of the build.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TradeWeights {
    /// Trade category (`accessory.ring`).
    pub category: String,
    /// Minimum weighted sum: half of what the worn item's modifiers are worth.
    pub min: f64,
    /// The best first.
    pub weights: Vec<ModWeight>,
}

/// A choice of a list option.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ConfigChoice {
    pub val: String,
    pub label: String,
}

/// A calculation option Path of Building shows for the build.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ConfigOption {
    /// Path of Building's variable (`enemyIsBoss`, `conditionEnemyShocked`).
    pub var: String,
    /// English label.
    pub label: String,
    pub section: String,
    /// `check` or `list`.
    pub kind: String,
    /// A `check`'s state.
    pub on: bool,
    /// A `list`'s value.
    pub value: String,
    pub options: Vec<ConfigChoice>,
}

/// A calculation option's new value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ConfigValue {
    Check(bool),
    List(String),
}

/// A started Path of Building. Not `Send`: create it on the thread that uses it.
pub struct Engine {
    lua: Lua,
    /// Hash of the loaded build and its option changes.
    loaded: Option<u64>,
}

impl Engine {
    /// Starts Path of Building (about two seconds).
    pub fn new() -> Result<Self, Error> {
        let mut files = pack::unpack(pack::PACK)?;
        // Makes Path of Building run in its "development" mode: no update checks.
        files.insert(
            "src/manifest.xml".to_owned(),
            format!("<PoBVersion><Version number=\"{POB_VERSION}\"/></PoBVersion>").into_bytes(),
        );
        let files = Arc::new(files);

        let lua = Lua::new();
        let vfs_read = lua.create_function(move |lua, path: mlua::String| {
            let path = path.to_str()?;
            match pack::resolve(&path).and_then(|p| files.get(&p)) {
                Some(data) => Ok(Value::String(lua.create_string(data)?)),
                None => Ok(Value::Nil),
            }
        })?;
        let log = lua.create_function(|_, line: mlua::String| {
            tracing::trace!(target: "pob", "{}", line.to_string_lossy());
            Ok(())
        })?;
        lua.load(include_str!("boot.lua"))
            .set_name("@valtrix/boot.lua")
            .call::<()>((vfs_read, log))?;
        lua.load(include_str!("api.lua")).set_name("@valtrix/api.lua").exec()?;
        Ok(Engine { lua, loaded: None })
    }

    /// Loads a build (Path of Building XML) with calculation option changes. Does
    /// nothing when the same build with the same changes is loaded already.
    pub fn load(&mut self, xml: &str, config: &[(String, ConfigValue)]) -> Result<(), Error> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        xml.hash(&mut h);
        config.hash(&mut h);
        let key = h.finish();
        if self.loaded == Some(key) {
            return Ok(());
        }
        self.loaded = None;
        let changes = self.changes(config)?;
        self.vx("load")?.call::<()>((xml, changes))?;
        self.loaded = Some(key);
        let _ = self.lua.gc_collect();
        Ok(())
    }

    /// Every skill group, as if it were the main skill, per weapon set it is used in.
    pub fn groups(&self) -> Result<Vec<GroupCalc>, Error> {
        self.ask("groups", ())
    }

    /// Defences of the build as saved.
    pub fn defence(&self) -> Result<Defence, Error> {
        self.ask("defence", ())
    }

    /// An item (game text, English) in each slot of the build it fits.
    pub fn item(&self, text: &str) -> Result<ItemCompare, Error> {
        self.ask("item", text)
    }

    /// Passive power: each unallocated node up to `max_depth` points away on its own,
    /// and the whole path to nodes up to `path_depth` points away.
    pub fn nodes(&self, max_depth: u32, path_depth: u32) -> Result<NodePower, Error> {
        let out = self.ask("nodes", (max_depth, path_depth));
        let _ = self.lua.gc_collect();
        out
    }

    /// Support gems for skill group `index` (1-based, [`GroupCalc::index`]).
    pub fn supports(&self, index: usize) -> Result<SupportRank, Error> {
        let out = self.ask("supports", index);
        let _ = self.lua.gc_collect();
        out
    }

    /// The calculation options Path of Building shows for the build.
    pub fn config(&self) -> Result<Vec<ConfigOption>, Error> {
        self.ask("config", ())
    }

    /// Every number of the character sheet, by Path of Building's name.
    pub fn sheet(&self) -> Result<Vec<(String, f64)>, Error> {
        #[derive(Deserialize)]
        struct Kv {
            k: String,
            v: f64,
        }
        let rows: Vec<Kv> = self.ask("sheet", ())?;
        Ok(rows.into_iter().map(|r| (r.k, r.v)).collect())
    }

    /// Every notable that can be anointed on the amulet.
    pub fn anoints(&self) -> Result<Anoints, Error> {
        let out = self.ask("anoints", ());
        let _ = self.lua.gc_collect();
        out
    }

    /// The build with passives allocated and refunded (the loaded build is not changed).
    pub fn tree_whatif(&self, actions: &[NodeAction]) -> Result<TreeWhatIf, Error> {
        let arg = self.lua.to_value(&actions)?;
        let out = self.ask("tree_whatif", arg);
        let _ = self.lua.gc_collect();
        out
    }

    /// Where the sheet's numbers come from.
    pub fn breakdown(&self) -> Result<Vec<StatSources>, Error> {
        self.ask("breakdown", ())
    }

    /// Modifier weights for a weighted trade search of the item in `slot` (Path of
    /// Building's slot name); `mode`: `damage`, `defence` or `both`.
    pub fn weights(&self, slot: &str, mode: &str) -> Result<TradeWeights, Error> {
        let out = self.ask("weights", (slot, mode));
        let _ = self.lua.gc_collect();
        out
    }

    fn vx(&self, name: &str) -> Result<mlua::Function, Error> {
        let vx: mlua::Table = self.lua.globals().get("VX")?;
        Ok(vx.get(name)?)
    }

    fn ask<A: mlua::IntoLuaMulti, T: serde::de::DeserializeOwned>(&self, name: &str, args: A) -> Result<T, Error> {
        if self.loaded.is_none() {
            return Err(Error::Lua("no build is loaded".into()));
        }
        let v: Value = self.vx(name)?.call(args)?;
        Ok(self.lua.from_value(v)?)
    }

    fn changes(&self, config: &[(String, ConfigValue)]) -> Result<mlua::Table, Error> {
        let t = self.lua.create_table()?;
        for (var, value) in config {
            match value {
                ConfigValue::Check(b) => t.set(var.as_str(), *b)?,
                ConfigValue::List(s) => t.set(var.as_str(), s.as_str())?,
            }
        }
        Ok(t)
    }
}

/// Starts an engine, calculates one build and drops the engine.
pub fn calc(xml: &str) -> Result<Vec<GroupCalc>, Error> {
    let mut e = Engine::new()?;
    e.load(xml, &[])?;
    e.groups()
}
