// free signals: https://194-242-56-10.sslip.io/m/gh
//! A finished item read against the bundled data: which modifier each of its lines is
//! (tier, prefix / suffix, the essence that grants it) and the item's own numbers.
//!
//! The lines are plain English text with their values, as build tools export them (no
//! affix names): modifiers are matched by text shape and value, the same way as a
//! plain-format item copy (see `import`).

use valtrix_poe_data::modline::{ModLine, parse_mod_line};

use crate::data::{ModKind, data};
use crate::import::{Want, best, find_base};
use crate::item::Side;
use crate::pool::base_pool;
use crate::stats::ItemStats;

/// What a line of the item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// A prefix or suffix (explicit, fractured or crafted).
    Affix,
    /// A desecrated prefix or suffix.
    Desecrated,
    /// Implicit, enchantment, rune: counted in the item's numbers only.
    Other,
}

/// A line matched to a bundled modifier.
#[derive(Debug, Clone, PartialEq)]
pub struct LineInfo {
    /// Tier on this base (1 = best) and the number of tiers; `None` for modifiers
    /// that do not roll on the base (essence-only ones).
    pub tier: Option<(u32, u32)>,
    pub side: Option<Side>,
    /// The essence that grants the modifier, for essence-only modifiers.
    pub essence: Option<&'static str>,
    /// Only an essence gives this modifier.
    pub essence_only: bool,
    /// Required item level of the tier.
    pub level: u32,
    /// The modifier's full range text (`+(100-119) to maximum Life`).
    pub range: &'static str,
    /// Not the first line of a modifier that spans several lines.
    pub continued: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Inspected {
    /// One entry per given line.
    pub lines: Vec<Option<LineInfo>>,
    pub stats: ItemStats,
    /// The base is a weapon (has attack time).
    pub weapon: bool,
}

/// Reads an item: `base_type` (or, for magic items, the whole name in `title`),
/// quality in % and its modifier lines in display order. `affixes`: whether to match
/// prefixes and suffixes (not for uniques, whose modifiers are their own). `None` when
/// the base is not in the bundled data.
pub fn inspect(
    base_type: &str,
    title: &str,
    quality: u32,
    affixes: bool,
    lines: &[(LineKind, &str)],
) -> Option<Inspected> {
    let base = find_base(Some(base_type).filter(|b| !b.is_empty()), Some(title))?;
    let d = data();
    let props = &d.bases[base].props;
    let stats = ItemStats::new(props, f64::from(quality), lines.iter().map(|(_, l)| *l));
    let mut out: Vec<Option<LineInfo>> = vec![None; lines.len()];
    if affixes {
        let parsed: Vec<ModLine> = lines.iter().map(|(_, l)| parse_mod_line(l)).collect();
        let class = d.class_of(base);
        let pool = base_pool(base);
        let mut i = 0;
        while i < lines.len() {
            let kind = lines[i].0;
            let kinds: &[ModKind] = match kind {
                LineKind::Affix => &[ModKind::Prefix, ModKind::Suffix],
                LineKind::Desecrated => &[ModKind::DesecratedPrefix, ModKind::DesecratedSuffix],
                LineKind::Other => {
                    i += 1;
                    continue;
                }
            };
            let mut taken = 1;
            // The longest run of following lines of the same kind that is one modifier.
            for k in (1..=3).rev() {
                if i + k > lines.len() || lines[i..i + k].iter().any(|(x, _)| *x != kind) {
                    continue;
                }
                let run: Vec<&ModLine> = parsed[i..i + k].iter().collect();
                let want = Want {
                    base,
                    kinds,
                    side: None,
                    name: None,
                    tier: None,
                };
                let Some((m, _)) = best(&want, &run) else {
                    continue;
                };
                let def = d.m(m);
                let essence = def.essence_only.then(|| {
                    let of = |pred: &dyn Fn(&crate::data::Essence) -> bool| {
                        d.essences.iter().find(|e| pred(e)).map(|e| e.name.as_str())
                    };
                    of(&|e| e.mod_for_class(class) == Some(m)).or_else(|| of(&|e| e.mods.values().any(|x| *x == m)))
                });
                let tier = pool.tier(m);
                // A modifier of another base that only looks the same says nothing.
                if tier.is_some() || def.essence_only {
                    for (j, slot) in out[i..i + k].iter_mut().enumerate() {
                        *slot = Some(LineInfo {
                            tier,
                            side: def.kind.side(),
                            essence: essence.flatten(),
                            essence_only: def.essence_only,
                            level: def.level,
                            range: def.text.as_str(),
                            continued: j > 0,
                        });
                    }
                    taken = k;
                }
                break;
            }
            i += taken;
        }
    }
    Some(Inspected {
        lines: out,
        stats,
        weapon: props.attack_time.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_lines_get_tiers() {
        let lines = [
            (LineKind::Other, "+25% to Fire Resistance"),
            (LineKind::Affix, "+120 to maximum Life"),
            (LineKind::Affix, "+30% to Cold Resistance"),
        ];
        let it = inspect("Ruby Ring", "Glyph Hold", 0, true, &lines).unwrap();
        assert!(it.lines[0].is_none());
        let life = it.lines[1].as_ref().unwrap();
        let (t, n) = life.tier.unwrap();
        assert!(t >= 1 && t <= n && n > 3, "{t}/{n}");
        assert_eq!(life.side, Some(Side::Prefix));
        assert_eq!(it.lines[2].as_ref().unwrap().side, Some(Side::Suffix));
        assert!(!it.weapon);
        // Uniques: numbers only.
        let u = inspect("Ruby Ring", "X", 0, false, &lines).unwrap();
        assert!(u.lines.iter().all(Option::is_none));
        assert!(inspect("No Such Base", "", 0, true, &lines).is_none());
    }

    #[test]
    fn weapon_numbers() {
        let d = data();
        let (_, bow) = d
            .bases
            .iter()
            .enumerate()
            .find(|(i, b)| d.class_of(*i) == "Bow" && b.props.phys_min.is_some())
            .unwrap();
        let lines = [
            (LineKind::Affix, "Adds 10 to 20 Fire Damage"),
            (LineKind::Other, "Adds 1 to 30 Lightning Damage"),
        ];
        let it = inspect(&bow.name, "", 20, true, &lines).unwrap();
        assert!(it.weapon && it.stats.aps > 0.0);
        assert_eq!(it.stats.fire, [10.0, 20.0]);
        assert_eq!(it.stats.lightning, [1.0, 30.0]);
        assert!(it.stats.physical_dps() > 0.0 && it.stats.elemental_dps() > 0.0);
    }
}
