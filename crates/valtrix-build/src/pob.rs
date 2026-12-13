// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Path of Building (PoE 2) build codes → [`Character`].
//!
//! Format, as written by PathOfBuilding-PoE2 (`src/Classes/ImportTab.lua`, `src/Modules/Build.lua`):
//! - code = `base64(Deflate(xml))` with `+` → `-` and `/` → `_` (padding kept); `Deflate`
//!   is a zlib stream, so codes start with `eN`;
//! - root element `<PathOfBuilding2>`; `<Build level className ascendClassName
//!   mainSocketGroup>` with `<PlayerStat stat value>` (names from
//!   `src/Modules/BuildDisplayStats.lua`: `Life`, `EnergyShield`, `FireResist`,
//!   `CombinedDPS`, …) and `<FullDPSSkill stat value>`;
//! - `<Items activeItemSet>`: `<Item id>` holds the item as text (`Rarity: …`, name, base,
//!   properties, `Implicits: n`, mod lines with `{rune}` / `{crafted}` / `{range:…}` tags);
//!   `<ItemSet id><Slot name itemId>` maps slots (`Weapon 1`, `Helmet`, `Ring 2`, `Flask 1`, …);
//! - `<Skills activeSkillSet><SkillSet id><Skill enabled …><Gem nameSpec skillId gemId
//!   level quality enabled>`;
//! - `<Tree activeSpec><Spec treeVersion nodes="1,2,…"><Sockets><Socket nodeId itemId>`
//!   (jewels) and `<Overrides><AttributeOverride strNodes dexNodes intNodes>` (the
//!   attribute picked on each attribute passive).
//!
//! Build-site links are fetched the way Path of Building does
//! (`src/Modules/BuildSiteTools.lua`): `pobb.in/<id>` → `https://pobb.in/pob/<id>`,
//! `pastebin.com/<id>` → `https://pastebin.com/raw/<id>`; the response is a code.

use std::collections::HashMap;
use std::io::Read;

use base64::Engine;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};

use crate::model::{
    Attribute, Character, Gem, Item, MainSkillCalc, ModKind, QuestReward, Rarity, SkillDps, SkillGroup, Stats,
    TreeSpec, WeaponSets, strip_markup,
};

/// Decompressed builds larger than this are rejected (a real build is well under 1 MB).
const MAX_XML: u64 = 16 << 20;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PobError {
    #[error("not a Path of Building code")]
    NotACode,
    #[error("the code is damaged: {0}")]
    Decode(String),
    #[error("not a Path of Building 2 build: {0}")]
    Xml(String),
}

/// A build-site link Path of Building can import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PobLink {
    /// Host shown to the user (`pobb.in`, `pastebin.com`).
    pub site: &'static str,
    pub id: String,
    /// Where the raw code is downloaded from.
    pub download_url: String,
}

impl PobLink {
    /// `pobb.in/abc` for display.
    pub fn display(&self) -> String {
        format!("{}/{}", self.site, self.id)
    }
}

/// What a pasted text is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Link(PobLink),
    /// A PoB code (not yet verified: decoding happens later).
    Code(String),
    /// PoB XML pasted as is.
    Xml(String),
    /// poe.ninja character JSON.
    NinjaJson(String),
    /// Passive tree link or bare tree code ([`crate::sources`]).
    TreeLink(String),
    /// In-game Build Planner `.build` JSON.
    Planner(String),
}

/// Recognises a pasted text; `None` for anything else (e.g. a character name).
pub fn classify(text: &str) -> Option<Input> {
    let s = text.trim();
    if let Some(link) = detect_link(s) {
        return Some(Input::Link(link));
    }
    if s.starts_with('<') && (s.contains("<PathOfBuilding2") || s.contains("<PathOfBuilding")) {
        return Some(Input::Xml(s.to_owned()));
    }
    if crate::sources::tree_link_code(s).is_some() && crate::sources::parse_tree_link(s).is_ok() {
        return Some(Input::TreeLink(s.to_owned()));
    }
    if s.starts_with('{') {
        if crate::sources::looks_like_planner(s) {
            return Some(Input::Planner(s.to_owned()));
        }
        return Some(Input::NinjaJson(s.to_owned()));
    }
    looks_like_code(s).then(|| Input::Code(s.to_owned()))
}

/// True when `s` could be a PoB code: long, base64 / base64url characters only.
pub fn looks_like_code(s: &str) -> bool {
    let mut n = 0;
    for c in s.chars() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '=')) {
            return false;
        }
        n += 1;
    }
    n >= 40
}

