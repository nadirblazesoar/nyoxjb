// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Tolerant parser for PoE 2 item text (both plain and advanced copy formats).

use crate::item::*;
use crate::modline::{LineMarker, ModLine, parse_mod_line};

const SEPARATOR: &str = "--------";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("clipboard is empty")]
    Empty,
    #[error("clipboard text is not a Path of Exile item")]
    NotAnItem,
}

/// Something the parser could not recognise with certainty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseWarning {
    MissingRarity,
    MissingItemClass,
    MissingItemLevel,
    /// The base type could not be separated from the item name (magic items in plain format).
    BaseTypeUndetermined,
    /// Plain copy format: no prefix/suffix/tier information is available.
    NoAdvancedInfo,
    /// A mod line inside an advanced block appeared before any header.
    OrphanModLine(String),
    UnknownRarity(String),
}

#[derive(Debug, Clone)]
pub struct ParseResult {
    pub item: ItemData,
    pub warnings: Vec<ParseWarning>,
}

impl ParseResult {
    pub fn is_partial(&self) -> bool {
        !self.warnings.is_empty()
    }
}

/// Parse clipboard text into [`ItemData`]. Text copied from a game client in another
/// language is read through [`crate::client_lang`] first.
pub fn parse_item(text: &str) -> Result<ParseResult, ParseError> {
    if let Some((english, lang)) = crate::client_lang::to_english(text) {
        let mut out = parse_english(&english)?;
        out.item.client_lang = Some(lang.code().to_owned());
        return Ok(out);
    }
    parse_english(text)
}

fn parse_english(text: &str) -> Result<ParseResult, ParseError> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    if trimmed.is_empty() {
        return Err(ParseError::Empty);
    }

    let sections: Vec<Vec<&str>> = split_sections(trimmed);
    let header = sections.first().ok_or(ParseError::NotAnItem)?;
    let mut item = ItemData::default();
    let mut warnings = Vec::new();

    parse_header(header, &mut item, &mut warnings)?;

    let advanced = trimmed.lines().any(is_mod_header);
    item.advanced_format = advanced;

    let mut seen_item_level = false;
    let mut explicit_plain_taken = false;
    let mut seen_requirements = false;

    for section in sections.iter().skip(1) {
        let first = section[0];

        if let Some(v) = first.strip_prefix("Item Level: ") {
            item.item_level = v.trim().parse().ok();
            seen_item_level = true;
            continue;
        }
        if first.starts_with("Requires") || first.starts_with("Requirements:") {
            parse_requirements(section, &mut item.requirements);
            seen_requirements = true;
            continue;
        }
        if let Some(v) = first.strip_prefix("Sockets: ") {
            item.sockets = Some(v.split_whitespace().count() as u32);
            continue;
        }
        if let Some(v) = first.strip_prefix("Note: ") {
            item.note = Some(v.trim().to_owned());
            continue;
        }
        if section.iter().all(|l| l.starts_with("Grants Skill: ")) {
            item.granted_skills.extend(
                section
                    .iter()
                    .map(|l| l.trim_start_matches("Grants Skill: ").to_owned()),
            );
            continue;
        }
        if section.iter().all(|l| apply_flag(l, &mut item.flags)) {
            continue;
        }
        if section.iter().any(|l| is_mod_header(l)) {
            parse_advanced_block(section, &mut item, &mut warnings);
            continue;
        }
        // Section made only of marked lines: `(rune)`, `(enchant)`, `(implicit)`...
        let parsed: Vec<ModLine> = section.iter().map(|l| parse_mod_line(l)).collect();
        if parsed.iter().all(|l| l.marker.is_some()) {
            for line in parsed {
                let kind = match line.marker {
                    Some(LineMarker::Implicit) => ModKind::Implicit,
                    Some(LineMarker::Enchant) => ModKind::Enchant,
                    Some(LineMarker::Rune) => ModKind::Rune,
                    Some(LineMarker::Crafted) => ModKind::Crafted,
                    _ => ModKind::Explicit,
                };
                push_single(&mut item, kind, line);
            }
            continue;
        }

        if !seen_item_level && !seen_requirements && item.properties.is_empty() {
            // Property block right after the header.
            item.properties.extend(section.iter().map(|l| parse_property(l)));
            if let Some(q) = item
                .properties
                .iter()
                .find(|p| p.name == "Quality")
                .and_then(|p| p.value.as_deref())
            {
                item.quality = leading_int(q);
            }
            continue;
        }

        if seen_item_level && !advanced && !explicit_plain_taken && is_mod_bearing(&item) {
            // Plain format: the first untagged block after the item level holds explicit
            // (or unique) mods. Later untagged blocks are flavour / usage text.
            explicit_plain_taken = true;
            let kind = if item.rarity == Some(Rarity::Unique) {
                ModKind::Unique
            } else {
                ModKind::Explicit
            };
            for line in parsed {
                let fractured = line.marker == Some(LineMarker::Fractured);
                let desecrated = line.marker == Some(LineMarker::Desecrated);
                let kind = if line.marker == Some(LineMarker::Crafted) {
                    ModKind::Crafted
                } else {
                    kind
                };
                item.mods.push(ItemMod {
                    kind,
                    affix: None,
                    name: None,
                    tier: None,
                    tags: Vec::new(),
                    fractured,
                    desecrated,
                    corruption: false,
                    lines: vec![line],
                });
            }
            continue;
        }

        if !seen_item_level {
            // Extra property-like block (e.g. charm effect text) before the item level.
            item.properties.extend(section.iter().map(|l| parse_property(l)));
            continue;
        }

        item.description.extend(section.iter().map(|s| (*s).to_owned()));
    }

    resolve_base_type(&mut item, &mut warnings);

    if item.rarity.is_none() {
        warnings.push(ParseWarning::MissingRarity);
    }
    if item.item_class.is_none() {
        warnings.push(ParseWarning::MissingItemClass);
    }
    if item.item_level.is_none() && is_mod_bearing(&item) {
        warnings.push(ParseWarning::MissingItemLevel);
    }
    if !advanced && item.mods.iter().any(|m| m.kind == ModKind::Explicit) {
        warnings.push(ParseWarning::NoAdvancedInfo);
    }

    Ok(ParseResult { item, warnings })
}

