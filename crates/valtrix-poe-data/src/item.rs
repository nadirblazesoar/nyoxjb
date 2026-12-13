// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
use serde::{Deserialize, Serialize};

/// Item rarity as printed by the game (`Rarity: ...`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Gem,
    Currency,
    /// A rarity string the parser does not know (kept verbatim).
    Other(String),
}

impl Rarity {
    pub fn from_game_str(s: &str) -> Self {
        match s.trim() {
            "Normal" => Self::Normal,
            "Magic" => Self::Magic,
            "Rare" => Self::Rare,
            "Unique" => Self::Unique,
            "Gem" => Self::Gem,
            "Currency" => Self::Currency,
            other => Self::Other(other.to_owned()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Self::Normal => "Normal",
            Self::Magic => "Magic",
            Self::Rare => "Rare",
            Self::Unique => "Unique",
            Self::Gem => "Gem",
            Self::Currency => "Currency",
            Self::Other(s) => s,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Affix {
    Prefix,
    Suffix,
}

/// Where a modifier comes from. Mirrors the sections / markers of the item text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModKind {
    Implicit,
    Explicit,
    Enchant,
    /// Socketed rune / soul core / augment (`(rune)` marker).
    Rune,
    Crafted,
    Unique,
}

/// One modifier: an optional advanced-format header plus one or more stat lines
/// (hybrid mods have several lines).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemMod {
    pub kind: ModKind,
    pub affix: Option<Affix>,
    /// Mod name from the advanced header, e.g. `Shocking`.
    pub name: Option<String>,
    pub tier: Option<u32>,
    pub tags: Vec<String>,
    pub fractured: bool,
    pub desecrated: bool,
    pub corruption: bool,
    pub lines: Vec<crate::modline::ModLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Requirements {
    pub level: Option<u32>,
    pub str: Option<u32>,
    pub dex: Option<u32>,
    pub int: Option<u32>,
}

impl Requirements {
    pub fn is_empty(&self) -> bool {
        self.level.is_none() && self.str.is_none() && self.dex.is_none() && self.int.is_none()
    }
}

/// A property line from the block right after the header (armour, damage, quality...).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Property {
    /// Text before `: `, or the whole line when there is no colon.
    pub name: String,
    pub value: Option<String>,
    pub augmented: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemFlags {
    pub corrupted: bool,
    pub mirrored: bool,
    pub fractured: bool,
    pub unidentified: bool,
    pub unidentified_tier: Option<u32>,
}

/// Original item data, exactly as recognised from the clipboard.
///
/// This struct is treated as immutable after parsing: search filters are derived
/// from it and edited separately.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemData {
    /// The game client's language when it is not English (`ru`, `ja`): the text was
    /// translated to English before parsing ([`crate::client_lang`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_lang: Option<String>,
    pub item_class: Option<String>,
    pub rarity: Option<Rarity>,
    /// Item name (rare / unique name, or the full line for magic items).
    pub name: Option<String>,
    pub base_type: Option<String>,
    pub item_level: Option<u32>,
    pub quality: Option<i32>,
    pub requirements: Requirements,
    pub properties: Vec<Property>,
    /// Number of rune / augment sockets (`Sockets: S S`).
    pub sockets: Option<u32>,
    pub granted_skills: Vec<String>,
    pub mods: Vec<ItemMod>,
    pub flags: ItemFlags,
    pub note: Option<String>,
    /// Flavour text, usage hints and any other non-mod lines after the mods.
    pub description: Vec<String>,
    /// True when the text contained advanced mod headers (`{ Prefix Modifier ... }`).
    pub advanced_format: bool,
}

impl ItemData {
    pub fn display_name(&self) -> &str {
        self.name.as_deref().or(self.base_type.as_deref()).unwrap_or("?")
    }

    pub fn mods_of(&self, kind: ModKind) -> impl Iterator<Item = &ItemMod> {
        self.mods.iter().filter(move |m| m.kind == kind)
    }

    pub fn prefix_count(&self) -> usize {
        self.mods.iter().filter(|m| m.affix == Some(Affix::Prefix)).count()
    }

    pub fn suffix_count(&self) -> usize {
        self.mods.iter().filter(|m| m.affix == Some(Affix::Suffix)).count()
    }
}