/// `pobb.in/<id>` and `pastebin.com/<id>` links (with or without scheme / `raw`).
pub fn detect_link(text: &str) -> Option<PobLink> {
    let s = text.trim();
    if s.contains(char::is_whitespace) {
        return None;
    }
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let (host, path) = rest.split_once('/')?;
    let mut segs = path.split(['?', '#']).next().unwrap_or_default().split('/');
    let valid = |id: &str| {
        !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    match host {
        "pobb.in" => {
            let mut id = segs.next()?;
            if id == "pob" {
                id = segs.next()?;
            }
            valid(id).then(|| PobLink {
                site: "pobb.in",
                id: id.to_owned(),
                download_url: format!("https://pobb.in/pob/{id}"),
            })
        }
        "pastebin.com" => {
            let mut id = segs.next()?;
            if id == "raw" {
                id = segs.next()?;
            }
            (valid(id) && id.chars().all(|c| c.is_ascii_alphanumeric())).then(|| PobLink {
                site: "pastebin.com",
                id: id.to_owned(),
                download_url: format!("https://pastebin.com/raw/{id}"),
            })
        }
        _ => None,
    }
}

fn engine() -> GeneralPurpose {
    GeneralPurpose::new(
        &base64::alphabet::URL_SAFE,
        GeneralPurposeConfig::new()
            .with_decode_padding_mode(DecodePaddingMode::Indifferent)
            .with_decode_allow_trailing_bits(true),
    )
}

/// PoB code → build XML.
pub fn decode_code(code: &str) -> Result<String, PobError> {
    if !looks_like_code(code) {
        return Err(PobError::NotACode);
    }
    let cleaned: String = code
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let bytes = engine()
        .decode(cleaned.trim_end_matches('='))
        .map_err(|e| PobError::Decode(e.to_string()))?;
    let mut out = Vec::new();
    let zlib = flate2::read::ZlibDecoder::new(bytes.as_slice())
        .take(MAX_XML)
        .read_to_end(&mut out);
    if zlib.is_err() {
        // Lenient: a raw deflate stream.
        out.clear();
        flate2::read::DeflateDecoder::new(bytes.as_slice())
            .take(MAX_XML)
            .read_to_end(&mut out)
            .map_err(|e| PobError::Decode(e.to_string()))?;
    }
    if out.len() as u64 >= MAX_XML {
        return Err(PobError::Decode("too large".into()));
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Build XML → PoB code (same encoding as Path of Building's export).
pub fn encode_code(xml: &str) -> String {
    use std::io::Write;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    let _ = enc.write_all(xml.as_bytes());
    let bytes = enc.finish().unwrap_or_default();
    base64::engine::general_purpose::URL_SAFE.encode(bytes)
}

/// PoB code → character.
pub fn parse_code(code: &str) -> Result<Character, PobError> {
    parse_xml(&decode_code(code)?)
}

/// PoB build XML → character. Missing parts leave the matching fields empty.
pub fn parse_xml(xml: &str) -> Result<Character, PobError> {
    let opts = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(xml, opts).map_err(|e| PobError::Xml(e.to_string()))?;
    let root = doc.root_element();
    if !matches!(root.tag_name().name(), "PathOfBuilding2" | "PathOfBuilding") {
        return Err(PobError::Xml(format!("root element <{}>", root.tag_name().name())));
    }

    // <Build>
    let build = child(root, "Build");
    let attr =
        |n: Option<roxmltree::Node<'_, '_>>, a: &str| n.and_then(|n| n.attribute(a)).unwrap_or_default().to_owned();
    let class_name = attr(build, "className");
    let ascend = attr(build, "ascendClassName");
    let class = if ascend.is_empty() || ascend == "None" {
        class_name.clone()
    } else {
        ascend
    };
    let level = attr(build, "level").parse().unwrap_or(0);
    let main_group: usize = attr(build, "mainSocketGroup").parse().unwrap_or(1);
    let mut stat = HashMap::new();
    let mut all_stats = Vec::new();
    let mut full_dps = Vec::new();
    if let Some(b) = build {
        for n in b.children().filter(|n| n.is_element()) {
            let (Some(k), Some(v)) = (
                n.attribute("stat"),
                n.attribute("value").and_then(|v| v.parse::<f64>().ok()),
            ) else {
                continue;
            };
            match n.tag_name().name() {
                "PlayerStat" => {
                    stat.insert(k.to_owned(), v);
                    all_stats.push((k.to_owned(), v));
                }
                "FullDPSSkill" if v > 0.0 => full_dps.push((k.to_owned(), v)),
                _ => {}
            }
        }
    }
    let st = |k: &str| stat.get(k).copied().filter(|v| v.is_finite());

    // <Tree>: active spec.
    let mut passives = 0;
    let mut tree_version = String::new();
    let mut socket_items = Vec::new();
    let mut tree_spec = None;
    if let Some(tree) = child(root, "Tree") {
        let specs: Vec<_> = tree.children().filter(|n| n.has_tag_name("Spec")).collect();
        let active: usize = tree.attribute("activeSpec").and_then(|v| v.parse().ok()).unwrap_or(1);
        if let Some(spec) = specs.get(active.saturating_sub(1)).or(specs.first()) {
            passives = spec
                .attribute("nodes")
                .map_or(0, |n| n.split(',').filter(|s| !s.trim().is_empty()).count());
            tree_version = spec.attribute("treeVersion").unwrap_or_default().to_owned();
            let num = |a: &str| spec.attribute(a).and_then(|v| v.parse().ok()).unwrap_or(0);
            tree_spec = Some(TreeSpec {
                version: tree_version.clone(),
                class_id: num("classId"),
                ascendancy_id: num("ascendClassId"),
                nodes: spec
                    .attribute("nodes")
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|s| s.trim().parse().ok())
                    .collect(),
                attributes: attribute_choices(*spec),
                weapon_sets: weapon_set_nodes(*spec),
            });
            if let Some(sockets) = child(*spec, "Sockets") {
                for s in sockets.children().filter(|n| n.has_tag_name("Socket")) {
                    if let Some(id) = s.attribute("itemId").filter(|id| *id != "0" && !id.is_empty()) {
                        socket_items.push(id.to_owned());
                    }
                }
            }
        }
    }

    // <Items>
    let mut equipment = Vec::new();
    let mut flasks = Vec::new();
    let mut jewels = Vec::new();
    let mut weapon_set = 0;
    if let Some(items) = child(root, "Items") {
        let texts: HashMap<&str, String> = items
            .children()
            .filter(|n| n.has_tag_name("Item"))
            .filter_map(|n| Some((n.attribute("id")?, item_text(n))))
            .collect();
        let sets: Vec<_> = items.children().filter(|n| n.has_tag_name("ItemSet")).collect();
        let active = items.attribute("activeItemSet").unwrap_or("1");
        let set = sets.iter().find(|s| s.attribute("id") == Some(active)).or(sets.first());
        // PoB's `loadWeaponSet`: `weaponSet="2"` (per item set, else on <Items>), older
        // builds `useSecondWeaponSet="true"`.
        weapon_set = [set.copied(), Some(items)]
            .into_iter()
            .flatten()
            .find_map(|n| {
                n.attribute("weaponSet").and_then(|v| v.parse::<u8>().ok()).or_else(|| {
                    n.attribute("useSecondWeaponSet")
                        .map(|v| if v == "true" { 2 } else { 1 })
                })
            })
            .unwrap_or(1);
        if let Some(set) = set {
            for slot in set.children().filter(|n| n.has_tag_name("Slot")) {
                let (Some(name), Some(id)) = (slot.attribute("name"), slot.attribute("itemId")) else {
                    continue;
                };
                let Some(text) = texts.get(id).filter(|_| id != "0") else {
                    continue;
                };
                let Some(slot_id) = slot_id(name) else {
                    continue;
                };
                let item = parse_item_text(text, slot_id);
                match slot_id {
                    "Flask" | "Charm" => flasks.push(item),
                    _ => equipment.push(item),
                }
            }
        }
        for id in &socket_items {
            if let Some(text) = texts.get(id.as_str()) {
                jewels.push(parse_item_text(text, "PassiveJewels"));
            }
        }
    }
    equipment.sort_by_key(|i| crate::model::slot_order(&i.slot));
    flasks.sort_by_key(|i| i.slot == "Charm");

    // <Skills>
    let mut skills = Vec::new();
    // Positions (in `skills`) of the groups a passive or an item grants.
    let mut granted = Vec::new();
    if let Some(sk) = child(root, "Skills") {
        let sets: Vec<_> = sk.children().filter(|n| n.has_tag_name("SkillSet")).collect();
        let active = sk.attribute("activeSkillSet").unwrap_or("1");
        // Older builds keep <Skill> directly under <Skills>.
        let holder = sets
            .iter()
            .find(|s| s.attribute("id") == Some(active))
            .or(sets.first())
            .copied()
            .unwrap_or(sk);
        for (i, g) in holder.children().filter(|n| n.has_tag_name("Skill")).enumerate() {
            if g.attribute("removed") == Some("true") || g.attribute("enabled") == Some("false") {
                continue;
            }
            let gems: Vec<Gem> = g
                .children()
                .filter(|n| n.has_tag_name("Gem") && n.attribute("enabled") != Some("false"))
                .filter_map(|n| {
                    let name = n.attribute("nameSpec").unwrap_or_default().trim();
                    if name.is_empty() {
                        return None;
                    }
                    let skill_id = n.attribute("skillId").unwrap_or_default();
                    let gem_id = n.attribute("gemId").unwrap_or_default();
                    Some(Gem {
                        name: name.trim_end_matches(" Support").to_owned(),
                        gem_id: gem_id.to_owned(),
                        skill_id: skill_id.to_owned(),
                        level: n.attribute("level").and_then(|v| v.parse().ok()),
                        quality: n.attribute("quality").and_then(|v| v.parse().ok()).filter(|q| *q > 0),
                        support: skill_id.starts_with("Support")
                            || gem_id.contains("SupportGem")
                            || name.ends_with(" Support"),
                        icon: None,
                    })
                })
                .collect();
            if gems.is_empty() {
                continue;
            }
            let mut group = SkillGroup {
                gems,
                dps: Vec::new(),
                slot: g.attribute("slot").unwrap_or_default().to_owned(),
                label: g.attribute("label").unwrap_or_default().trim().to_owned(),
                main_skill: i + 1 == main_group,
                calc: None,
                weapon_sets: weapon_sets(g),
                pob_index: i + 1,
                engine: None,
            };
            if group.main_skill {
                let pos = |k: &str| st(k).filter(|v| *v > 0.0);
                let calc = MainSkillCalc {
                    combined: pos("CombinedDPS").or(pos("TotalDPS")),
                    hit: pos("TotalDPS"),
                    dot: pos("TotalDot"),
                    ignite: pos("IgniteDPS"),
                    bleed: pos("BleedDPS"),
                    poison: pos("PoisonDPS"),
                    average_hit: pos("AverageHit").or(pos("AverageDamage")),
                    speed: pos("Speed"),
                    crit_chance: pos("CritChance"),
                };
                group.calc = (calc != MainSkillCalc::default()).then_some(calc);
            }
            if i + 1 == main_group
                && let Some(dps) = st("CombinedDPS").or(st("TotalDPS")).filter(|v| *v > 0.0)
            {
                let name = group.main().map(|g| g.name.clone()).unwrap_or_default();
                group.dps.push(SkillDps {
                    name,
                    dps,
                    dot_dps: st("TotalDotDPS").or(st("TotalDot")).filter(|v| *v > 0.0),
                });
            }
            if g.attribute("source")
                .is_some_and(|src| src.starts_with("Tree:") || src.starts_with("Item:"))
            {
                granted.push(skills.len());
            }
            skills.push(group);
        }
    }
    drop_granted_duplicates(&mut skills, &granted);
    // Per-skill DPS from PoB's "Full DPS" list, attached to the group of that skill.
    for (name, dps) in full_dps {
        let base = name
            .split_once("x ")
            .filter(|(n, _)| n.parse::<f64>().is_ok())
            .map_or(name.as_str(), |(_, b)| b);
        if let Some(g) = skills
            .iter_mut()
            .find(|g| g.main().is_some_and(|m| base.contains(&m.name)))
            && g.dps.iter().all(|d| d.name != name)
        {
            g.dps.push(SkillDps {
                name: name.clone(),
                dps,
                dot_dps: None,
            });
        }
    }

    Ok(Character {
        name: String::new(),
        account: String::new(),
        league: String::new(),
        class,
        base_class: class_name,
        level,
        equipment,
        flasks,
        jewels,
        skills,
        keystones: Vec::new(),
        passives,
        tree_version,
        tree: tree_spec,
        stats: Stats::from_pairs(all_stats),
        weapon_set,
        pob_xml: Some(xml.into()),
        notes: child(root, "Notes")
            .and_then(|n| n.text())
            .map(strip_color_codes)
            .unwrap_or_default(),
        quests: quest_rewards(root),
    })
}

/// `<Spec><WeaponSet1 nodes="1,2"/><WeaponSet2 …>`: the passives allocated for one
/// weapon set only (PoB's `PassiveSpec:Save`; they are in the spec's `nodes` too).
fn weapon_set_nodes(spec: roxmltree::Node<'_, '_>) -> Vec<(u32, u8)> {
    let mut out = Vec::new();
    for n in spec.children().filter(|n| n.is_element()) {
        let Some(set) = n
            .tag_name()
            .name()
            .strip_prefix("WeaponSet")
            .and_then(|s| s.parse::<u8>().ok())
            .filter(|s| (1..=3).contains(s))
        else {
            continue;
        };
        out.extend(
            n.attribute("nodes")
                .unwrap_or_default()
                .split(',')
                .filter_map(|s| s.trim().parse().ok())
                .map(|id| (id, set)),
        );
    }
    out
}

/// A quest reward of Path of Building's configuration (`data/quests.json`, from its
/// `Data/QuestRewards.lua`).
#[derive(serde::Deserialize)]
struct QuestDef {
    /// `Act 2`.
    d: String,
    area: String,
    info: String,
    /// A fixed reward (a checkbox, on unless turned off).
    #[serde(default)]
    stat: String,
    /// A choice (nothing unless chosen).
    #[serde(default)]
    opts: Vec<String>,
}

/// The quest rewards of the active configuration (PoB's `ConfigOptions.lua`: the
/// option `quest<Description><Area><Info>`, a checkbox or the chosen option's text).
/// Empty when the configuration says nothing about quests: the fixed rewards are on
/// by default, so nothing tells a real character from an untouched configuration.
fn quest_rewards(root: roxmltree::Node<'_, '_>) -> Vec<QuestReward> {
    static DEFS: std::sync::OnceLock<Vec<QuestDef>> = std::sync::OnceLock::new();
    let defs = DEFS.get_or_init(|| serde_json::from_str(include_str!("../data/quests.json")).unwrap_or_default());
    let Some(config) = child(root, "Config") else {
        return Vec::new();
    };
    let sets: Vec<_> = config.children().filter(|n| n.has_tag_name("ConfigSet")).collect();
    let active = config.attribute("activeConfigSet").unwrap_or("1");
    let holder = sets
        .iter()
        .find(|s| s.attribute("id") == Some(active))
        .or(sets.first())
        .copied()
        .unwrap_or(config);
    let inputs: HashMap<&str, roxmltree::Node<'_, '_>> = holder
        .children()
        .filter(|n| n.has_tag_name("Input"))
        .filter_map(|n| Some((n.attribute("name")?, n)))
        .collect();
    if !inputs.keys().any(|k| k.starts_with("quest")) {
        return Vec::new();
    }
    let lines = |text: &str| -> Vec<String> {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect()
    };
    defs.iter()
        .map(|q| {
            let input = inputs.get(format!("quest{}{}{}", q.d, q.area, q.info).as_str());
            let choice = !q.opts.is_empty();
            let stats = if choice {
                input
                    .and_then(|n| n.attribute("string"))
                    .filter(|v| *v != "None")
                    .map(lines)
                    .unwrap_or_default()
            } else if input.and_then(|n| n.attribute("boolean")) == Some("false") {
                Vec::new()
            } else {
                lines(&q.stat)
            };
            QuestReward {
                act: q.d.clone(),
                area: q.area.clone(),
                info: q.info.clone(),
                stats,
                choice,
            }
        })
        .collect()
}

/// Drops Path of Building's colour codes (`^7`, `^xRRGGBB`) and trims the text.
fn strip_color_codes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '^' {
            match chars.peek() {
                Some(d) if d.is_ascii_digit() => {
                    chars.next();
                    continue;
                }
                Some('x' | 'X') => {
                    let rest: String = chars.clone().skip(1).take(6).collect();
                    if rest.len() == 6 && rest.chars().all(|h| h.is_ascii_hexdigit()) {
                        for _ in 0..7 {
                            chars.next();
                        }
                        continue;
                    }
                }
                _ => {}
            }
        }
        out.push(c);
    }
    out.replace("\r\n", "\n").trim().to_owned()
}

/// A named stage of a build: Path of Building's loadout, i.e. the passive tree, item
/// set, skill set and configuration with the same title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loadout {
    pub title: String,
    /// 1-based position of the `<Spec>`.
    pub spec: usize,
    /// `<ItemSet id>` / `<SkillSet id>` / `<ConfigSet id>`; `None` keeps the active one.
    pub item_set: Option<String>,
    pub skill_set: Option<String>,
    pub config_set: Option<String>,
    /// The loadout the build was saved with.
    pub active: bool,
}

