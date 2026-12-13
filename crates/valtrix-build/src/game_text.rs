//! A build's item written out the way the game copies it (Ctrl+C), so the price
//! checker's own parser and trade-search builder can make a trade link for it.
//!
//! Path of Building items carry no item class and magic items no separate base
//! line: both come from the base types table `data/bases.tsv` (RePoE, written by
//! `tools/repoe_bases.py`).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::model::{Item, ModKind, Rarity};

const BASES_TSV: &str = include_str!("../data/bases.tsv");

fn bases() -> &'static HashMap<&'static str, &'static str> {
    static B: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    B.get_or_init(|| {
        BASES_TSV
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .collect()
    })
}

/// The item's base type: the base line, else the type line, else (magic items) the
/// longest known base inside the name (`Ultimate Life Flask of the Opulent`).
pub fn base_type(item: &Item) -> Option<&'static str> {
    let b = bases();
    for s in [&item.base_type, &item.type_line] {
        if let Some((k, _)) = b.get_key_value(s.as_str()) {
            return Some(k);
        }
    }
    let name = item.type_line.as_str();
    b.keys()
        .copied()
        .filter(|k| {
            name.match_indices(k).any(|(i, _)| {
                let before = name[..i].chars().next_back();
                let after = name[i + k.len()..].chars().next();
                before.is_none_or(|c| c == ' ') && after.is_none_or(|c| c == ' ')
            })
        })
        .max_by_key(|k| k.len())
}

/// The game's "Item Class:" value (`Body Armours`, `Quarterstaves`), from the base
/// type, else from the slot for armour, jewellery, flasks, charms and jewels.
pub fn item_class(item: &Item) -> Option<&'static str> {
    if let Some(c) = base_type(item).and_then(|b| bases().get(b)) {
        return Some(c);
    }
    Some(match item.slot.as_str() {
        "Helm" => "Helmets",
        "BodyArmour" => "Body Armours",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Belt" => "Belts",
        "Amulet" => "Amulets",
        "Ring" | "Ring2" | "Ring3" => "Rings",
        "Charm" => "Charms",
        "PassiveJewels" => "Jewels",
        "Flask" if item.type_line.contains("Life Flask") => "Life Flasks",
        "Flask" if item.type_line.contains("Mana Flask") => "Mana Flasks",
        _ => return None,
    })
}

