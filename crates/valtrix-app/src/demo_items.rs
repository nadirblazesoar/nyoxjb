//! Real PoE 2 item texts bundled for developer screenshots
//! (from Exiled Exchange 2 test fixtures, MIT — see tests/fixtures/items/ee2/LICENSE-EE2).

use valtrix_poe_data::parse_item;

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("../../../tests/fixtures/items/ee2/", $name, ".txt"))
    };
}

const TEXTS: &[&str] = &[
    fixture!("RareItem"),
    fixture!("ArmourHighValueRareItem"),
    fixture!("HighDamageRareItem"),
    fixture!("NewExplicitTypeDefinitions"),
    fixture!("TwoImplicitItem"),
    fixture!("RareWithImplicit"),
    fixture!("WandRareItem"),
    fixture!("BowThreeAugments"),
    fixture!("UniqueItem"),
    fixture!("MagicItem"),
    fixture!("CharmQuality"),
    fixture!("RareMap"),
    fixture!("NormalItem"),
    fixture!("UncutSkillGem"),
    "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 2/10\n",
    "Item Class: Skill Gems\nRarity: Gem\nFireball\n--------\nSpell, AoE, Projectile, Fire, Duration\nLevel: 14\nMana Cost: 43\nCast Time: 1.20 sec\n--------\nRequires: Level 58, 132 Int\n--------\nSockets: G G G \n--------\nLaunches a large ball of Fire which explodes on impact.\n",
];

/// The bundled texts that parse (developer screenshots check one of them).
pub fn load() -> Vec<&'static str> {
    TEXTS
        .iter()
        .copied()
        .filter(|text| match parse_item(text) {
            Ok(_) => true,
            Err(e) => {
                tracing::warn!("bundled demo item failed to parse: {e}");
                false
            }
        })
        .collect()
}
