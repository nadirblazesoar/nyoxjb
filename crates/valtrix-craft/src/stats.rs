// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! The item's own numbers: damage, attack speed and crit of a weapon, defences of
//! armour. Computed from the base, quality and local modifiers the way Path of Building
//! does (quality multiplies, damage is rounded per end of the range).

use crate::data::{Props, data, template};
use crate::item::CraftItem;

/// What an item is judged by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Metric {
    /// Damage per second of a weapon.
    Dps,
    /// Armour, evasion and energy shield together.
    Defence,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ItemStats {
    /// Damage per hit, `[min, max]`.
    pub physical: [f64; 2],
    pub fire: [f64; 2],
    pub cold: [f64; 2],
    pub lightning: [f64; 2],
    pub chaos: [f64; 2],
    /// Attacks per second (0: not a weapon).
    pub aps: f64,
    /// Critical hit chance, %.
    pub crit: f64,
    pub armour: f64,
    pub evasion: f64,
    pub energy_shield: f64,
    /// Block chance, %.
    pub block: f64,
}

fn avg(r: [f64; 2]) -> f64 {
    (r[0] + r[1]) / 2.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The plain numbers of a line, in order (digits inside words are skipped).
fn numbers(line: &str) -> Vec<f64> {
    line.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .filter_map(|w| w.trim_matches('.').parse().ok())
        .collect()
}

impl ItemStats {
    /// `lines`: the modifier lines in English, with their values.
    pub fn new<'a>(base: &Props, quality: f64, lines: impl IntoIterator<Item = &'a str>) -> Self {
        let first = |v: Option<crate::data::PropVal>| v.map_or(0.0, |p| p.max());
        let mut flat = [
            [first(base.phys_min), first(base.phys_max)],
            [0.0; 2],
            [0.0; 2],
            [0.0; 2],
            [0.0; 2],
        ];
        let (mut phys, mut speed, mut crit_inc) = (0.0, 0.0, 0.0);
        let mut crit = first(base.crit) / 100.0;
        // Armour, evasion, energy shield: flat and increased.
        let mut def = [first(base.armour), first(base.evasion), first(base.energy_shield)];
        let mut def_inc = [0.0; 3];
        let (mut block, mut block_inc) = (first(base.block), 0.0);
        for line in lines.into_iter().flat_map(str::lines) {
            let t = template(line);
            let t = t.trim().trim_start_matches('+');
            let n = numbers(line);
            let Some(&v) = n.first() else { continue };
            if let Some(kind) = t
                .strip_prefix("Adds # to # ")
                .and_then(|r| r.strip_suffix(" Damage").or_else(|| r.strip_suffix(" damage")))
            {
                let i = ["Physical", "Fire", "Cold", "Lightning", "Chaos"]
                    .iter()
                    .position(|k| *k == kind);
                if let (Some(i), [a, b, ..]) = (i, n.as_slice()) {
                    flat[i][0] += a;
                    flat[i][1] += b;
                }
                continue;
            }
            let (sign, what) = match (t.strip_prefix("#% increased "), t.strip_prefix("#% reduced ")) {
                (Some(w), _) => (1.0, w),
                (_, Some(w)) => (-1.0, w),
                _ => {
                    match t {
                        "#% to Critical Hit Chance" => crit += v,
                        "# to Armour" => def[0] += v,
                        "# to Evasion Rating" => def[1] += v,
                        "# to maximum Energy Shield" => def[2] += v,
                        "#% Chance to Block" | "#% to Block chance" => block += v,
                        _ => {}
                    }
                    continue;
                }
            };
            let v = v * sign;
            match what {
                "Physical Damage" => phys += v,
                "Attack Speed" => speed += v,
                "Critical Hit Chance" => crit_inc += v,
                "Block chance" => block_inc += v,
                _ => {
                    let parts: Vec<Option<usize>> = what
                        .split(" and ")
                        .flat_map(|p| p.split(", "))
                        .map(|p| match p {
                            "Armour" => Some(0),
                            "Evasion" | "Evasion Rating" => Some(1),
                            "Energy Shield" => Some(2),
                            _ => None,
                        })
                        .collect();
                    if parts.iter().all(Option::is_some) {
                        for i in parts.into_iter().flatten() {
                            def_inc[i] += v;
                        }
                    }
                }
            }
        }
        let pct = |v: f64| 1.0 + v / 100.0;
        let mut out = Self::default();
        let ms = first(base.attack_time);
        if ms > 0.0 && base.phys_max.is_some() {
            out.physical = flat[0].map(|v| (v * pct(phys) * pct(quality)).round());
            [out.fire, out.cold, out.lightning, out.chaos] = [flat[1], flat[2], flat[3], flat[4]];
            out.aps = round2(1000.0 / ms * pct(speed));
            out.crit = round2(crit * pct(crit_inc));
        }
        if base.armour.is_some() || base.evasion.is_some() || base.energy_shield.is_some() {
            let d = |i: usize| (def[i] * pct(def_inc[i]) * pct(quality)).round();
            // A flat modifier of a defence the base does not have still counts.
            [out.armour, out.evasion, out.energy_shield] = [d(0), d(1), d(2)];
        }
        if base.block.is_some() {
            out.block = (block * pct(block_inc)).floor();
        }
        out
    }

    pub fn of(item: &CraftItem) -> Self {
        Self::skipping(item, None)
    }

    /// The numbers without one of the affixes (its index in `affixes`).
    pub fn without(item: &CraftItem, affix: usize) -> Self {
        Self::skipping(item, Some(affix))
    }

    fn skipping(item: &CraftItem, skip: Option<usize>) -> Self {
        let lines: Vec<String> = item
            .implicits
            .iter()
            .chain(&item.enchants)
            .chain(&item.runes)
            .chain(
                item.affixes
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| Some(*i) != skip)
                    .map(|(_, m)| m),
            )
            .map(crate::item::RolledMod::text)
            .collect();
        Self::new(
            &data().bases[item.base].props,
            f64::from(item.quality),
            lines.iter().map(String::as_str),
        )
    }

    pub fn physical_dps(&self) -> f64 {
        avg(self.physical) * self.aps
    }

    pub fn elemental_dps(&self) -> f64 {
        (avg(self.fire) + avg(self.cold) + avg(self.lightning)) * self.aps
    }

    pub fn chaos_dps(&self) -> f64 {
        avg(self.chaos) * self.aps
    }

    pub fn dps(&self) -> f64 {
        self.physical_dps() + self.elemental_dps() + self.chaos_dps()
    }

    /// `None`: the item has no numbers of its own (rings, wands, jewels).
    pub fn metric(&self) -> Option<Metric> {
        if self.aps > 0.0 {
            Some(Metric::Dps)
        } else if self.armour + self.evasion + self.energy_shield > 0.0 {
            Some(Metric::Defence)
        } else {
            None
        }
    }

    /// The value of [`Self::metric`].
    pub fn score(&self) -> f64 {
        if self.aps > 0.0 {
            self.dps()
        } else {
            self.armour + self.evasion + self.energy_shield
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::import_text;

    fn of(base: &str, quality: f64, lines: &[&str]) -> ItemStats {
        let b = data().base_by_name(base).unwrap();
        ItemStats::new(&data().bases[b].props, quality, lines.iter().copied())
    }

    /// Checked against a real dagger's card.
    #[test]
    fn weapon() {
        let s = of(
            "Honed Dagger",
            20.0,
            &[
                "Adds 1 to 40 Lightning Damage",
                "Adds 18 to 34 Physical Damage",
                "Adds 78 to 129 Fire Damage",
                "Adds 8 to 229 Lightning Damage",
                "26% increased Attack Speed",
                "51% increased Critical Hit Chance",
            ],
        );
        assert_eq!(s.physical_dps().round(), 180.0);
        assert_eq!(s.elemental_dps().round(), 582.0);
        assert_eq!(s.dps().round(), 762.0);
        assert_eq!((s.aps, s.crit), (2.4, 22.65));
        assert_eq!(s.metric(), Some(Metric::Dps));
    }

    #[test]
    fn mods_that_are_not_local_damage_are_ignored() {
        let plain = of("Elegant Glaive", 0.0, &[]);
        assert_eq!(plain.physical, [17.0, 59.0]);
        assert_eq!(plain.aps, 1.2);
        let same = of(
            "Elegant Glaive",
            0.0,
            &[
                "40% increased Elemental Damage with Attacks",
                "Companions have 20% increased Attack Speed",
                "10% increased Attack Speed while your Companion is in your Presence",
                "+20% to Critical Damage Bonus",
                "+120 to Accuracy Rating",
            ],
        );
        assert_eq!(plain, same);
        assert!(of("Elegant Glaive", 0.0, &["10% reduced Attack Speed"]).aps < plain.aps);
        assert!(of("Elegant Glaive", 0.0, &["Adds 10 to 20 Chaos damage"]).chaos_dps() > 0.0);
    }

    #[test]
    fn armour() {
        let s = of(
            "Chain Mail",
            20.0,
            &[
                "+75 to Armour",
                "100% increased Armour and Evasion",
                "+50 to maximum Life",
            ],
        );
        assert_eq!((s.armour, s.evasion, s.energy_shield), (240.0, 38.0, 0.0));
        assert_eq!(s.metric(), Some(Metric::Defence));
        assert_eq!(of("Ruby Ring", 20.0, &["+50 to Evasion Rating"]).metric(), None);
    }

    #[test]
    fn contribution_of_an_affix() {
        let item = import_text(
            "Item Class: Spears\nRarity: Rare\nDoom Spike\nElegant Glaive\n--------\nQuality: +20% (augmented)\n\
             --------\nItem Level: 80\n--------\nAdds 10 to 20 Fire Damage (rune)\n--------\n\
             100% increased Physical Damage\n+30% to Cold Resistance\n",
        )
        .unwrap()
        .item;
        assert_eq!(item.quality, 20);
        assert_eq!(item.runes.len(), 1);
        let all = ItemStats::of(&item);
        assert_eq!(all.fire, [10.0, 20.0]);
        assert_eq!(all.physical, [41.0, 142.0]);
        let idx = |t: &str| item.affixes.iter().position(|m| m.text().contains(t)).unwrap();
        assert!(ItemStats::without(&item, idx("Physical")).dps() < all.dps());
        assert_eq!(ItemStats::without(&item, idx("Cold")), all);
        // Quality and runes survive the trip through the game text.
        let back = import_text(&item.copy_text()).unwrap().item;
        assert_eq!(ItemStats::of(&back), all);
    }
}
