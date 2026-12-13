// free signals: https://194-242-56-10.sslip.io/m/gh
//! In-game item text (Ctrl+C or Ctrl+Alt+C) → [`CraftItem`].
//!
//! The text is parsed by `valtrix_poe_data::parse_item`; each modifier is then matched
//! to a bundled modifier by its text shape (`#` templates, any line order) and, with the
//! advanced format, by its affix name and printed range. Modifiers that cannot be
//! matched are kept as "unknown" text: they occupy their slot but are never rerolled.

use std::collections::HashMap;
use std::sync::OnceLock;

use valtrix_poe_data::modline::ModLine;
use valtrix_poe_data::{Affix, ModKind as PdKind, Rarity as PdRarity, parse_item};

use crate::data::{ModIdx, ModKind, data};
use crate::item::{CraftItem, Rarity, RolledMod, Side};
use crate::pool::base_pool;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportError {
    /// Not item text.
    NotAnItem,
    /// Unique, gem, currency, … (only Normal / Magic / Rare can be crafted here).
    NotCraftable(String),
    /// The base type is not in the bundled data (new, renamed or not equipment).
    UnknownBase(String),
}

#[derive(Debug, Clone)]
pub struct Imported {
    pub item: CraftItem,
    /// Modifiers matched to the bundled data.
    pub mapped: usize,
    /// Modifiers kept as text only.
    pub unknown: usize,
    /// The text had the advanced format (affix names, tiers).
    pub advanced: bool,
    pub unidentified: bool,
}

/// Template → modifiers with a text line of that shape.
fn by_template() -> &'static HashMap<String, Vec<ModIdx>> {
    static INDEX: OnceLock<HashMap<String, Vec<ModIdx>>> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut map: HashMap<String, Vec<ModIdx>> = HashMap::new();
        for (i, m) in data().mods.iter().enumerate() {
            for t in &m.templates {
                let list = map.entry(t.clone()).or_default();
                if list.last() != Some(&(i as ModIdx)) {
                    list.push(i as ModIdx);
                }
            }
        }
        map
    })
}

/// How well `lines` fit modifier `m` (any line order): a score and the values in the
/// modifier's range order. `None` when the text shapes differ.
fn fit(m: ModIdx, lines: &[&ModLine]) -> Option<(i32, Vec<f64>)> {
    let def = data().m(m);
    if def.templates.len() != lines.len() {
        return None;
    }
    let ranges: Vec<(f64, f64, u8)> = def.ranges().collect();
    let slots = def.line_slots();
    let mut values = vec![f64::NAN; ranges.len()];
    let mut used = vec![false; lines.len()];
    let mut score = 0;
    for (t, slot) in def.templates.iter().zip(&slots) {
        let j = (0..lines.len()).find(|&j| !used[j] && lines[j].template == *t)?;
        used[j] = true;
        for (s, v) in slot.iter().zip(&lines[j].values) {
            let Some(k) = *s else {
                continue;
            };
            values[k] = v.value;
            let (a, b, _) = ranges[k];
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            if v.value >= lo - 1e-9 && v.value <= hi + 1e-9 {
                score += 2;
            }
            if let (Some(x), Some(y)) = (v.min, v.max) {
                let (x, y) = if x <= y { (x, y) } else { (y, x) };
                if (x - lo).abs() < 1e-6 && (y - hi).abs() < 1e-6 {
                    score += 3;
                }
            }
        }
    }
    // A value the text did not print (should not happen): the range's low end.
    for (v, (a, b, _)) in values.iter_mut().zip(&ranges) {
        if v.is_nan() {
            *v = a.min(*b);
        }
    }
    Some((score, values))
}

pub(crate) struct Want<'a> {
    pub(crate) base: usize,
    pub(crate) kinds: &'a [ModKind],
    pub(crate) side: Option<Side>,
    pub(crate) name: Option<&'a str>,
    pub(crate) tier: Option<u32>,
}

/// Ranking of a candidate: name match, on the base, value fit, tier closeness.
type Rank = (i32, i32, i32, i32);

