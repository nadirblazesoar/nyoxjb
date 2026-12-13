// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! The item being crafted.

use crate::data::{ModIdx, ModKind, data};
use crate::rng::Rng;
use crate::rules::rules;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Prefix,
    Suffix,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Self::Prefix => Self::Suffix,
            Self::Suffix => Self::Prefix,
        }
    }
}

/// A modifier on the item: a known modifier with its rolled values, or a line the
/// import could not map to the bundled data (kept as text).
#[derive(Debug, Clone, PartialEq)]
pub struct RolledMod {
    pub id: Option<ModIdx>,
    /// Prefix / suffix (unknown for implicits and some unmapped lines).
    pub side: Option<Side>,
    /// One value per range of the modifier text.
    pub values: Vec<f64>,
    pub fractured: bool,
    pub desecrated: bool,
    /// Text of an unmapped modifier (as copied, numbers included).
    pub unknown_text: Option<String>,
}

impl RolledMod {
    /// A known modifier with freshly rolled values.
    pub fn roll(id: ModIdx, rng: &mut Rng) -> Self {
        let m = data().m(id);
        Self {
            id: Some(id),
            side: m.kind.side(),
            values: m.ranges().map(|(a, b, d)| rng.roll(a, b, d)).collect(),
            fractured: false,
            desecrated: m.is_desecrated(),
            unknown_text: None,
        }
    }

    /// A known modifier with every value in the middle of its range.
    pub fn middle(id: ModIdx) -> Self {
        let m = data().m(id);
        Self {
            id: Some(id),
            side: m.kind.side(),
            values: m
                .ranges()
                .map(|(a, b, d)| {
                    let k = 10f64.powi(i32::from(d));
                    ((a + b) / 2.0 * k).round() / k
                })
                .collect(),
            fractured: false,
            desecrated: m.is_desecrated(),
            unknown_text: None,
        }
    }

    pub fn unknown(text: String, side: Option<Side>) -> Self {
        Self {
            id: None,
            side,
            values: Vec::new(),
            fractured: false,
            desecrated: false,
            unknown_text: Some(text),
        }
    }

    /// Display text with the rolled values.
    pub fn text(&self) -> String {
        match self.id {
            Some(id) => data().m(id).render(&self.values),
            None => self.unknown_text.clone().unwrap_or_default(),
        }
    }

    /// Required level of the modifier (unknown modifiers count as 0).
    pub fn level(&self) -> u32 {
        self.id.map_or(0, |i| data().m(i).level)
    }

    pub fn groups(&self) -> &'static [String] {
        self.id.map_or(&[], |i| data().m(i).groups.as_slice())
    }

    /// Can be removed or changed by currency (fractured modifiers are locked).
    pub fn removable(&self) -> bool {
        !self.fractured
    }

    /// Where each value sits inside its range, 0 = lowest, 1 = highest.
    pub fn roll_quality(&self) -> Option<f64> {
        let m = data().m(self.id?);
        let mut sum = 0.0;
        let mut n = 0.0;
        for ((a, b, _), v) in m.ranges().zip(&self.values) {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            sum += if hi > lo {
                ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
            } else {
                1.0
            };
            n += 1.0;
        }
        (n > 0.0).then(|| sum / n)
    }
}

/// The crafted item: base, item level, rarity and modifiers.
#[derive(Debug, Clone, PartialEq)]
pub struct CraftItem {
    /// Index into [`crate::data::CraftData::bases`].
    pub base: usize,
    pub ilvl: u32,
    pub rarity: Rarity,
    pub implicits: Vec<RolledMod>,
    /// Corruption enchantments.
    pub enchants: Vec<RolledMod>,
    /// Socketed runes of an imported item (text only; crafting keeps them).
    pub runes: Vec<RolledMod>,
    /// Prefixes and suffixes (each with its `side`), in the order they were added.
    pub affixes: Vec<RolledMod>,
    /// Quality, % (0 without any).
    pub quality: u32,
    pub corrupted: bool,
    /// Rune sockets added by corruption (the base sockets are not modelled).
    pub extra_sockets: u8,
    /// Name of an imported Magic / Rare item.
    pub name: Option<String>,
}