fn split_sections(text: &str) -> Vec<Vec<&str>> {
    let mut sections = Vec::new();
    let mut current = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line == SEPARATOR {
            if !current.is_empty() {
                sections.push(std::mem::take(&mut current));
            }
        } else if !line.is_empty() {
            current.push(line);
        }
    }
    if !current.is_empty() {
        sections.push(current);
    }
    sections
}

fn parse_header(lines: &[&str], item: &mut ItemData, warnings: &mut Vec<ParseWarning>) -> Result<(), ParseError> {
    let mut names = Vec::new();
    let mut recognised = false;
    for line in lines {
        if let Some(v) = line.strip_prefix("Item Class: ") {
            item.item_class = Some(v.trim().to_owned());
            recognised = true;
        } else if let Some(v) = line.strip_prefix("Rarity: ") {
            let r = Rarity::from_game_str(v);
            if let Rarity::Other(s) = &r {
                warnings.push(ParseWarning::UnknownRarity(s.clone()));
            }
            item.rarity = Some(r);
            recognised = true;
        } else {
            names.push(*line);
        }
    }
    if !recognised {
        return Err(ParseError::NotAnItem);
    }
    match names.as_slice() {
        [] => {}
        [single] => item.name = Some((*single).to_owned()),
        [name, base, ..] => {
            item.name = Some((*name).to_owned());
            item.base_type = Some((*base).to_owned());
        }
    }
    Ok(())
}

