// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Which damage types a skill deals.
//!
//! Path of Building (PoE 2) exports no per-element damage: `Modules/Build.lua`
//! (`Build:Save`) writes the main skill's sidebar numbers as `<PlayerStat>` (hit DPS,
//! damage over time, ignite / bleed / poison DPS, …; `Modules/BuildDisplayStats.lua`)
//! and one total per skill as `<FullDPSSkill stat value>`. So the damage types here are
//! read from what is known, never estimated as numbers:
//! * [`Source::Skill`]: the active gem's tags (`Fire`, `Cold`, …); an attack without an
//!   element tag deals its weapon's physical damage;
//! * [`Source::Support`]: a support gem in the group adds the type ("Gain Chaos damage",
//!   "Gains damage as extra Lightning damage", "granting extra Chaos damage");
//! * [`Source::Ailment`]: Path of Building computed ignite (fire), bleeding (physical)
//!   or poison (chaos) damage for the skill;
//! * [`Source::Build`]: the build converts damage to, or gains extra damage as, that
//!   type (allocated passives, keystones, gear: "… Converted to Fire Damage",
//!   "… as Extra Cold Damage"), which applies to every skill the mod covers.

use crate::data::{gems, passive_tree};
use crate::model::{Character, SkillGroup};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Element {
    Physical,
    Fire,
    Cold,
    Lightning,
    Chaos,
}

impl Element {
    pub const ALL: [Self; 5] = [Self::Physical, Self::Fire, Self::Cold, Self::Lightning, Self::Chaos];

    pub fn name(self) -> &'static str {
        match self {
            Self::Physical => "Physical",
            Self::Fire => "Fire",
            Self::Cold => "Cold",
            Self::Lightning => "Lightning",
            Self::Chaos => "Chaos",
        }
    }

    fn from_tag(tag: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.name().eq_ignore_ascii_case(tag))
    }
}

/// Why a skill is listed with a damage type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Source {
    Skill,
    Support,
    Ailment,
    Build,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementTag {
    pub element: Element,
    pub source: Source,
}

/// Whether the group is a damaging skill (an attack or spell, or Path of Building has a
/// number for it) — buffs, auras and meta gems get no damage types.
pub fn deals_damage(g: &SkillGroup) -> bool {
    if g.calc.is_some() || !g.dps.is_empty() {
        return true;
    }
    let Some(main) = g.main() else {
        return false;
    };
    gems()
        .find(&main.gem_id, &main.skill_id, &main.name)
        .is_some_and(|i| matches!(i.kind.as_str(), "Attack" | "Spell"))
}

/// The damage types of skill group `g` of `ch`, in [`Element::ALL`] order; each type
/// once, with its strongest reason (skill tag, then ailment, then build mod).
pub fn skill_elements(ch: &Character, g: &SkillGroup) -> Vec<ElementTag> {
    if !deals_damage(g) {
        return Vec::new();
    }
    let mut found: Vec<ElementTag> = Vec::new();
    let mut add = |element, source| {
        if !found.iter().any(|t: &ElementTag| t.element == element) {
            found.push(ElementTag { element, source });
        }
    };
    if let Some(main) = g.main() {
        let info = gems().find(&main.gem_id, &main.skill_id, &main.name);
        let tags: Vec<Element> = info
            .map(|i| i.tags.iter().filter_map(|t| Element::from_tag(t)).collect())
            .unwrap_or_default();
        for e in &tags {
            add(*e, Source::Skill);
        }
        if tags.is_empty() && info.is_some_and(|i| i.kind == "Attack") {
            add(Element::Physical, Source::Skill);
        }
    }
    for sup in g.supports() {
        if let Some(e) = gems()
            .find(&sup.gem_id, &sup.skill_id, &sup.name)
            .and_then(|i| support_gain(&i.description))
        {
            add(e, Source::Support);
        }
    }
    if let Some(c) = &g.calc {
        let some = |v: Option<f64>| v.is_some_and(|v| v > 0.0);
        if some(c.ignite) {
            add(Element::Fire, Source::Ailment);
        }
        if some(c.bleed) {
            add(Element::Physical, Source::Ailment);
        }
        if some(c.poison) {
            add(Element::Chaos, Source::Ailment);
        }
    }
    for e in build_gains(ch) {
        add(e, Source::Build);
    }
    found.sort_by_key(|t| t.element);
    found
}

/// Damage types the build converts damage to or gains extra damage as (allocated
/// passives, gear and jewels), in [`Element::ALL`] order.
pub fn build_gains(ch: &Character) -> Vec<Element> {
    let mut texts: Vec<&str> = Vec::new();
    for item in ch.equipment.iter().chain(&ch.jewels) {
        texts.extend(item.mods.iter().map(|(_, t)| t.as_str()));
    }
    for k in &ch.keystones {
        texts.extend(k.stats.iter().map(String::as_str));
    }
    if let Some(spec) = &ch.tree {
        let tree = passive_tree();
        for n in spec.nodes.iter().filter_map(|id| tree.node(*id)) {
            texts.extend(tree.stats(n).iter().map(String::as_str));
        }
    }
    let mut out: Vec<Element> = texts.into_iter().filter_map(gain_of).collect();
    out.sort();
    out.dedup();
    out
}