/// The build's loadouts, one per passive tree, in Path of Building's order. Empty when
/// the build has a single tree (nothing to switch).
pub fn loadouts(xml: &str) -> Vec<Loadout> {
    let opts = roxmltree::ParsingOptions {
        allow_dtd: false,
        ..Default::default()
    };
    let Ok(doc) = roxmltree::Document::parse_with_options(xml, opts) else {
        return Vec::new();
    };
    let root = doc.root_element();
    let Some(tree) = child(root, "Tree") else {
        return Vec::new();
    };
    let specs: Vec<_> = tree.children().filter(|n| n.has_tag_name("Spec")).collect();
    if specs.len() < 2 {
        return Vec::new();
    }
    let active_spec: usize = tree.attribute("activeSpec").and_then(|v| v.parse().ok()).unwrap_or(1);
    // (id, title) of the sets under `holder`, and the active id.
    let sets = |holder: &str, tag: &str, active: &str| -> (Vec<(String, String)>, String) {
        let Some(h) = child(root, holder) else {
            return (Vec::new(), String::new());
        };
        let list = h
            .children()
            .filter(|n| n.has_tag_name(tag))
            .filter_map(|n| {
                Some((
                    n.attribute("id")?.to_owned(),
                    n.attribute("title").unwrap_or("Default").trim().to_owned(),
                ))
            })
            .collect();
        (list, h.attribute(active).unwrap_or("1").to_owned())
    };
    let (items, active_items) = sets("Items", "ItemSet", "activeItemSet");
    let (skills, active_skills) = sets("Skills", "SkillSet", "activeSkillSet");
    let (configs, active_config) = sets("Config", "ConfigSet", "activeConfigSet");
    // Path of Building's `GetLoadoutByName`: the set with the tree's title; a single
    // set serves every loadout; without a match the active one stays.
    let pick = |list: &[(String, String)], title: &str, active: &str| -> Option<String> {
        match list {
            [] => None,
            [(id, _)] => Some(id.clone()),
            _ => list
                .iter()
                .find(|(_, t)| t.eq_ignore_ascii_case(title))
                .map(|(id, _)| id.clone())
                .or_else(|| (!active.is_empty()).then(|| active.to_owned())),
        }
    };
    specs
        .iter()
        .enumerate()
        .map(|(i, spec)| {
            let title = spec.attribute("title").unwrap_or("Default").trim().to_owned();
            let item_set = pick(&items, &title, &active_items);
            let skill_set = pick(&skills, &title, &active_skills);
            let config_set = pick(&configs, &title, &active_config);
            let same = |a: &Option<String>, b: &str| a.as_deref().is_none_or(|a| a == b);
            Loadout {
                active: i + 1 == active_spec
                    && same(&item_set, &active_items)
                    && same(&skill_set, &active_skills)
                    && same(&config_set, &active_config),
                title: if title.is_empty() { format!("#{}", i + 1) } else { title },
                spec: i + 1,
                item_set,
                skill_set,
                config_set,
            }
        })
        .collect()
}