fn resolve_base_type(item: &mut ItemData, warnings: &mut Vec<ParseWarning>) {
    if item.base_type.is_some() {
        return;
    }
    let Some(name) = item.name.clone() else {
        return;
    };
    match item.rarity {
        Some(Rarity::Normal) => {
            let base = name.strip_prefix("Superior ").unwrap_or(&name).to_owned();
            item.base_type = Some(base);
            item.name = None;
        }
        Some(Rarity::Rare) | Some(Rarity::Unique) if item.flags.unidentified => {
            item.base_type = Some(name.strip_prefix("Superior ").unwrap_or(&name).to_owned());
            item.name = None;
        }
        Some(Rarity::Magic) => {
            if item.flags.unidentified {
                item.base_type = Some(name.strip_prefix("Superior ").unwrap_or(&name).to_owned());
                item.name = None;
                return;
            }
            // Strip affix names known from advanced headers.
            let mut base = name.as_str();
            let mut stripped = false;
            for m in &item.mods {
                let Some(mod_name) = m.name.as_deref() else {
                    continue;
                };
                match m.affix {
                    Some(Affix::Prefix) => {
                        if let Some(rest) = base.strip_prefix(mod_name) {
                            base = rest.trim_start();
                            stripped = true;
                        }
                    }
                    Some(Affix::Suffix) => {
                        if let Some(rest) = base.strip_suffix(mod_name) {
                            base = rest.trim_end();
                            stripped = true;
                        }
                    }
                    None => {}
                }
            }
            let has_affixes = item.mods.iter().any(|m| m.affix.is_some());
            if stripped || !has_affixes && item.advanced_format {
                item.base_type = Some(base.to_owned());
            } else {
                warnings.push(ParseWarning::BaseTypeUndetermined);
            }
        }
        Some(Rarity::Currency) | Some(Rarity::Gem) => {
            item.base_type = Some(name);
        }
        _ => warnings.push(ParseWarning::BaseTypeUndetermined),
    }
}

fn is_mod_bearing(item: &ItemData) -> bool {
    matches!(
        item.rarity,
        Some(Rarity::Normal | Rarity::Magic | Rarity::Rare | Rarity::Unique)
    )
}

fn apply_flag(line: &str, flags: &mut ItemFlags) -> bool {
    match line {
        "Corrupted" => flags.corrupted = true,
        "Mirrored" => flags.mirrored = true,
        "Fractured Item" => flags.fractured = true,
        "Unidentified" => flags.unidentified = true,
        _ => {
            if let Some(rest) = line.strip_prefix("Unidentified (Tier ") {
                flags.unidentified = true;
                flags.unidentified_tier = rest.trim_end_matches(')').trim().parse().ok();
            } else {
                return false;
            }
        }
    }
    true
}

fn is_mod_header(line: &str) -> bool {
    let l = line.trim();
    l.starts_with('{') && l.ends_with('}') && l.contains("Modifier")
}

struct Header {
    kind: ModKind,
    affix: Option<Affix>,
    name: Option<String>,
    tier: Option<u32>,
    tags: Vec<String>,
    fractured: bool,
    desecrated: bool,
    corruption: bool,
}

fn parse_header_line(line: &str) -> Header {
    let inner = line.trim().trim_start_matches('{').trim_end_matches('}').trim();
    let (left, tags) = match inner.split_once(" — ") {
        Some((l, t)) => (
            l,
            t.split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect(),
        ),
        None => (inner, Vec::new()),
    };
    let name = left.split('"').nth(1).map(str::to_owned);
    let tier = left
        .find("(Tier: ")
        .and_then(|i| left[i + 7..].split(')').next())
        .and_then(|s| s.trim().parse().ok());
    let descriptor = left.split(" Modifier").next().unwrap_or("");
    let words: Vec<&str> = descriptor.split_whitespace().collect();
    let has = |w: &str| words.iter().any(|x| x.eq_ignore_ascii_case(w));

    let affix = if has("Prefix") {
        Some(Affix::Prefix)
    } else if has("Suffix") {
        Some(Affix::Suffix)
    } else {
        None
    };
    let kind = if has("Implicit") {
        ModKind::Implicit
    } else if has("Unique") {
        ModKind::Unique
    } else if has("Enchant") || has("Enchantment") {
        ModKind::Enchant
    } else if has("Crafted") {
        ModKind::Crafted
    } else {
        ModKind::Explicit
    };
    Header {
        kind,
        affix,
        name,
        tier,
        tags,
        fractured: has("Fractured"),
        desecrated: has("Desecrated"),
        corruption: has("Corruption") || has("Corrupted"),
    }
}