/// The damage type a support's description says it adds to the supported skill:
/// "… causing it to Gain Chaos damage", "Gains damage as extra Lightning damage",
/// "granting extra Chaos damage". Supports that give the damage to someone else
/// ("… to nearby Allies") or only shape existing damage do not count.
fn support_gain(description: &str) -> Option<Element> {
    let lower = description.to_ascii_lowercase();
    if lower.contains("allies") || lower.contains("thorns") {
        return None;
    }
    Element::ALL.into_iter().find(|e| {
        let name = e.name().to_ascii_lowercase();
        [
            format!("gain {name} damage"),
            format!("as extra {name} damage"),
            format!("granting extra {name} damage"),
            format!("grants extra {name} damage"),
            format!("deal extra {name} damage"),
        ]
        .iter()
        .any(|p| lower.contains(p.as_str()))
    })
}

/// "75% of Damage Converted to Fire Damage", "Gain 22% of Damage as Extra Cold Damage"
/// → the damage type gained.
fn gain_of(text: &str) -> Option<Element> {
    let lower = text.to_ascii_lowercase();
    ["converted to ", "as extra "].iter().find_map(|marker| {
        let rest = &lower[lower.find(marker)? + marker.len()..];
        let word = rest.split_whitespace().next()?;
        rest.split_whitespace()
            .nth(1)
            .filter(|w| w.starts_with("damage"))
            .and_then(|_| Element::from_tag(word))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Gem, MainSkillCalc};

    fn gem(name: &str, support: bool) -> Gem {
        Gem {
            name: name.into(),
            gem_id: String::new(),
            skill_id: String::new(),
            level: Some(20),
            quality: None,
            support,
            icon: None,
        }
    }

    fn group(name: &str) -> SkillGroup {
        SkillGroup {
            gems: vec![gem(name, false)],
            ..Default::default()
        }
    }

    fn character() -> Character {
        crate::pob::parse_xml("<PathOfBuilding2><Build level=\"1\"/></PathOfBuilding2>").unwrap()
    }

    #[test]
    fn supports_that_add_a_damage_type() {
        let d = |s: &str| support_gain(s);
        assert_eq!(
            d("Supports any Skill that Hits, causing it to Gain Chaos damage but cost more Mana."),
            Some(Element::Chaos)
        );
        assert_eq!(
            d("Every third shot with Supported Skills Gains damage as extra Lightning damage."),
            Some(Element::Lightning)
        );
        assert_eq!(
            d("Supports Skills that Hit, granting extra Chaos damage and causing Chaos damage to Break Armour."),
            Some(Element::Chaos)
        );
        assert_eq!(
            d("Totems generate a Font of Anger which grants extra Fire damage to nearby Allies."),
            None
        );
        assert_eq!(d("Supports Melee Attacks, causing them to Stun more."), None);
        // In a group: the attack's physical damage plus the support's chaos.
        let ch = character();
        let mut g = group("Blade of Night");
        g.gems.push(gem("Chaos Attunement", true));
        let found: Vec<(Element, Source)> = skill_elements(&ch, &g)
            .into_iter()
            .map(|t| (t.element, t.source))
            .collect();
        assert_eq!(
            found,
            vec![(Element::Physical, Source::Skill), (Element::Chaos, Source::Support)]
        );
    }

    #[test]
    fn gains_from_mod_text() {
        assert_eq!(gain_of("75% of Damage Converted to Fire Damage"), Some(Element::Fire));
        assert_eq!(gain_of("Gain 22% of Damage as Extra Cold Damage"), Some(Element::Cold));
        assert_eq!(
            gain_of("Gain 10% of Physical Damage as Extra Chaos Damage"),
            Some(Element::Chaos)
        );
        assert_eq!(gain_of("+40% to Fire Resistance"), None);
        assert_eq!(gain_of("Converted to Elemental Damage"), None);
    }

    #[test]
    fn elements_from_tags_ailments_and_build() {
        let mut ch = character();
        let tags = |ch: &Character, g: &SkillGroup| -> Vec<(Element, Source)> {
            skill_elements(ch, g)
                .into_iter()
                .map(|t| (t.element, t.source))
                .collect()
        };
        assert_eq!(tags(&ch, &group("Fireball")), [(Element::Fire, Source::Skill)]);
        assert_eq!(tags(&ch, &group("Spark")), [(Element::Lightning, Source::Skill)]);
        // Buffs deal no damage of their own.
        assert!(tags(&ch, &group("Archmage")).is_empty());
        // Ignite computed by Path of Building; Chaos only through a gear mod.
        let mut fw = group("Flame Wall");
        fw.calc = Some(MainSkillCalc {
            bleed: Some(10.0),
            ..Default::default()
        });
        ch.equipment.push(crate::model::Item {
            slot: "Ring".into(),
            name: "Rune Loop".into(),
            type_line: "Ruby Ring".into(),
            base_type: "Ruby Ring".into(),
            rarity: crate::model::Rarity::Rare,
            icon: None,
            item_level: None,
            level_req: None,
            corrupted: false,
            mods: vec![(
                crate::model::ModKind::Explicit,
                "Gain 10% of Damage as Extra Chaos Damage".into(),
            )],
            properties: Vec::new(),
            socketed: Vec::new(),
        });
        assert_eq!(
            tags(&ch, &fw),
            [
                (Element::Physical, Source::Ailment),
                (Element::Fire, Source::Skill),
                (Element::Chaos, Source::Build),
            ]
        );
    }
}