/// Best bundled modifier for these lines.
pub(crate) fn best(want: &Want, lines: &[&ModLine]) -> Option<(ModIdx, Vec<f64>)> {
    let first = lines.first()?;
    let cands = by_template().get(&first.template)?;
    let pool = base_pool(want.base);
    let mut best: Option<(Rank, ModIdx, Vec<f64>)> = None;
    for &m in cands {
        let def = data().m(m);
        if !want.kinds.contains(&def.kind) {
            continue;
        }
        if want.side.is_some() && def.kind.side() != want.side {
            continue;
        }
        let Some((score, values)) = fit(m, lines) else {
            continue;
        };
        let named = want.name.is_some_and(|n| !n.is_empty() && n == def.name);
        let on_base = pool.contains(m) || pool.family_of(m).is_some() || def.essence_only;
        let tier_close = match (want.tier, pool.tier(m)) {
            (Some(w), Some((t, _))) => -((w as i32 - t as i32).abs()),
            _ => -50,
        };
        let key = (i32::from(named), i32::from(on_base), score, tier_close);
        if best.as_ref().is_none_or(|(k, _, _)| key > *k) {
            best = Some((key, m, values));
        }
    }
    best.map(|(_, m, v)| (m, v))
}

fn side_of(a: Option<Affix>) -> Option<Side> {
    match a {
        Some(Affix::Prefix) => Some(Side::Prefix),
        Some(Affix::Suffix) => Some(Side::Suffix),
        None => None,
    }
}

/// Imports copied item text.
pub fn import_text(text: &str) -> Result<Imported, ImportError> {
    let parsed = parse_item(text).map_err(|_| ImportError::NotAnItem)?;
    let it = parsed.item;
    let rarity = match &it.rarity {
        Some(PdRarity::Normal) => Rarity::Normal,
        Some(PdRarity::Magic) => Rarity::Magic,
        Some(PdRarity::Rare) => Rarity::Rare,
        Some(other) => return Err(ImportError::NotCraftable(other.as_str().to_owned())),
        None => return Err(ImportError::NotAnItem),
    };
    let d = data();
    let base = find_base(it.base_type.as_deref(), it.name.as_deref())
        .ok_or_else(|| ImportError::UnknownBase(it.base_type.clone().or(it.name.clone()).unwrap_or_default()))?;
    let mut item = CraftItem {
        base,
        ilvl: it.item_level.unwrap_or(1).clamp(1, 100),
        rarity,
        implicits: Vec::new(),
        enchants: Vec::new(),
        runes: Vec::new(),
        affixes: Vec::new(),
        quality: it.quality.unwrap_or(0).clamp(0, 100) as u32,
        corrupted: it.flags.corrupted,
        extra_sockets: 0,
        name: (rarity == Rarity::Rare).then(|| it.name.clone()).flatten(),
    };
    let (mut mapped, mut unknown) = (0, 0);
    let explicit = [
        ModKind::Prefix,
        ModKind::Suffix,
        ModKind::DesecratedPrefix,
        ModKind::DesecratedSuffix,
    ];
    // Plain format: one entry per line; hybrid modifiers span consecutive entries.
    let mut i = 0;
    let mods = &it.mods;
    while i < mods.len() {
        let pm = &mods[i];
        let (kinds, bucket): (&[ModKind], u8) = match pm.kind {
            PdKind::Implicit => (&[ModKind::Implicit], 0),
            PdKind::Enchant => (&[ModKind::Corrupted], 1),
            PdKind::Explicit | PdKind::Crafted => (&explicit, 2),
            PdKind::Rune => {
                let text: Vec<&str> = pm.lines.iter().map(|l| l.text.as_str()).collect();
                item.runes.push(RolledMod::unknown(text.join("\n"), None));
                i += 1;
                continue;
            }
            PdKind::Unique => {
                i += 1;
                continue;
            }
        };
        let side = side_of(pm.affix);
        let mut taken = 1;
        let mut found = None;
        if pm.affix.is_some() || pm.lines.len() > 1 || pm.name.is_some() {
            // Advanced block: the header groups the lines.
            let lines: Vec<&ModLine> = pm.lines.iter().collect();
            let want = Want {
                base,
                kinds,
                side,
                name: pm.name.as_deref(),
                tier: pm.tier,
            };
            found = best(&want, &lines);
        } else {
            // Try the longest run of following single-line entries of the same kind.
            for k in (1..=3).rev() {
                if i + k > mods.len() || mods[i..i + k].iter().any(|m| m.kind != pm.kind || m.lines.len() != 1) {
                    continue;
                }
                let lines: Vec<&ModLine> = mods[i..i + k].iter().map(|m| &m.lines[0]).collect();
                let want = Want {
                    base,
                    kinds,
                    side,
                    name: None,
                    tier: None,
                };
                if let Some(f) = best(&want, &lines) {
                    found = Some(f);
                    taken = k;
                    break;
                }
            }
        }
        let group = &mods[i..i + taken];
        let fractured = group.iter().any(|m| m.fractured);
        let desecrated = group.iter().any(|m| m.desecrated);
        let rolled = match found {
            Some((m, values)) => {
                mapped += 1;
                RolledMod {
                    id: Some(m),
                    side: d.m(m).kind.side().or(side),
                    values,
                    fractured,
                    desecrated: desecrated || d.m(m).is_desecrated(),
                    unknown_text: None,
                }
            }
            None => {
                unknown += 1;
                let text = group
                    .iter()
                    .flat_map(|m| m.lines.iter().map(|l| l.text.clone()))
                    .collect::<Vec<_>>()
                    .join("\n");
                let mut r = RolledMod::unknown(text, side);
                r.fractured = fractured;
                r.desecrated = desecrated;
                r
            }
        };
        match bucket {
            0 => item.implicits.push(rolled),
            1 => item.enchants.push(rolled),
            _ => item.affixes.push(rolled),
        }
        i += taken;
    }
    Ok(Imported {
        item,
        mapped,
        unknown,
        advanced: it.advanced_format,
        unidentified: it.flags.unidentified,
    })
}