/// The build's XML with `loadout` made the active one. The numbers Path of Building
/// saved (`<PlayerStat>`) are removed: they belong to the loadout it was saved with.
pub fn with_loadout(xml: &str, loadout: &Loadout) -> String {
    let mut out = set_attr(xml, "Tree", "activeSpec", &loadout.spec.to_string());
    for (tag, attr, value) in [
        ("Items", "activeItemSet", &loadout.item_set),
        ("Skills", "activeSkillSet", &loadout.skill_set),
        ("Config", "activeConfigSet", &loadout.config_set),
    ] {
        if let Some(v) = value {
            out = set_attr(&out, tag, attr, v);
        }
    }
    // <PlayerStat stat=".." value=".."/> lines.
    let mut clean = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(at) = rest.find("<PlayerStat ") {
        clean.push_str(&rest[..at]);
        match rest[at..].find("/>") {
            Some(end) => rest = &rest[at + end + 2..],
            None => {
                rest = &rest[at..];
                break;
            }
        }
    }
    clean.push_str(rest);
    clean
}

/// Sets attribute `attr` on the first `<tag …>` opening tag of `xml`.
fn set_attr(xml: &str, tag: &str, attr: &str, value: &str) -> String {
    let open = format!("<{tag}");
    let mut from = 0;
    let start = loop {
        let Some(at) = xml[from..].find(&open).map(|i| i + from) else {
            return xml.to_owned();
        };
        let next = xml[at + open.len()..].chars().next();
        if next.is_some_and(|c| c.is_whitespace() || c == '>' || c == '/') {
            break at;
        }
        from = at + open.len();
    };
    let Some(end) = xml[start..].find('>').map(|i| i + start) else {
        return xml.to_owned();
    };
    let head = &xml[start..end];
    let key = format!(" {attr}=\"");
    let new_head = match head.find(&key) {
        Some(k) => {
            let v0 = k + key.len();
            let v1 = head[v0..].find('"').map_or(head.len(), |i| i + v0);
            format!("{}{}{}", &head[..v0], value, &head[v1..])
        }
        None => {
            let (body, slash) = match head.strip_suffix('/') {
                Some(b) => (b, "/"),
                None => (head, ""),
            };
            format!("{}{key}{value}\"{slash}", body.trim_end())
        }
    };
    format!("{}{}{}", &xml[..start], new_head, &xml[end..])
}

