// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Currency and omen rules (`data/rules.json`, copied from the hand-written
//! `tools/craft_rules.json`; every entry cites its source).

use std::sync::OnceLock;

use serde::Deserialize;

const RULES_JSON: &str = include_str!("../data/rules.json");

/// What a currency does; the simulator implements each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurrencyKind {
    Transmute,
    Augment,
    Regal,
    Exalt,
    Chaos,
    Alchemy,
    Annul,
    Divine,
    Fracture,
    Vaal,
}

/// Orb / Greater / Perfect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurrencyTier {
    Orb,
    Greater,
    Perfect,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CurrencyDef {
    pub id: String,
    /// Official English item name (also the poe.ninja name).
    pub name: String,
    pub kind: CurrencyKind,
    pub tier: CurrencyTier,
    /// Added modifiers are at least this level; the item level must reach it.
    #[serde(default)]
    pub min_mod_level: Option<u32>,
    /// Fracturing Orb: number of fracturable modifiers needed.
    #[serde(default)]
    pub min_fracturable: Option<usize>,
    /// Summary of the in-game description.
    pub effect: String,
    pub source: Vec<String>,
    /// `false` when the research could not confirm a value on a primary source.
    #[serde(default = "yes")]
    pub verified: bool,
    /// Vaal Orb: outcome ids.
    #[serde(default)]
    pub outcomes: Vec<String>,
}

fn yes() -> bool {
    true
}

/// What an omen changes about the next matching currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmenEffect {
    AddPrefix,
    AddSuffix,
    AddTwo,
    RemoveLowest,
    RemovePrefix,
    RemoveSuffix,
    RemoveTwo,
    MaxPrefixes,
    MaxSuffixes,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OmenDef {
    pub id: String,
    pub name: String,
    /// Currency kinds (`exalt`, `chaos`, …) or `essence_swap` (Perfect / corrupted essences).
    #[serde(rename = "for")]
    pub applies_to: Vec<String>,
    pub effect: OmenEffect,
    /// `false`: no longer obtainable in the current game (still modelled).
    #[serde(default = "yes")]
    pub obtainable: bool,
    pub text: String,
    pub source: Vec<String>,
}

impl OmenDef {
    pub fn applies_to_kind(&self, kind: CurrencyKind) -> bool {
        let key = match kind {
            CurrencyKind::Transmute => "transmute",
            CurrencyKind::Augment => "augment",
            CurrencyKind::Regal => "regal",
            CurrencyKind::Exalt => "exalt",
            CurrencyKind::Chaos => "chaos",
            CurrencyKind::Alchemy => "alchemy",
            CurrencyKind::Annul => "annul",
            CurrencyKind::Divine => "divine",
            CurrencyKind::Fracture => "fracture",
            CurrencyKind::Vaal => "vaal",
        };
        self.applies_to.iter().any(|a| a == key)
    }

    pub fn applies_to_essence_swap(&self) -> bool {
        self.applies_to.iter().any(|a| a == "essence_swap")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Limits {
    pub magic: [usize; 2],
    pub rare: [usize; 2],
    pub rare_jewel: [usize; 2],
}

#[derive(Debug, Clone, Deserialize)]
pub struct EssenceRules {
    /// Essence families that remove a modifier and add theirs (corrupted essences).
    pub remove_then_add_types: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rules {
    pub game_version: String,
    pub limits: Limits,
    pub currencies: Vec<CurrencyDef>,
    pub essences: EssenceRules,
    pub omens: Vec<OmenDef>,
    /// Plain-language list of what is not known (shown in the UI).
    pub unknowns: Vec<String>,
}

impl Rules {
    pub fn currency(&self, id: &str) -> Option<&CurrencyDef> {
        self.currencies.iter().find(|c| c.id == id)
    }

    pub fn currency_index(&self, id: &str) -> Option<usize> {
        self.currencies.iter().position(|c| c.id == id)
    }

    pub fn omen(&self, id: &str) -> Option<&OmenDef> {
        self.omens.iter().find(|o| o.id == id)
    }
}

/// The bundled rules (parsed on first use).
pub fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(RULES_JSON).expect("bundled rules.json is valid"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_load_with_floors() {
        let r = rules();
        assert_eq!(r.limits.magic, [1, 1]);
        assert_eq!(r.limits.rare, [3, 3]);
        let floor = |id: &str| r.currency(id).unwrap().min_mod_level;
        assert_eq!(floor("greater_transmute"), Some(44));
        assert_eq!(floor("perfect_aug"), Some(70));
        assert_eq!(floor("greater_exalt"), Some(35));
        assert_eq!(floor("perfect_chaos"), Some(50));
        assert_eq!(floor("exalt"), None);
        assert!(r.currencies.iter().all(|c| !c.source.is_empty()));
        assert!(r.omens.iter().all(|o| !o.source.is_empty()));
        assert!(r.omen("whittling").unwrap().applies_to_kind(CurrencyKind::Chaos));
    }
}