fn parse_advanced_block(section: &[&str], item: &mut ItemData, warnings: &mut Vec<ParseWarning>) {
    let mut current: Option<ItemMod> = None;
    for line in section {
        if is_mod_header(line) {
            if let Some(m) = current.take() {
                item.mods.push(m);
            }
            let h = parse_header_line(line);
            current = Some(ItemMod {
                kind: h.kind,
                affix: h.affix,
                name: h.name,
                tier: h.tier,
                tags: h.tags,
                fractured: h.fractured,
                desecrated: h.desecrated,
                corruption: h.corruption,
                lines: Vec::new(),
            });
            continue;
        }
        let parsed = parse_mod_line(line);
        match current.as_mut() {
            Some(m) => {
                match parsed.marker {
                    Some(LineMarker::Fractured) => m.fractured = true,
                    Some(LineMarker::Desecrated) => m.desecrated = true,
                    _ => {}
                }
                m.lines.push(parsed);
            }
            None => {
                let kind = match parsed.marker {
                    Some(LineMarker::Rune) => ModKind::Rune,
                    Some(LineMarker::Enchant) => ModKind::Enchant,
                    Some(LineMarker::Implicit) => ModKind::Implicit,
                    _ => {
                        warnings.push(ParseWarning::OrphanModLine(parsed.raw.clone()));
                        ModKind::Explicit
                    }
                };
                push_single(item, kind, parsed);
            }
        }
    }
    if let Some(m) = current.take() {
        item.mods.push(m);
    }
}

fn push_single(item: &mut ItemData, kind: ModKind, line: ModLine) {
    item.mods.push(ItemMod {
        kind,
        affix: None,
        name: None,
        tier: None,
        tags: Vec::new(),
        fractured: line.marker == Some(LineMarker::Fractured),
        desecrated: line.marker == Some(LineMarker::Desecrated),
        corruption: false,
        lines: vec![line],
    });
}

fn parse_property(line: &str) -> Property {
    let augmented = line.contains("(augmented)");
    let clean = line.replace(" (augmented)", "");
    match clean.split_once(": ") {
        Some((k, v)) => Property {
            name: k.trim().to_owned(),
            value: Some(v.trim().to_owned()),
            augmented,
        },
        None => Property {
            name: clean.trim().to_owned(),
            value: None,
            augmented,
        },
    }
}

fn leading_int(s: &str) -> Option<i32> {
    let digits: String = s
        .trim()
        .trim_start_matches('+')
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits.parse().ok()
}