/// The item in the game's copy format: class, rarity, name and base, item level,
/// implicits, runes / enchants, explicits (with the game's `(fractured)` /
/// `(desecrated)` / `(crafted)` markers), `Corrupted`.
///
/// The parser files mods only after an item level line, so one is always written;
/// unknown levels are written as 1 (the trade link does not use the item level).
pub fn game_text(item: &Item) -> String {
    const SEP: &str = "--------";
    let mut out = Vec::new();
    if let Some(c) = item_class(item) {
        out.push(format!("Item Class: {c}"));
    }
    out.push(
        match item.rarity {
            Rarity::Magic => "Rarity: Magic",
            Rarity::Rare => "Rarity: Rare",
            Rarity::Unique => "Rarity: Unique",
            _ => "Rarity: Normal",
        }
        .to_owned(),
    );
    let base = base_type(item).map(str::to_owned).unwrap_or_else(|| {
        if item.base_type.is_empty() {
            item.type_line.clone()
        } else {
            item.base_type.clone()
        }
    });
    match item.rarity {
        Rarity::Rare | Rarity::Unique if !item.name.is_empty() => {
            out.push(item.name.clone());
            out.push(base);
        }
        // Magic: the full name, then the base the game's parser cannot split off.
        Rarity::Magic if base != item.type_line => {
            out.push(item.type_line.clone());
            out.push(base);
        }
        _ => out.push(base),
    }
    out.push(SEP.into());
    out.push(format!("Item Level: {}", item.item_level.unwrap_or(1)));

    let lines = |kinds: &[ModKind], marker: fn(ModKind) -> &'static str| -> Vec<String> {
        item.mods
            .iter()
            .filter(|(k, _)| kinds.contains(k))
            .map(|(k, t)| format!("{t}{}", marker(*k)))
            .collect()
    };
    let implicit = lines(&[ModKind::Implicit], |_| " (implicit)");
    let socketed = lines(&[ModKind::Rune, ModKind::Enchant], |k| {
        if k == ModKind::Rune { " (rune)" } else { " (enchant)" }
    });
    let explicit = lines(
        &[
            ModKind::Fractured,
            ModKind::Explicit,
            ModKind::Desecrated,
            ModKind::Crafted,
        ],
        |k| match k {
            ModKind::Fractured => " (fractured)",
            ModKind::Desecrated => " (desecrated)",
            ModKind::Crafted => " (crafted)",
            _ => "",
        },
    );
    for block in [implicit, socketed, explicit] {
        if !block.is_empty() {
            out.push(SEP.into());
            out.extend(block);
        }
    }
    if item.corrupted {
        out.push(SEP.into());
        out.push("Corrupted".into());
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(slot: &str, rarity: Rarity, name: &str, type_line: &str, base: &str) -> Item {
        Item {
            slot: slot.into(),
            name: name.into(),
            type_line: type_line.into(),
            base_type: base.into(),
            rarity,
            icon: None,
            item_level: Some(80),
            level_req: None,
            corrupted: false,
            mods: Vec::new(),
            properties: Vec::new(),
            socketed: Vec::new(),
        }
    }

    #[test]
    fn bases_and_classes() {
        let robe = item("BodyArmour", Rarity::Rare, "Sorrow Shell", "Vile Robe", "Vile Robe");
        assert_eq!(
            (base_type(&robe), item_class(&robe)),
            (Some("Vile Robe"), Some("Body Armours"))
        );
        let flask = item("Flask", Rarity::Magic, "", "Ultimate Life Flask of the Opulent", "");
        assert_eq!(base_type(&flask), Some("Ultimate Life Flask"));
        assert_eq!(item_class(&flask), Some("Life Flasks"));
        let staff = item("Weapon", Rarity::Rare, "Doom Spire", "Chiming Staff", "Chiming Staff");
        assert_eq!(item_class(&staff), Some("Staves"));
        // Unknown base: the slot decides where it can.
        let ring = item("Ring2", Rarity::Rare, "X", "Not A Base", "Not A Base");
        assert_eq!((base_type(&ring), item_class(&ring)), (None, Some("Rings")));
        let weapon = item("Weapon", Rarity::Rare, "X", "Not A Base", "Not A Base");
        assert_eq!(item_class(&weapon), None);
    }

    #[test]
    fn copy_format() {
        let mut ring = item("Ring", Rarity::Rare, "Rune Loop", "Sapphire Ring", "Sapphire Ring");
        ring.corrupted = true;
        ring.mods = vec![
            (ModKind::Implicit, "+25% to Cold Resistance".into()),
            (ModKind::Fractured, "+60 to maximum Life".into()),
            (ModKind::Explicit, "+30% to Fire Resistance".into()),
            (ModKind::Crafted, "+11% to Chaos Resistance".into()),
        ];
        assert_eq!(
            game_text(&ring),
            "Item Class: Rings\nRarity: Rare\nRune Loop\nSapphire Ring\n--------\nItem Level: 80\n\
             --------\n+25% to Cold Resistance (implicit)\n--------\n+60 to maximum Life (fractured)\n\
             +30% to Fire Resistance\n+11% to Chaos Resistance (crafted)\n--------\nCorrupted"
        );
        let flask = item("Flask", Rarity::Magic, "", "Ultimate Life Flask of the Opulent", "");
        assert!(game_text(&flask).starts_with(
            "Item Class: Life Flasks\nRarity: Magic\nUltimate Life Flask of the Opulent\nUltimate Life Flask\n"
        ));
    }
}