impl CraftItem {
    /// A Normal base with rolled implicits.
    pub fn new(base: usize, ilvl: u32, rng: &mut Rng) -> Self {
        let b = &data().bases[base];
        Self {
            base,
            ilvl: ilvl.clamp(1, 100),
            rarity: Rarity::Normal,
            implicits: b.implicits.iter().map(|&i| RolledMod::roll(i, rng)).collect(),
            enchants: Vec::new(),
            runes: Vec::new(),
            affixes: Vec::new(),
            quality: 0,
            corrupted: false,
            extra_sockets: 0,
            name: None,
        }
    }

    pub fn base_name(&self) -> &'static str {
        &data().bases[self.base].name
    }

    pub fn class(&self) -> &'static str {
        data().class_of(self.base)
    }

    /// Maximum (prefixes, suffixes) for the current rarity.
    pub fn limits(&self) -> (usize, usize) {
        limits_for(self.base, self.rarity)
    }

    pub fn count(&self, side: Side) -> usize {
        self.affixes.iter().filter(|m| m.side == Some(side)).count()
    }

    pub fn open(&self, side: Side) -> usize {
        let (p, s) = self.limits();
        let max = if side == Side::Prefix { p } else { s };
        max.saturating_sub(self.count(side))
    }

    pub fn of_side(&self, side: Side) -> impl Iterator<Item = &RolledMod> {
        self.affixes.iter().filter(move |m| m.side == Some(side))
    }

    pub fn has_fractured(&self) -> bool {
        self.affixes.iter().any(|m| m.fractured)
    }

    pub fn has_desecrated(&self) -> bool {
        self.affixes.iter().any(|m| m.desecrated)
    }

    /// Groups taken by the item's modifiers.
    pub fn taken_groups(&self) -> Vec<&'static str> {
        self.affixes
            .iter()
            .flat_map(|m| m.groups().iter().map(String::as_str))
            .collect()
    }

    pub fn group_taken(&self, id: ModIdx) -> bool {
        let taken = self.taken_groups();
        data().m(id).groups.iter().any(|g| taken.contains(&g.as_str()))
    }

    /// The item as the game's English copy text, for Path of Building. Normal and Magic
    /// items are written as Rare: Path of Building reads a Rare's base from its own line,
    /// and the rarity changes nothing in the calculation.
    pub fn copy_text(&self) -> String {
        let name = self
            .name
            .as_deref()
            .filter(|_| self.rarity == Rarity::Rare)
            .unwrap_or("Crafted Item");
        let mut out = format!(
            "Item Class: {}\nRarity: Rare\n{name}\n{}\n--------\n{}Item Level: {}\n",
            game_class(self.class()),
            self.base_name(),
            if self.quality > 0 {
                format!("Quality: +{}% (augmented)\n--------\n", self.quality)
            } else {
                String::new()
            },
            self.ilvl
        );
        for (mods, tag) in [
            (&self.enchants, " (enchant)"),
            (&self.runes, " (rune)"),
            (&self.implicits, " (implicit)"),
            (&self.affixes, ""),
        ] {
            let lines: Vec<String> = mods
                .iter()
                .flat_map(|m| {
                    m.text()
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(|l| format!("{l}{tag}"))
                        .collect::<Vec<_>>()
                })
                .collect();
            if !lines.is_empty() {
                out.push_str("--------\n");
                out.push_str(&lines.join("\n"));
                out.push('\n');
            }
        }
        if self.corrupted {
            out.push_str("--------\nCorrupted\n");
        }
        out
    }

    /// Display name: the imported name, else `<rarity> <base>`.
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.base_name().to_owned())
    }
}