/// A skill a passive or an item grants is its own `<Skill>` group in Path of Building.
/// When the build also has that skill in a group of its own (the one the supports are
/// in), the bare granted group is the same skill a second time: it is left out.
fn drop_granted_duplicates(skills: &mut Vec<SkillGroup>, granted: &[usize]) {
    let key = |g: &SkillGroup| {
        g.main().map(|m| {
            if m.skill_id.is_empty() {
                m.name.to_lowercase()
            } else {
                m.skill_id.to_lowercase()
            }
        })
    };
    let drop: Vec<usize> = granted
        .iter()
        .copied()
        .filter(|&i| {
            let g = &skills[i];
            g.gems.len() == 1
                && !g.main_skill
                && skills
                    .iter()
                    .enumerate()
                    .any(|(j, o)| j != i && !granted.contains(&j) && key(o).is_some() && key(o) == key(g))
        })
        .collect();
    let mut i = 0;
    skills.retain(|_| {
        i += 1;
        !drop.contains(&(i - 1))
    });
}

fn child<'a, 'i>(n: roxmltree::Node<'a, 'i>, name: &str) -> Option<roxmltree::Node<'a, 'i>> {
    n.children().find(|c| c.has_tag_name(name))
}

/// Text content of an `<Item>` (its direct text children; `<ModRange>` etc. skipped).
fn item_text(n: roxmltree::Node<'_, '_>) -> String {
    n.children().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()
}

/// `<Spec><Overrides><AttributeOverride strNodes="1,2" dexNodes intNodes/>`: the
/// attribute picked on each allocated attribute passive (PoB's `PassiveSpec:Save`).
fn attribute_choices(spec: roxmltree::Node<'_, '_>) -> Vec<(u32, Attribute)> {
    let mut out = Vec::new();
    for o in spec
        .children()
        .filter(|n| n.has_tag_name("Overrides"))
        .flat_map(|n| n.children())
        .filter(|n| n.has_tag_name("AttributeOverride"))
    {
        for (key, attr) in [
            ("strNodes", Attribute::Strength),
            ("dexNodes", Attribute::Dexterity),
            ("intNodes", Attribute::Intelligence),
        ] {
            out.extend(
                o.attribute(key)
                    .unwrap_or_default()
                    .split(',')
                    .filter_map(|s| s.trim().parse().ok())
                    .map(|id| (id, attr)),
            );
        }
    }
    out
}

/// PoB slot name → the game's inventory id used by the view. `None` = not shown.
fn slot_id(name: &str) -> Option<&'static str> {
    Some(match name {
        "Weapon 1" => "Weapon",
        "Weapon 2" => "Offhand",
        "Weapon 1 Swap" => "Weapon2",
        "Weapon 2 Swap" => "Offhand2",
        "Helmet" => "Helm",
        "Body Armour" => "BodyArmour",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Belt" => "Belt",
        "Amulet" => "Amulet",
        "Ring 1" => "Ring",
        "Ring 2" => "Ring2",
        "Ring 3" => "Ring3",
        n if n.starts_with("Flask ") => "Flask",
        n if n.starts_with("Charm ") => "Charm",
        _ => return None,
    })
}

/// PoB item text → item.
pub fn parse_item_text(text: &str, slot: &str) -> Item {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut i = 0;
    let mut rarity = Rarity::Normal;
    if let Some(r) = lines.first().and_then(|l| l.strip_prefix("Rarity: ")) {
        rarity = match r.trim().to_ascii_uppercase().as_str() {
            "MAGIC" => Rarity::Magic,
            "RARE" => Rarity::Rare,
            "UNIQUE" | "RELIC" => Rarity::Unique,
            _ => Rarity::Normal,
        };
        i = 1;
    }
    let line = |i: usize| lines.get(i).map(|s| strip_markup(s)).unwrap_or_default();
    let (name, type_line) = if matches!(rarity, Rarity::Rare | Rarity::Unique) {
        i += 2;
        (line(i - 2), line(i - 1))
    } else {
        i += 1;
        (String::new(), line(i - 1))
    };

    let mut item = Item {
        slot: slot.to_owned(),
        base_type: if name.is_empty() {
            String::new()
        } else {
            type_line.clone()
        },
        name,
        type_line,
        rarity,
        icon: None,
        item_level: None,
        level_req: None,
        corrupted: false,
        mods: Vec::new(),
        properties: Vec::new(),
        socketed: Vec::new(),
    };
    let mut selected_variant: Option<String> = None;
    let mut implicits: Option<usize> = None;
    let mut mod_index = 0;
    for line in &lines[i.min(lines.len())..] {
        let line = *line;
        if implicits.is_none() {
            let (key, value) = line.split_once(": ").unwrap_or((line, ""));
            match key {
                "Implicits" => implicits = Some(value.trim().parse().unwrap_or(0)),
                "Item Level" => item.item_level = value.trim().parse().ok(),
                "LevelReq" | "Level Requirement" => item.level_req = value.trim().parse().ok().filter(|l| *l > 0),
                "Selected Variant" => selected_variant = Some(value.trim().to_owned()),
                "Rune" if value.trim() != "None" && !value.trim().is_empty() => {
                    item.socketed.push(value.trim().to_owned())
                }
                "Quality" if value.trim() != "0" => item.properties.push(format!("Quality: +{}%", value.trim())),
                "Armour" | "Evasion" | "Energy Shield" | "Runic Ward" | "Spirit" | "Charm Slots" => {
                    item.properties.push(format!("{key}: {}", value.trim()));
                }
                _ => {}
            }
            continue;
        }
        if matches!(line, "Corrupted" | "Twice Corrupted") {
            item.corrupted = true;
            continue;
        }
        if matches!(line, "Mirrored" | "Sanctified") {
            continue;
        }
        let implicit_slot = mod_index < implicits.unwrap_or(0);
        mod_index += 1;
        let (tags, text) = split_tags(line);
        let mut kind = if implicit_slot {
            ModKind::Implicit
        } else {
            ModKind::Explicit
        };
        let mut range = 0.5;
        let mut skip = false;
        for (k, v) in &tags {
            match *k {
                "rune" => kind = ModKind::Rune,
                "enchant" => kind = ModKind::Enchant,
                "fractured" => kind = ModKind::Fractured,
                "desecrated" => kind = ModKind::Desecrated,
                "crafted" => kind = ModKind::Crafted,
                "range" => range = v.parse().unwrap_or(0.5),
                "variant" => {
                    if let Some(sel) = &selected_variant {
                        skip |= !v.split(',').any(|x| x.trim() == sel);
                    }
                }
                "disabled" => skip = true,
                _ => {}
            }
        }
        if skip || text.is_empty() {
            continue;
        }
        item.mods.push((kind, apply_range(&strip_markup(text), range)));
    }
    item.mods.sort_by_key(|(k, _)| *k as u8);
    item
}

/// `{tag}{tag:value}text` → ([(tag, value)], text).
fn split_tags(line: &str) -> (Vec<(&str, &str)>, &str) {
    let mut tags = Vec::new();
    let mut rest = line;
    while let Some(body) = rest.strip_prefix('{') {
        let Some(end) = body.find('}') else {
            break;
        };
        let tag = &body[..end];
        tags.push(tag.split_once(':').unwrap_or((tag, "")));
        rest = &body[end + 1..];
    }
    (tags, rest.trim())
}