fn parse_requirements(section: &[&str], req: &mut Requirements) {
    // New format: "Requires: Level 75, 67 (augmented) Str, 67 Int" / "Requires: 113 Intelligence"
    // Old format: "Requirements:" followed by "Level: 10", "Str: 5"...
    let joined = section.join(", ");
    let body = joined
        .trim_start_matches("Requirements:")
        .trim_start_matches("Requires:")
        .trim_start_matches("Requires");
    for part in body.split(',') {
        let part = part.replace("(augmented)", "").replace("(unmet)", "").replace(':', " ");
        let words: Vec<&str> = part.split_whitespace().collect();
        let num = words.iter().find_map(|w| w.parse::<u32>().ok());
        let Some(num) = num else { continue };
        let key = words
            .iter()
            .find(|w| w.parse::<u32>().is_err())
            .map(|w| w.to_ascii_lowercase());
        match key.as_deref() {
            Some("level") => req.level = Some(num),
            Some("str") | Some("strength") => req.str = Some(num),
            Some("dex") | Some("dexterity") => req.dex = Some(num),
            Some("int") | Some("intelligence") => req.int = Some(num),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
    }

    fn parse(name: &str) -> ParseResult {
        parse_item(&fixture(name)).unwrap()
    }

    #[test]
    fn rejects_non_items() {
        assert_eq!(parse_item("   ").unwrap_err(), ParseError::Empty);
        assert_eq!(parse_item("hello world\nsome text").unwrap_err(), ParseError::NotAnItem);
    }

    #[test]
    fn rare_bow() {
        let r = parse("RareItem");
        let i = &r.item;
        assert_eq!(i.item_class.as_deref(), Some("Bows"));
        assert_eq!(i.rarity, Some(Rarity::Rare));
        assert_eq!(i.name.as_deref(), Some("Oblivion Strike"));
        assert_eq!(i.base_type.as_deref(), Some("Rider Bow"));
        assert_eq!(i.item_level, Some(80));
        assert_eq!(i.requirements.level, Some(51));
        assert_eq!(i.requirements.dex, Some(103));
        assert_eq!(i.prefix_count(), 3);
        assert_eq!(i.suffix_count(), 1);
        let radiance = i
            .mods
            .iter()
            .find(|m| m.name.as_deref() == Some("of Radiance"))
            .unwrap();
        assert_eq!(radiance.tier, Some(1));
        assert_eq!(radiance.lines.len(), 2, "hybrid mod keeps both lines");
        assert!(i.advanced_format);
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    }

    #[test]
    fn magic_base_from_affix_names() {
        let r = parse("MagicItem");
        assert_eq!(r.item.base_type.as_deref(), Some("Temple Maul"));
        let r = parse("CharmQuality");
        assert_eq!(r.item.base_type.as_deref(), Some("Silver Charm"));
        assert_eq!(r.item.quality, Some(14));
    }

    #[test]
    fn normal_item_superior_prefix() {
        let r = parse("NormalItem");
        assert_eq!(r.item.base_type.as_deref(), Some("Divine Crown"));
        assert_eq!(r.item.quality, Some(9));
        assert_eq!(r.item.requirements.str, Some(67));
        assert_eq!(r.item.requirements.int, Some(67));
    }

    #[test]
    fn unique_mods_and_flavour() {
        let r = parse("UniqueItem");
        let i = &r.item;
        assert_eq!(i.name.as_deref(), Some("The Eternal Spark"));
        assert_eq!(i.base_type.as_deref(), Some("Crystal Focus"));
        assert_eq!(i.mods_of(ModKind::Unique).count(), 5);
        assert_eq!(i.description.len(), 2);
    }

    #[test]
    fn all_modifier_types() {
        let r = parse("ItemAllTheModifierTypes");
        let i = &r.item;
        assert!(i.flags.corrupted);
        assert!(i.flags.fractured);
        assert_eq!(i.sockets, Some(2));
        assert_eq!(i.mods_of(ModKind::Enchant).count(), 1);
        assert_eq!(i.mods_of(ModKind::Rune).count(), 2);
        assert_eq!(i.mods_of(ModKind::Implicit).count(), 1);
        assert_eq!(i.granted_skills, vec!["Level 18 Cackling Companions"]);
        assert_eq!(i.prefix_count(), 3);
        assert_eq!(i.suffix_count(), 3);
        assert!(i.mods.iter().any(|m| m.fractured && m.affix == Some(Affix::Prefix)));
        assert!(i.mods.iter().any(|m| m.desecrated && m.affix == Some(Affix::Suffix)));
    }

    #[test]
    fn unidentified_items() {
        let r = parse("UnidentifiedBase");
        assert!(r.item.flags.unidentified);
        assert_eq!(r.item.base_type.as_deref(), Some("Volatile Wand"));
        assert_eq!(r.item.requirements.int, Some(113));
        let r = parse("UnidentifiedTier");
        assert_eq!(r.item.flags.unidentified_tier, Some(4));
        assert_eq!(r.item.base_type.as_deref(), Some("Sapphire Ring"));
    }

    #[test]
    fn note_and_thousands_separator() {
        let r = parse("ArmourHighValueRareItem");
        assert_eq!(r.item.note.as_deref(), Some("~b/o 10 divine"));
        let r = parse("HighDamageRareItem");
        let phys = r.item.properties.iter().find(|p| p.name == "Physical Damage").unwrap();
        assert!(phys.augmented);
    }

    #[test]
    fn every_fixture_parses() {
        let dir = format!("{}/../../tests/fixtures/items/ee2", env!("CARGO_MANIFEST_DIR"));
        let mut count = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "txt") {
                let text = std::fs::read_to_string(&path).unwrap();
                parse_item(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                count += 1;
            }
        }
        assert!(count >= 20);
    }

    #[test]
    fn plain_format_is_flagged() {
        let text = "Item Class: Rings\nRarity: Rare\nRune Loop\nPrismatic Ring\n--------\nItem Level: 79\n--------\n+8% to all Elemental Resistances (implicit)\n--------\n+143 to Evasion Rating\n+12 to Strength\n";
        let r = parse_item(text).unwrap();
        assert!(r.warnings.contains(&ParseWarning::NoAdvancedInfo));
        assert_eq!(r.item.mods_of(ModKind::Implicit).count(), 1);
        assert_eq!(r.item.mods_of(ModKind::Explicit).count(), 2);
    }
}
