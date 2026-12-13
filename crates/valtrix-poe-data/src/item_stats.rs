//! Derived numbers from an item's properties block: weapon DPS and defences.
//! Everything is computed from what the game printed; nothing is guessed.

use crate::item::ItemData;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WeaponStats {
    pub physical: Option<(f64, f64)>,
    /// Sum of all elemental damage ranges.
    pub elemental: Option<(f64, f64)>,
    pub chaos: Option<(f64, f64)>,
    pub aps: Option<f64>,
    /// Percent, e.g. 5.0 for 5.00%.
    pub crit: Option<f64>,
    pub physical_dps: f64,
    pub elemental_dps: f64,
    pub chaos_dps: f64,
    /// Physical DPS if the item had 20% quality (only when it has less and is not corrupted).
    pub physical_dps_q20: Option<f64>,
}

impl WeaponStats {
    pub fn total_dps(&self) -> f64 {
        self.physical_dps + self.elemental_dps + self.chaos_dps
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DefenceStats {
    pub armour: Option<f64>,
    pub evasion: Option<f64>,
    pub energy_shield: Option<f64>,
    /// Percent.
    pub block: Option<f64>,
    pub spirit: Option<f64>,
}

impl DefenceStats {
    pub fn is_empty(&self) -> bool {
        self.armour.is_none()
            && self.evasion.is_none()
            && self.energy_shield.is_none()
            && self.block.is_none()
            && self.spirit.is_none()
    }
}

fn number(s: &str) -> Option<f64> {
    let t: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    t.trim_matches('-').parse().ok()
}

/// All `a-b` ranges in a property value (`27-36 (fire), 9-13 (cold)`).
fn ranges(v: &str) -> Vec<(f64, f64)> {
    v.split(',')
        .filter_map(|part| {
            let part = part.split('(').next()?.trim();
            let (a, b) = part.split_once('-')?;
            Some((number(a)?, number(b)?))
        })
        .collect()
}

fn sum(rs: &[(f64, f64)]) -> Option<(f64, f64)> {
    (!rs.is_empty()).then(|| rs.iter().fold((0.0, 0.0), |acc, r| (acc.0 + r.0, acc.1 + r.1)))
}

impl ItemData {
    fn prop(&self, name: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .and_then(|p| p.value.as_deref())
    }

    /// Weapon numbers, if the item has a physical/elemental damage line and attack speed.
    pub fn weapon_stats(&self) -> Option<WeaponStats> {
        let aps = self.prop("Attacks per Second").and_then(number);
        let physical = self.prop("Physical Damage").map(ranges).and_then(|r| sum(&r));
        let mut ele = self.prop("Elemental Damage").map(ranges).unwrap_or_default();
        for name in ["Fire Damage", "Cold Damage", "Lightning Damage"] {
            ele.extend(self.prop(name).map(ranges).unwrap_or_default());
        }
        let elemental = sum(&ele);
        let chaos = self.prop("Chaos Damage").map(ranges).and_then(|r| sum(&r));
        if physical.is_none() && elemental.is_none() && chaos.is_none() {
            return None;
        }
        let crit = self.prop("Critical Hit Chance").and_then(number);
        let dps = |r: Option<(f64, f64)>| match (r, aps) {
            (Some((a, b)), Some(s)) => (a + b) / 2.0 * s,
            _ => 0.0,
        };
        let physical_dps = dps(physical);

        // Quality adds to the local "increased Physical Damage" multiplier.
        let quality = f64::from(self.quality.unwrap_or(0).max(0));
        let physical_dps_q20 = (physical_dps > 0.0 && quality < 20.0 && !self.flags.corrupted).then(|| {
            let increased: f64 = self
                .mods
                .iter()
                .flat_map(|m| &m.lines)
                .filter(|l| l.template == "#% increased Physical Damage")
                .filter_map(|l| l.primary_value())
                .sum();
            physical_dps / (1.0 + (increased + quality) / 100.0) * (1.0 + (increased + 20.0) / 100.0)
        });

        Some(WeaponStats {
            physical,
            elemental,
            chaos,
            aps,
            crit,
            physical_dps,
            elemental_dps: dps(elemental),
            chaos_dps: dps(chaos),
            physical_dps_q20,
        })
    }

    pub fn defence_stats(&self) -> DefenceStats {
        DefenceStats {
            armour: self.prop("Armour").and_then(number),
            evasion: self.prop("Evasion Rating").and_then(number),
            energy_shield: self.prop("Energy Shield").and_then(number),
            block: self.prop("Block chance").and_then(number),
            spirit: self.prop("Spirit").and_then(number),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::parse_item;

    fn fixture(name: &str) -> crate::ItemData {
        let p = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        parse_item(&std::fs::read_to_string(p).unwrap()).unwrap().item
    }

    #[test]
    fn bow_dps() {
        // Physical 36-61, elemental 27-36 + 9-13 + 5-82, 1.20 APS.
        let w = fixture("RareItem").weapon_stats().unwrap();
        assert!((w.physical_dps - 58.2).abs() < 0.01);
        assert!((w.elemental_dps - 103.2).abs() < 0.01);
        assert!((w.total_dps() - 161.4).abs() < 0.01);
        assert_eq!(w.crit, Some(5.0));
        // No quality, no increased physical: Q20 adds 20%.
        assert!((w.physical_dps_q20.unwrap() - 58.2 * 1.2).abs() < 0.01);
    }

    #[test]
    fn armour_defences() {
        let it = fixture("ArmourHighValueRareItem");
        assert!(it.weapon_stats().is_none());
        assert_eq!(it.defence_stats().armour, Some(3075.0));
        let helm = fixture("BloodMagicHelmet").defence_stats();
        assert_eq!((helm.evasion, helm.energy_shield), (Some(63.0), Some(32.0)));
    }
}