/// `+(10-20) to maximum Life` with range 0.5 → `+15 to maximum Life` (PoB's roll
/// position within the range; decimals keep one place).
pub fn apply_range(line: &str, range: f64) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('(') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let parsed = after.find(')').and_then(|close| {
            let inner = &after[..close];
            // "a-b" where either side may be negative: split at a '-' preceded by a digit.
            let split = inner
                .char_indices()
                .skip(1)
                .find(|(i, c)| *c == '-' && inner.as_bytes()[i - 1].is_ascii_digit())
                .map(|(i, _)| i)?;
            let (a, b) = (&inner[..split], &inner[split + 1..]);
            let (lo, hi) = (a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?);
            let v = lo + (hi - lo) * range.clamp(0.0, 1.0);
            let decimal = a.contains('.') || b.contains('.');
            Some((
                close,
                if decimal {
                    trim_num(format!("{v:.1}"))
                } else {
                    format!("{}", v.round() as i64)
                },
            ))
        });
        match parsed {
            Some((close, v)) => {
                out.push_str(&v);
                rest = &after[close + 1..];
            }
            None => {
                out.push('(');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn trim_num(s: String) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

/// The weapon sets a `<Skill>` group is enabled in, as Path of Building (PoE 2) reads them
/// (`Classes/SkillsTab.lua`):
/// * `LoadSkill`: `set1` / `set2` / `set3="false"` turns the group off on that set; a
///   missing attribute means on, except that builds saved before the third set existed
///   (no `set3`) have set 3 off when set 1 or 2 is off;
/// * `ProcessSocketGroup`: a group granted by a weapon (`source` set, e.g. an item skill
///   or the weapon's "Default Attack") is locked to the set of its slot — `Weapon 1` /
///   `Weapon 2` = set I, `Weapon 1 Swap` = set II, `Weapon 1 Set 3` = set III
///   (`Modules/Common.lua`, `weaponSetSlotName`). Plain groups keep a legacy `slot`
///   that does not lock them;
/// * no set on at all means every set.
fn weapon_sets(g: roxmltree::Node<'_, '_>) -> WeaponSets {
    let slot = g.attribute("slot").unwrap_or_default();
    if g.attribute("source").is_some_and(|s| !s.is_empty()) && slot.starts_with("Weapon ") {
        let set = if slot.contains(" Swap") {
            2
        } else if slot.contains(" Set 3") {
            3
        } else {
            1
        };
        return WeaponSets::only(set);
    }
    let on = |k: &str| g.attribute(k) != Some("false");
    let (i, ii) = (on("set1"), on("set2"));
    let iii = match g.attribute("set3") {
        Some(v) => v != "false",
        None => i && ii,
    };
    WeaponSets::new(i, ii, iii)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE_XML: &str = include_str!("../../../tests/fixtures/build/pob-build.xml");
    const FIXTURE_CODE: &str = include_str!("../../../tests/fixtures/build/pob-build.txt");

    #[test]
    fn loadouts_and_notes() {
        let xml = r#"<PathOfBuilding2><Build level="90" className="Monk" mainSocketGroup="1">
            <PlayerStat stat="Life" value="1200"/></Build>
            <Notes>^xFF0000Level with ^7Tempest Bell
second line</Notes>
            <Tree activeSpec="2"><Spec title="Acts" nodes="1,2"/><Spec title="Maps" nodes="1,2,3"/></Tree>
            <Items activeItemSet="2"><ItemSet id="1" title="Acts"/><ItemSet id="2" title="Maps"/></Items>
            <Skills activeSkillSet="1"><SkillSet id="1"><Skill><Gem nameSpec="Spark" skillId="SparkPlayer"/></Skill></SkillSet></Skills>
            </PathOfBuilding2>"#;
        let c = parse_xml(xml).unwrap();
        assert_eq!(c.notes, "Level with Tempest Bell\nsecond line");
        assert_eq!(c.passives, 3);
        let l = loadouts(xml);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].title.as_str(), l[0].active, l[1].active), ("Acts", false, true));
        assert_eq!(l[0].item_set.as_deref(), Some("1"));
        // A single skill set serves every loadout.
        assert_eq!(l[0].skill_set.as_deref(), Some("1"));
        let acts = with_loadout(xml, &l[0]);
        assert!(acts.contains(r#"<Tree activeSpec="1">"#) && acts.contains(r#"<Items activeItemSet="1">"#));
        assert!(!acts.contains("PlayerStat"));
        let c = parse_xml(&acts).unwrap();
        assert_eq!((c.passives, c.stats.life), (2, None));
        assert!(loadouts("<PathOfBuilding2><Tree><Spec/></Tree></PathOfBuilding2>").is_empty());
        assert_eq!(
            set_attr("<A><Tree/></A>", "Tree", "activeSpec", "3"),
            r#"<A><Tree activeSpec="3"/></A>"#
        );
        assert_eq!(set_attr("<TreeView x=\"1\"/>", "Tree", "a", "3"), "<TreeView x=\"1\"/>");
    }

    #[test]
    fn granted_skill_is_not_listed_twice() {
        let xml = r#"<PathOfBuilding2><Build level="90" className="Monk" mainSocketGroup="1"/>
            <Skills activeSkillSet="1"><SkillSet id="1">
            <Skill enabled="true"><Gem nameSpec="Herald of Chayula" skillId="HeraldOfChayulaPlayer" level="20"/>
              <Gem nameSpec="Profanity" skillId="SupportProfanityPlayer" level="1"/></Skill>
            <Skill enabled="true" source="Tree:34817"><Gem nameSpec="Herald of Chayula" skillId="HeraldOfChayulaPlayer" level="20"/></Skill>
            <Skill enabled="true" source="Item:6:Robe"><Gem nameSpec="Withering Presence" skillId="WitheringPresencePlayer" level="1"/></Skill>
            <Skill enabled="true" source="Tree:1"><Gem nameSpec="Into the Breach" skillId="IntoTheBreachPlayer" level="20"/>
              <Gem nameSpec="Clarity I" skillId="SupportClarityPlayer" level="1"/></Skill>
            </SkillSet></Skills></PathOfBuilding2>"#;
        let c = parse_xml(xml).unwrap();
        let names: Vec<(&str, usize)> = c
            .skills
            .iter()
            .map(|g| (g.main().unwrap().name.as_str(), g.pob_index))
            .collect();
        // The bare granted Herald goes; a granted skill without a twin and one with supports stay.
        assert_eq!(
            names,
            [
                ("Herald of Chayula", 1),
                ("Withering Presence", 3),
                ("Into the Breach", 4)
            ]
        );
    }

    #[test]
    fn round_trip() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?><PathOfBuilding2><Build level="7" className="Witch" ascendClassName="None"/></PathOfBuilding2>"#;
        let code = encode_code(xml);
        assert!(code.starts_with("eN"), "zlib stream like PoB: {code}");
        assert_eq!(decode_code(&code).unwrap(), xml);
        // Standard base64 alphabet and line breaks are accepted too.
        let std = code.replace('-', "+").replace('_', "/");
        let wrapped = format!("{}\n{}", &std[..20], &std[20..]);
        assert_eq!(decode_code(&wrapped).unwrap(), xml);
        let c = parse_code(&code).unwrap();
        assert_eq!((c.class.as_str(), c.level), ("Witch", 7));
        assert_eq!(decode_code("short"), Err(PobError::NotACode));
        assert!(matches!(decode_code(&"A".repeat(60)), Err(PobError::Decode(_))));
        assert!(matches!(parse_xml("<Other/>"), Err(PobError::Xml(_))));
    }

    #[test]
    fn fixture_code_matches_xml() {
        // The XML may be checked out with CRLF; the code was made from the LF text.
        assert_eq!(decode_code(FIXTURE_CODE).unwrap(), FIXTURE_XML.replace("\r\n", "\n"));
    }

    #[test]
    fn realistic_fixture() {
        let c = parse_xml(FIXTURE_XML).unwrap();
        assert_eq!((c.class.as_str(), c.level), ("Infernalist", 91));
        assert_eq!(c.tree_version, "1_0");
        assert_eq!(c.passives, 80);
        let spec = c.tree.as_ref().unwrap();
        assert_eq!((spec.class_id, spec.ascendancy_id, spec.nodes.len()), (1, 1, 80));
        assert_eq!(c.base_class, "Witch");
        assert_eq!(c.stats.get("TotalEHP"), Some(10420.6));
        // Attribute passive choices.
        let count = |a: Attribute| spec.attributes.iter().filter(|(_, x)| *x == a).count();
        assert_eq!(
            (
                count(Attribute::Strength),
                count(Attribute::Dexterity),
                count(Attribute::Intelligence)
            ),
            (6, 5, 26)
        );
        assert!(spec.attributes.contains(&(1200, Attribute::Strength)));
        // The main skill carries PoB's numbers; the others only Full DPS.
        let calc = c.skills[0].calc.as_ref().unwrap();
        assert!(c.skills[0].main_skill && !c.skills[1].main_skill && c.skills[1].calc.is_none());
        assert_eq!(
            (calc.combined, calc.hit, calc.ignite, calc.dot),
            (Some(398_512.5), Some(363_392.5), Some(35_120.0), None)
        );
        assert_eq!((calc.speed, calc.average_hit), (Some(2.85), Some(127_506.1)));
        let s = crate::data::passive_tree().summarize(&spec.nodes);
        assert_eq!((s.keystones.len(), s.unknown), (1, 0));
        assert!(s.notables.len() >= 14);
        assert_eq!(c.stats.life, Some(1.0));
        assert_eq!(c.stats.energy_shield, Some(7905.0));
        assert_eq!(c.stats.spirit, Some(260.0));
        assert_eq!(c.stats.fire_res, Some(75.0));
        assert_eq!(c.stats.chaos_res, Some(100.0));

        // Active item set only (set 2 holds a different helmet), paper-doll order.
        let slots: Vec<&str> = c.equipment.iter().map(|i| i.slot.as_str()).collect();
        assert_eq!(
            slots,
            [
                "Weapon",
                "Offhand",
                "Weapon2",
                "Helm",
                "BodyArmour",
                "Gloves",
                "Boots",
                "Belt",
                "Amulet",
                "Ring",
                "Ring2"
            ]
        );
        let helm = &c.equipment[3];
        assert_eq!(
            (helm.title(), helm.subtitle()),
            ("Crown of Eyes", Some("Hubris Circlet"))
        );
        assert_eq!(helm.rarity, Rarity::Unique);
        let body = &c.equipment[4];
        assert_eq!(body.rarity, Rarity::Rare);
        assert_eq!(body.socketed, ["Greater Desert Rune", "Greater Desert Rune"]);
        assert_eq!(body.item_level, Some(82));
        assert_eq!(body.level_req, Some(65));
        assert!(body.properties.contains(&"Energy Shield: 512".to_owned()));
        assert_eq!(body.mods[0], (ModKind::Rune, "+14% to Fire Resistance".into()));
        assert!(
            body.mods
                .contains(&(ModKind::Explicit, "+96 to maximum Energy Shield".into()))
        );
        // {range:0.5} applied, crafted tag kept.
        let boots = &c.equipment[6];
        assert!(boots.mods.contains(&(ModKind::Explicit, "+85 to maximum Life".into())));
        assert!(
            boots
                .mods
                .contains(&(ModKind::Crafted, "+11% to Cold Resistance".into()))
        );
        let ring2 = &c.equipment[10];
        assert!(ring2.corrupted);
        assert_eq!(ring2.mods[0], (ModKind::Implicit, "+9% to Cold Resistance".into()));
        // Magic flask: one name line, no base line.
        assert_eq!(c.flasks.len(), 3);
        assert_eq!(
            (c.flasks[0].title(), c.flasks[0].subtitle()),
            ("Ultimate Life Flask of the Opulent", None)
        );
        assert_eq!(c.flasks[2].slot, "Charm");
        // Jewel from the tree socket.
        assert_eq!(c.jewels.len(), 1);
        assert_eq!(c.jewels[0].title(), "Phoenix Spark");

        // Active skill set; disabled group and disabled gem skipped.
        assert_eq!(c.skills.len(), 4);
        let fb = &c.skills[0];
        assert_eq!(fb.main().unwrap().name, "Fireball");
        let sup: Vec<&str> = fb.supports().map(|g| g.name.as_str()).collect();
        assert_eq!(sup, ["Fire Penetration", "Controlled Destruction", "Arcane Tempo"]);
        assert_eq!(fb.main().unwrap().quality, Some(20));
        assert_eq!(c.top_dps().map(|(i, d)| (i, d.dps)), Some((0, 398_512.5)));
        assert_eq!(fb.best_dps().unwrap().dot_dps, Some(35_120.0));
        // FullDPSSkill attaches to the matching group.
        assert_eq!(c.skills[1].best_dps().map(|d| d.dps), Some(91_000.0));

        // Weapon sets: the swap wand, the active set, a group only on set 2.
        assert_eq!(c.weapon_set, 1);
        assert_eq!(c.equipment[2].title(), "Grim Song");
        let coc = c
            .skills
            .iter()
            .find(|g| g.main().unwrap().name == "Cast on Critical")
            .unwrap();
        assert_eq!(coc.weapon_sets.sets(2), [2]);
        assert!(fb.weapon_sets.all_of(2) && fb.weapon_sets.all_of(3));
    }

    #[test]
    fn weapon_set_passives_and_quest_rewards() {
        let c = parse_xml(FIXTURE_XML).unwrap();
        let spec = c.tree.as_ref().unwrap();
        let of = |set: u8| spec.weapon_sets.iter().filter(|(_, s)| *s == set).count();
        assert_eq!((of(1), of(2), of(3)), (3, 3, 0));
        // They stay in the spec's node list.
        assert!(spec.weapon_sets.iter().all(|(id, _)| spec.nodes.contains(id)));
        // Quests: every configured reward, the two choices made, the fixed ones on.
        let quest = |info: &str| c.quests.iter().find(|q| q.info == info).unwrap();
        let medallion = quest("Medallion");
        assert!(medallion.choice);
        assert_eq!(medallion.stats, ["30% increased Charm Charges Gained", "+1 Charm Slot"]);
        assert_eq!(quest("Venom Draught").stats, ["25% increased Stun Threshold"]);
        assert!(quest("Goddess of Justice").stats.is_empty());
        let beira = quest("Beira");
        assert!(!beira.choice);
        assert_eq!(beira.stats, ["+10% to Cold Resistance"]);
        // A fixed reward turned off, and a build that says nothing about quests.
        let xml = r#"<PathOfBuilding2><Build level="1" className="Monk"/><Config>
            <Input name="questAct 1ClearfellBeira" boolean="false"/></Config></PathOfBuilding2>"#;
        let off = parse_xml(xml).unwrap();
        assert!(off.quests.iter().find(|q| q.info == "Beira").unwrap().stats.is_empty());
        let none = parse_xml(r#"<PathOfBuilding2><Build level="1" className="Monk"/><Config/></PathOfBuilding2>"#);
        assert!(none.unwrap().quests.is_empty());
    }

    #[test]
    fn skill_weapon_sets() {
        let sets = |attrs: &str| {
            let xml = format!(
                "<PathOfBuilding2><Build level=\"1\"/><Skills><Skill {attrs}><Gem nameSpec=\"Fireball\" \
                 skillId=\"FireballPlayer\"/></Skill></Skills></PathOfBuilding2>"
            );
            parse_xml(&xml).unwrap().skills[0].weapon_sets
        };
        let on = |w: WeaponSets| (1..=3).filter(|s| w.contains(*s)).collect::<Vec<u8>>();
        // Missing attributes: every set.
        assert_eq!(on(sets("")), [1, 2, 3]);
        assert_eq!(on(sets(r#"set1="true" set2="true" set3="true""#)), [1, 2, 3]);
        assert_eq!(on(sets(r#"set1="false" set2="true" set3="true""#)), [2, 3]);
        assert_eq!(on(sets(r#"set1="true" set2="false" set3="false""#)), [1]);
        // Saved before the third set: set 3 follows "both of the first two".
        assert_eq!(on(sets(r#"set1="true" set2="false""#)), [1]);
        assert_eq!(on(sets(r#"set1="true" set2="true""#)), [1, 2, 3]);
        // Nothing on: all.
        assert_eq!(on(sets(r#"set1="false" set2="false" set3="false""#)), [1, 2, 3]);
        // Weapon-granted groups are locked to their slot's set; a plain group's legacy
        // slot does not lock it.
        assert_eq!(on(sets(r#"source="Default Attack" slot="Weapon 1 Swap""#)), [2]);
        assert_eq!(on(sets(r#"source="Item" slot="Weapon 2" set2="true""#)), [1]);
        assert_eq!(on(sets(r#"source="Item" slot="Weapon 1 Set 3""#)), [3]);
        assert_eq!(on(sets(r#"slot="Weapon 1 Swap""#)), [1, 2, 3]);
        assert_eq!(
            on(sets(r#"source="Item" slot="Amulet" set1="false" set3="true""#)),
            [2, 3]
        );
        // Labels for a two-set build.
        assert_eq!(sets(r#"set2="false""#).sets(2), [1]);
        assert_eq!(sets("").sets(2), [1, 2]);
        assert!(sets(r#"set3="false""#).all_of(2));
        assert_eq!(WeaponSets::only(3).sets(2), [3]);
    }

    #[test]
    fn active_weapon_set() {
        let xml = |items: &str| {
            format!("<PathOfBuilding2><Build level=\"1\"/>{items}<ItemSet id=\"1\"/></Items></PathOfBuilding2>")
        };
        let set = |items: &str| parse_xml(&xml(items)).unwrap().weapon_set;
        assert_eq!(set("<Items activeItemSet=\"1\" weaponSet=\"2\">"), 2);
        assert_eq!(set("<Items useSecondWeaponSet=\"true\">"), 2);
        assert_eq!(set("<Items>"), 1);
        // Per item set wins over the <Items> attribute.
        let per_set =
            "<PathOfBuilding2><Items weaponSet=\"1\"><ItemSet id=\"1\" weaponSet=\"2\"/></Items></PathOfBuilding2>";
        assert_eq!(parse_xml(per_set).unwrap().weapon_set, 2);
    }

    #[test]
    fn links() {
        let l = detect_link("https://pobb.in/AbC_12-x").unwrap();
        assert_eq!(
            (l.site, l.download_url.as_str()),
            ("pobb.in", "https://pobb.in/pob/AbC_12-x")
        );
        assert_eq!(detect_link("pobb.in/pob/xyz").unwrap().id, "xyz");
        let p = detect_link("https://pastebin.com/raw/Ab12Cd34").unwrap();
        assert_eq!(p.download_url, "https://pastebin.com/raw/Ab12Cd34");
        assert_eq!(
            detect_link("https://pastebin.com/Ab12Cd34").unwrap().display(),
            "pastebin.com/Ab12Cd34"
        );
        assert_eq!(detect_link("https://example.com/abc"), None);
        assert_eq!(detect_link("https://poe.ninja/poe2/pob/abc"), None);
        assert_eq!(detect_link("pobb.in/"), None);
        assert_eq!(detect_link("pobb.in/a b"), None);

        assert!(matches!(classify(" https://pobb.in/abc "), Some(Input::Link(_))));
        assert!(matches!(
            classify(&encode_code(
                "<PathOfBuilding2><Build level=\"1\" className=\"Witch\"/></PathOfBuilding2>"
            )),
            Some(Input::Code(_))
        ));
        assert!(matches!(
            classify("<PathOfBuilding2></PathOfBuilding2>"),
            Some(Input::Xml(_))
        ));
        assert!(matches!(classify("{\"charModel\":{}}"), Some(Input::NinjaJson(_))));
        assert_eq!(classify("SomeCharacter"), None);
        assert_eq!(classify("Exile#0001"), None);
    }

    #[test]
    fn ranges_and_tags() {
        assert_eq!(apply_range("+(10-20) to maximum Life", 0.5), "+15 to maximum Life");
        assert_eq!(apply_range("(1.5-2.5)% of Damage", 1.0), "2.5% of Damage");
        assert_eq!(apply_range("(-10--4)% to Chaos", 0.0), "-10% to Chaos");
        assert_eq!(apply_range("Adds (5-8) to (12-15) Fire", 0.0), "Adds 5 to 12 Fire");
        assert_eq!(apply_range("no (range) here", 0.5), "no (range) here");
        let it = parse_item_text(
            "Rarity: UNIQUE\nA\nB\nSelected Variant: 2\nImplicits: 0\n{variant:1}Old line\n{variant:2,3}New line\n{custom}{range:1}+(1-3) Spirit",
            "Belt",
        );
        let mods: Vec<&str> = it.mods.iter().map(|(_, m)| m.as_str()).collect();
        assert_eq!(mods, ["New line", "+3 Spirit"]);
    }
}
