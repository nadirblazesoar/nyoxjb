// free signals: https://194-242-56-10.sslip.io/m/gh
//! Build sources besides Path of Building codes, all decoded locally:
//!
//! - passive tree links (`…/passive-skill-tree/AAAABgQB…` or the bare code): the
//!   format Path of Building reads and writes (`PassiveSpec:DecodeURL` /
//!   `EncodeURL` in PathOfBuilding-PoE2): base64url of `[version: u32 BE][class: u8]
//!   [ascendancy: u8 (v4+)][node count: u8 (v5+)][node ids: u16 BE …]…`;
//! - in-game Build Planner `.build` files (JSON), as written by Path of Building's
//!   `BuildExportPoE2` module: `{name, ascendancy, passives: [{id}], skills: [{id,
//!   additional_text, support_skills}], inventory_slots: [{inventory_id,
//!   additional_text}]}`. Passive ids are the game's string ids, gem ids the game's
//!   metadata paths; items only carry display text.

use base64::Engine;
use serde::Deserialize;
use serde_json::Value;

use crate::data::{gems, passive_tree};
use crate::model::{Character, Gem, Item, ModKind, Rarity, SkillGroup, Stats, TreeSpec};

// ---------------------------------------------------------------------------
// Tree links
// ---------------------------------------------------------------------------

/// The code part of a tree link, when `text` looks like one.
pub fn tree_link_code(text: &str) -> Option<&str> {
    let s = text.trim();
    if s.contains(char::is_whitespace) {
        return None;
    }
    let code = if s.contains("passive-skill-tree/") {
        s.split(['?', '#']).next()?.trim_end_matches('/').rsplit('/').next()?
    } else {
        s
    };
    // Version 0..=6 as a big-endian u32 → the code starts with "AAAA".
    (code.len() >= 8
        && code.starts_with("AAAA")
        && code
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '=')))
    .then_some(code)
}

/// Decodes a passive tree link into a character with class, ascendancy and the
/// allocated passives (no items or skills).
pub fn parse_tree_link(text: &str) -> Result<Character, String> {
    let code = tree_link_code(text).ok_or("not a passive tree link")?;
    let cleaned: String = code
        .trim_end_matches('=')
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    let b = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(cleaned)
        .map_err(|e| e.to_string())?;
    if b.len() < 6 {
        return Err("tree link too short".into());
    }
    let version = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    if version > 6 {
        return Err(format!("unknown tree link version {version}"));
    }
    let class_id = u32::from(b[4]);
    let ascendancy_id = if version >= 4 { u32::from(b[5] & 3) } else { 0 };
    let start = if version >= 4 { 7 } else { 6 };
    let end = if version >= 5 {
        let n = *b.get(6).ok_or("tree link too short")? as usize;
        (start + n * 2).min(b.len())
    } else {
        b.len()
    };
    let nodes: Vec<u32> = b
        .get(start..end)
        .unwrap_or_default()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u32::from(u16::from_be_bytes(*c)))
        .collect();
    let tree = passive_tree();
    let class = tree.class(class_id).ok_or(format!("unknown class id {class_id}"))?;
    let asc = ascendancy_id
        .checked_sub(1)
        .and_then(|i| class.ascendancies.get(i as usize));
    Ok(Character {
        class: asc.map_or(class.name.clone(), |a| a.name.clone()),
        base_class: class.name.clone(),
        passives: nodes.len(),
        tree_version: tree.version.clone(),
        tree: Some(TreeSpec {
            version: tree.version.clone(),
            class_id,
            ascendancy_id,
            nodes,
            ..Default::default()
        }),
        ..empty_character()
    })
}