/// The base by exact base type, else the longest base name inside the item name
/// (magic items in the plain format).
pub(crate) fn find_base(base_type: Option<&str>, name: Option<&str>) -> Option<usize> {
    let d = data();
    if let Some(b) = base_type.and_then(|b| d.base_by_name(b.trim())) {
        return Some(b);
    }
    // `Superior X` (quality) and magic names `Prefix X of Suffix`.
    for s in [base_type, name].into_iter().flatten() {
        let s = s.trim().trim_start_matches("Superior ");
        if let Some(b) = d.base_by_name(s) {
            return Some(b);
        }
        let found = d
            .bases
            .iter()
            .enumerate()
            .filter(|(_, b)| contains_word(s, &b.name))
            .max_by_key(|(_, b)| b.name.len());
        if let Some((i, _)) = found {
            return Some(i);
        }
    }
    None
}

fn contains_word(hay: &str, needle: &str) -> bool {
    hay.match_indices(needle).any(|(i, _)| {
        let before = hay[..i].chars().next_back();
        let after = hay[i + needle.len()..].chars().next();
        before.is_none_or(|c| c == ' ') && after.is_none_or(|c| c == ' ')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let path = format!(
            "{}/../../tests/fixtures/items/ee2/{name}.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(path).unwrap()
    }

    fn ids(item: &CraftItem) -> Vec<&'static str> {
        item.affixes
            .iter()
            .filter_map(|m| m.id.map(|i| data().m(i).id.as_str()))
            .collect()
    }

    #[test]
    fn rare_with_implicit_maps_mods() {
        let imp = import_text(&fixture("RareWithImplicit")).unwrap();
        let it = &imp.item;
        assert_eq!(it.base_name(), "Prismatic Ring");
        assert_eq!(it.ilvl, 79);
        assert_eq!(it.rarity, Rarity::Rare);
        assert_eq!(it.name.as_deref(), Some("Rune Loop"));
        assert_eq!(it.implicits.len(), 1);
        assert!(it.implicits[0].id.is_some(), "implicit mapped");
        assert_eq!(it.affixes.len(), 4);
        assert_eq!(imp.unknown, 0, "{:?}", it.affixes);
        let got = ids(it);
        assert!(got.contains(&"Strength2"), "{got:?}");
        assert!(got.contains(&"ColdResist2"), "{got:?}");
        // The hybrid light radius + mana regeneration suffix, lines in another order.
        assert!(got.contains(&"LightRadiusAndManaRegeneration1"), "{got:?}");
        let cold = it
            .affixes
            .iter()
            .find(|m| m.id == data().mod_by_id("ColdResist2"))
            .unwrap();
        assert_eq!(cold.values, vec![15.0]);
        assert_eq!(cold.side, Some(Side::Suffix));
        assert_eq!((it.count(Side::Prefix), it.count(Side::Suffix)), (1, 3));
    }

    #[test]
    fn magic_item_and_hybrid_order() {
        let imp = import_text(&fixture("MagicItem")).unwrap();
        assert_eq!(imp.item.base_name(), "Temple Maul");
        assert_eq!(imp.item.rarity, Rarity::Magic);
        assert_eq!(imp.item.affixes.len(), 2);
        assert!(ids(&imp.item).contains(&"Strength1"));
        let rare = import_text(&fixture("RareItem")).unwrap();
        // "+57 to Accuracy Rating / 15% increased Light Radius" is the hybrid suffix.
        assert!(
            ids(&rare.item).contains(&"LocalLightRadiusAndAccuracy3"),
            "{:?}",
            ids(&rare.item)
        );
    }

    #[test]
    fn fractured_and_essence_mods() {
        let imp = import_text(&fixture("FracturedItem")).unwrap();
        let it = &imp.item;
        assert_eq!(it.base_name(), "Obliterator Bow");
        assert_eq!(it.affixes.len(), 6);
        assert_eq!(it.affixes.iter().filter(|m| m.fractured).count(), 1);
        assert!(it.affixes[0].fractured);
        assert_eq!(imp.mapped + imp.unknown, 7);
    }

    #[test]
    fn normal_and_errors() {
        let imp = import_text(&fixture("NormalItem")).unwrap();
        assert_eq!(imp.item.base_name(), "Divine Crown");
        assert_eq!(imp.item.rarity, Rarity::Normal);
        assert!(imp.item.affixes.is_empty());
        assert!(matches!(
            import_text(&fixture("UniqueItem")),
            Err(ImportError::NotCraftable(_))
        ));
        assert!(matches!(import_text("hello"), Err(ImportError::NotAnItem)));
    }

    #[test]
    fn plain_copy_maps_by_text() {
        let text = "Item Class: Rings\nRarity: Rare\nGlyph Hold\nRuby Ring\n--------\nItem Level: 80\n--------\n+25% to Fire Resistance (implicit)\n--------\n+120 to maximum Life\n+30% to Cold Resistance\n";
        let imp = import_text(text).unwrap();
        assert_eq!(imp.unknown, 0, "{:?}", imp.item.affixes);
        let got = ids(&imp.item);
        assert!(got.iter().any(|g| g.starts_with("IncreasedLife")), "{got:?}");
        assert!(got.iter().any(|g| g.starts_with("ColdResist")), "{got:?}");
        assert_eq!(imp.item.implicits.len(), 1);
        assert!(!imp.advanced);
    }

    /// Most modifiers of the bundled equipment fixtures map (they predate 1.0, so
    /// some tiers moved; unmapped ones stay as text).
    #[test]
    fn fixtures_coverage() {
        let dir = format!("{}/../../tests/fixtures/items/ee2", env!("CARGO_MANIFEST_DIR"));
        let (mut mapped, mut unknown, mut items) = (0, 0, 0);
        for e in std::fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.extension().is_none_or(|x| x != "txt") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            if let Ok(imp) = import_text(&text) {
                items += 1;
                mapped += imp.mapped;
                unknown += imp.unknown;
                if imp.unknown > 0 {
                    eprintln!("{}: {} unknown", path.display(), imp.unknown);
                }
            }
        }
        eprintln!("{items} items, {mapped} mapped, {unknown} unknown");
        assert!(items >= 10);
        assert!(mapped >= unknown * 4, "{mapped} mapped, {unknown} unknown");
    }
}