/// The game's item class (`Item Class:` line) for a bundled class (`Ring`, `Warstaff`).
pub fn game_class(class: &str) -> &str {
    match class {
        "Helmet" => "Helmets",
        "Body Armour" => "Body Armours",
        "Amulet" => "Amulets",
        "Ring" => "Rings",
        "Belt" => "Belts",
        "Quiver" => "Quivers",
        "TowerShield" | "Targe" | "CrestShield" => "Shields",
        "Buckler" => "Bucklers",
        "Focus" => "Foci",
        "One Hand Sword" => "One Hand Swords",
        "Two Hand Sword" => "Two Hand Swords",
        "One Hand Axe" => "One Hand Axes",
        "Two Hand Axe" => "Two Hand Axes",
        "One Hand Mace" => "One Hand Maces",
        "Two Hand Mace" => "Two Hand Maces",
        "Sceptre" => "Sceptres",
        "Flail" => "Flails",
        "Spear" => "Spears",
        "Claw" => "Claws",
        "Dagger" => "Daggers",
        "Wand" => "Wands",
        "Staff" => "Staves",
        "Warstaff" => "Quarterstaves",
        "Bow" => "Bows",
        "Crossbow" => "Crossbows",
        "Talisman" => "Talismans",
        "TrapTool" => "Traps",
        "Jewel" => "Jewels",
        other => other,
    }
}

/// Affix limits of a base at a rarity (magic 1 + 1, rare 3 + 3, rare jewels 2 + 2).
pub fn limits_for(base: usize, rarity: Rarity) -> (usize, usize) {
    let l = &rules().limits;
    let [p, s] = match rarity {
        Rarity::Normal => [0, 0],
        Rarity::Magic => l.magic,
        Rarity::Rare if data().is_jewel(base) => l.rare_jewel,
        Rarity::Rare => l.rare,
    };
    (p, s)
}

/// Kind of a known modifier, if any.
pub fn kind_of(m: &RolledMod) -> Option<ModKind> {
    m.id.map(|i| data().m(i).kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_base_rolls_implicits() {
        let d = data();
        let ring = d.base_by_name("Ruby Ring").unwrap();
        let item = CraftItem::new(ring, 82, &mut Rng::new(3));
        assert_eq!(item.rarity, Rarity::Normal);
        assert_eq!(item.implicits.len(), 1);
        let v = item.implicits[0].values[0];
        assert!((20.0..=30.0).contains(&v), "{v}");
        assert!(item.implicits[0].text().contains("Fire Resistance"));
        assert_eq!(item.limits(), (0, 0));
        assert_eq!(limits_for(ring, Rarity::Rare), (3, 3));
        let jewel = d.base_by_name("Ruby").unwrap();
        assert_eq!(limits_for(jewel, Rarity::Rare), (2, 2));
    }

    #[test]
    fn copy_text_reads_back() {
        let text = "Item Class: Rings\nRarity: Rare\nGlyph Hold\nRuby Ring\n--------\nItem Level: 80\n--------\n\
                    +25% to Fire Resistance (implicit)\n--------\n+120 to maximum Life\n+30% to Cold Resistance\n";
        let item = crate::import::import_text(text).unwrap().item;
        let out = item.copy_text();
        assert!(
            out.starts_with("Item Class: Rings\nRarity: Rare\nGlyph Hold\nRuby Ring\n"),
            "{out}"
        );
        assert!(out.contains("+25% to Fire Resistance (implicit)"), "{out}");
        assert!(out.contains("+120 to maximum Life\n"), "{out}");
        let back = crate::import::import_text(&out).unwrap().item;
        assert_eq!(back.affixes.len(), item.affixes.len());
        assert_eq!(back.implicits.len(), 1);
        // A Normal base is written as Rare (Path of Building reads its base line).
        let ring = data().base_by_name("Ruby Ring").unwrap();
        let plain = CraftItem::new(ring, 82, &mut Rng::new(1)).copy_text();
        assert!(plain.contains("Rarity: Rare\nCrafted Item\nRuby Ring\n"), "{plain}");
    }
}