fn empty_character() -> Character {
    Character {
        name: String::new(),
        account: String::new(),
        league: String::new(),
        class: String::new(),
        base_class: String::new(),
        level: 0,
        equipment: Vec::new(),
        flasks: Vec::new(),
        jewels: Vec::new(),
        skills: Vec::new(),
        keystones: Vec::new(),
        passives: 0,
        tree_version: String::new(),
        tree: None,
        stats: Stats::default(),
        weapon_set: 0,
        pob_xml: None,
        notes: String::new(),
        quests: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Build Planner `.build` files
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPlanner {
    name: String,
    ascendancy: String,
    passives: Vec<Value>,
    skills: Vec<RawPlannerSkill>,
    inventory_slots: Vec<RawSlot>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPlannerSkill {
    id: String,
    additional_text: String,
    support_skills: Vec<Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawSlot {
    inventory_id: String,
    additional_text: String,
}

/// True when the JSON text is a Build Planner file rather than poe.ninja data.
pub fn looks_like_planner(text: &str) -> bool {
    let Ok(Value::Object(o)) = serde_json::from_str::<Value>(text) else {
        return false;
    };
    !o.contains_key("charModel")
        && (o.contains_key("passives") || o.contains_key("inventory_slots"))
        && !o.contains_key("items")
}

pub fn parse_planner(text: &str) -> Result<Character, String> {
    let raw: RawPlanner = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let tree = passive_tree();
    let found = (!raw.ascendancy.is_empty())
        .then(|| tree.find_ascendancy(&raw.ascendancy))
        .flatten();
    // (node, weapon set: 0 = both).
    let passives: Vec<(u32, u8)> = raw
        .passives
        .iter()
        .filter_map(|p| match p {
            Value::String(s) => Some((s.as_str(), 0)),
            Value::Object(o) => Some((
                o.get("id").and_then(Value::as_str)?,
                o.get("weapon_set")
                    .and_then(Value::as_u64)
                    .filter(|s| (1..=3).contains(s))
                    .unwrap_or(0) as u8,
            )),
            _ => None,
        })
        .filter_map(|(id, set)| Some((tree.by_string_id(id)?, set)))
        .collect();
    let nodes: Vec<u32> = passives.iter().map(|p| p.0).collect();
    let weapon_sets: Vec<(u32, u8)> = passives.into_iter().filter(|p| p.1 > 0).collect();
    let gem = |id: &str, text: &str, support: bool| -> Gem {
        let info = gems().find(id, "", "");
        let (level, quality) = level_quality(&strip_planner_markup(text));
        Gem {
            name: info.map_or_else(|| id.rsplit('/').next().unwrap_or(id).to_owned(), |g| g.name.clone()),
            gem_id: id.to_owned(),
            skill_id: info.map(|g| g.effect.clone()).unwrap_or_default(),
            level: level.or(support.then_some(1)),
            quality,
            support,
            icon: None,
        }
    };
    let skills = raw
        .skills
        .iter()
        .filter(|s| !s.id.is_empty())
        .map(|s| {
            let mut gems = vec![gem(&s.id, &s.additional_text, false)];
            for sup in &s.support_skills {
                match sup {
                    Value::String(id) => gems.push(gem(id, "", true)),
                    Value::Object(o) => {
                        if let Some(id) = o.get("id").and_then(Value::as_str) {
                            let t = o.get("additional_text").and_then(Value::as_str).unwrap_or_default();
                            gems.push(gem(id, t, true));
                        }
                    }
                    _ => {}
                }
            }
            SkillGroup {
                gems,
                ..Default::default()
            }
        })
        .collect();
    let mut equipment = Vec::new();
    let mut flasks = Vec::new();
    for slot in &raw.inventory_slots {
        let Some(item) = planner_item(&slot.inventory_id, &slot.additional_text) else {
            continue;
        };
        if matches!(item.slot.as_str(), "Flask" | "Charm") {
            flasks.push(item);
        } else {
            equipment.push(item);
        }
    }
    equipment.sort_by_key(|i| crate::model::slot_order(&i.slot));
    let (class, base_class, class_id, ascendancy_id) = match found {
        Some((c, a, id)) => (a.name.clone(), c.name.clone(), c.id, id),
        None => (raw.ascendancy.clone(), String::new(), 0, 0),
    };
    if raw.name.is_empty() && nodes.is_empty() && raw.skills.is_empty() && equipment.is_empty() {
        return Err("empty build file".into());
    }
    Ok(Character {
        name: raw.name,
        class,
        base_class,
        equipment,
        flasks,
        skills,
        passives: nodes.len(),
        tree_version: tree.version.clone(),
        tree: Some(TreeSpec {
            version: tree.version.clone(),
            class_id,
            ascendancy_id,
            nodes,
            weapon_sets,
            ..Default::default()
        }),
        ..empty_character()
    })
}

/// `Level 13, 20% Quality` → (13, 20).
fn level_quality(text: &str) -> (Option<u32>, Option<u32>) {
    let num_after = |key: &str| -> Option<u32> {
        let i = text.find(key)?;
        text[i + key.len()..]
            .trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()
    };
    let quality = text
        .split(',')
        .find(|p| p.contains("Quality"))
        .and_then(|p| p.trim().split('%').next()?.trim().parse().ok())
        .filter(|q| *q > 0);
    (num_after("Level "), quality)
}

/// Removes Custom Text markup (`<bold>{…}`, `<rgb(r,g,b)>{…}`); braces are markup only.
fn strip_planner_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '<' => {
                for c in chars.by_ref() {
                    if c == '>' {
                        break;
                    }
                }
            }
            '{' | '}' => {}
            c => out.push(c),
        }
    }
    out
}

/// Rarity from the header colour Path of Building writes (`<rgb(R,G,B)>` of its
/// rarity colour codes).
fn header_rarity(text: &str) -> Rarity {
    let Some(rgb) = text
        .trim_start()
        .strip_prefix("<rgb(")
        .and_then(|r| r.split(')').next())
    else {
        return Rarity::Normal;
    };
    let c: Vec<i32> = rgb.split(',').filter_map(|v| v.trim().parse().ok()).collect();
    if c.len() != 3 {
        return Rarity::Normal;
    }
    let known = [
        (Rarity::Normal, [0xc8, 0xc8, 0xc8]),
        (Rarity::Magic, [0x88, 0x88, 0xff]),
        (Rarity::Rare, [0xff, 0xff, 0x77]),
        (Rarity::Unique, [0xaf, 0x60, 0x25]),
    ];
    known
        .iter()
        .min_by_key(|(_, k)| (0..3).map(|i| (k[i] - c[i]).pow(2)).sum::<i32>())
        .map_or(Rarity::Normal, |(r, _)| *r)
}

fn planner_item(inventory_id: &str, text: &str) -> Option<Item> {
    let slot = match inventory_id {
        "Weapon" | "Weapon1" => "Weapon",
        "Offhand" | "Offhand1" | "Weapon2" => "Offhand",
        "Helm" | "Helmet" => "Helm",
        "BodyArmour" => "BodyArmour",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Belt" => "Belt",
        "Amulet" => "Amulet",
        "Ring" | "Ring1" => "Ring",
        "Ring2" => "Ring2",
        s if s.starts_with("Flask") => "Flask",
        s if s.starts_with("Charm") => "Charm",
        other => other,
    };
    let rarity = header_rarity(text);
    let plain = strip_planner_markup(text);
    let mut lines = plain.lines().map(str::trim).filter(|l| !l.is_empty());
    let title = lines.next()?.to_owned();
    let rest: Vec<&str> = lines.collect();
    // Rare and unique headers are "Name\nBase"; the base line has no numbers.
    let two_line = matches!(rarity, Rarity::Rare | Rarity::Unique)
        && rest.first().is_some_and(|l| !l.chars().any(|c| c.is_ascii_digit()));
    let (name, type_line, mods) = if two_line {
        (title, rest[0].to_owned(), &rest[1..])
    } else {
        (String::new(), title, &rest[..])
    };
    Some(Item {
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
        mods: mods.iter().map(|m| (ModKind::Explicit, (*m).to_owned())).collect(),
        properties: Vec::new(),
        socketed: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::NodeKind;

    /// Encodes a tree link the way Path of Building does (`EncodeURL`, version 6).
    fn encode(class: u8, asc: u8, nodes: &[u16]) -> String {
        let mut b = vec![0, 0, 0, 6, class, asc, nodes.len() as u8];
        for n in nodes {
            b.extend_from_slice(&n.to_be_bytes());
        }
        b.extend_from_slice(&[0, 0]);
        base64::engine::general_purpose::URL_SAFE.encode(b)
    }

    #[test]
    fn tree_links() {
        let tree = passive_tree();
        let notable = tree
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Notable && n.ascendancy == 0)
            .unwrap();
        let id = notable.id as u16;
        let code = encode(4, 1, &[id, 1234]);
        assert!(code.starts_with("AAAABgQB"), "{code}");
        for text in [
            format!("https://www.pathofexile.com/passive-skill-tree/{code}"),
            format!("https://pathofexile2.com/game/passive-skill-tree/{code}?x=1"),
            code.clone(),
        ] {
            let c = parse_tree_link(&text).unwrap();
            assert_eq!((c.class.as_str(), c.base_class.as_str()), ("Assassin", "Shadow"));
            let spec = c.tree.unwrap();
            assert_eq!(spec.nodes, [u32::from(id), 1234]);
            assert_eq!((spec.class_id, spec.ascendancy_id), (4, 1));
        }
        assert!(tree_link_code("eNrtfQ").is_none());
        assert!(parse_tree_link("AAAAEgQB").is_err());
        assert!(parse_tree_link("hello").is_err());
    }

    #[test]
    fn planner_file() {
        let tree = passive_tree();
        let notable = tree
            .nodes
            .iter()
            .find(|n| n.kind == NodeKind::Notable && n.ascendancy == 0)
            .unwrap();
        let json = format!(
            r#"{{"name":"Example","ascendancy":"Shadow1","passives":[{{"id":"{}","weapon_set":1}},{{"id":"nope"}}],
            "skills":[{{"id":"Metadata/Items/Gems/SkillGemHeraldOfThunder","additional_text":"Level 13, 20% Quality",
              "support_skills":["Metadata/Items/Gems/SupportGemElementalFocus",{{"id":"x/Unknown","additional_text":"Level 2"}}]}}],
            "inventory_slots":[{{"inventory_id":"Helm","slot_x":0,
              "additional_text":"<rgb(255,255,119)>{{<b>{{Doom Visor\nHubris Circlet}}}}\n<rgb(136,136,255)>{{+80 to maximum Life}}"}}]}}"#,
            notable.string_id
        );
        assert!(looks_like_planner(&json));
        assert!(!looks_like_planner(r#"{"charModel":{}}"#));
        let c = parse_planner(&json).unwrap();
        assert_eq!((c.name.as_str(), c.class.as_str()), ("Example", "Assassin"));
        assert_eq!(c.tree.as_ref().unwrap().nodes, [notable.id]);
        let g = &c.skills[0];
        assert_eq!(g.main().unwrap().name, "Herald of Thunder");
        assert_eq!(
            (g.main().unwrap().level, g.main().unwrap().quality),
            (Some(13), Some(20))
        );
        let sup: Vec<&str> = g.supports().map(|s| s.name.as_str()).collect();
        assert_eq!(sup, ["Elemental Focus", "Unknown"]);
        let helm = &c.equipment[0];
        assert_eq!(helm.rarity, Rarity::Rare);
        assert_eq!((helm.title(), helm.subtitle()), ("Doom Visor", Some("Hubris Circlet")));
        assert_eq!(helm.mods, [(ModKind::Explicit, "+80 to maximum Life".to_owned())]);
        assert!(parse_planner("{}").is_err());
    }
}
