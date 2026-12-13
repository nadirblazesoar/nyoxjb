//! Official trade site static data (stat ids, stat texts in several languages,
//! item categories), bundled at build time from `data/trade/*.tsv`.
//!
//! Regenerate with `cargo run -p valtrix-poe-data --example gen_trade_data`.
//!
//! Used for two things:
//! * showing mod lines in the user's interface language (`localize_line`);
//! * building trade search links with real stat ids (`stat_id`).

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::item::ModKind;

const STATS_TSV: &str = include_str!("../data/trade/stats.tsv");
const CATEGORIES_TSV: &str = include_str!("../data/trade/categories.tsv");

/// Languages of game data. The trade tables here have English and Russian columns;
/// German, French, Spanish and Portuguese (Brazil) texts come from [`crate::l10n`]
/// (the game's own texts) and fall back to English.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Ru,
    De,
    Fr,
    Es,
    /// Portuguese (Brazil).
    Pt,
}

impl Lang {
    /// Trade site host for this language (links opened in the browser only; the app's
    /// own trade requests always use the English site).
    pub fn trade_host(self) -> &'static str {
        match self {
            Lang::En => "www.pathofexile.com",
            Lang::Ru => "ru.pathofexile.com",
            Lang::De => "de.pathofexile.com",
            Lang::Fr => "fr.pathofexile.com",
            Lang::Es => "es.pathofexile.com",
            Lang::Pt => "br.pathofexile.com",
        }
    }
}

#[derive(Debug)]
pub struct StatDef {
    /// `stat_1234`; the trade id is `<category>.<number>`.
    pub number: &'static str,
    categories: &'static str,
    pub en: String,
    pub ru: String,
}

impl StatDef {
    pub fn has_category(&self, cat: &str) -> bool {
        self.categories.split(',').any(|c| c == cat)
    }

    /// Trade site text; languages without a column here use English.
    pub fn text(&self, lang: Lang) -> &str {
        match lang {
            Lang::Ru => &self.ru,
            _ => &self.en,
        }
    }

    fn is_local(&self) -> bool {
        self.en.ends_with(" (Local)")
    }
}

struct Index {
    defs: Vec<StatDef>,
    /// Normalised English text (without " (Local)") -> definitions, file order.
    by_text: HashMap<String, Vec<usize>>,
}

static INDEX: LazyLock<Index> = LazyLock::new(|| {
    let mut defs = Vec::new();
    let mut by_text: HashMap<String, Vec<usize>> = HashMap::new();
    for line in STATS_TSV.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut parts = line.splitn(4, '\t');
        let (Some(number), Some(categories), Some(en), Some(ru)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let def = StatDef {
            number,
            categories,
            en: en.replace("\\n", "\n"),
            ru: ru.replace("\\n", "\n"),
        };
        let key = def.en.strip_suffix(" (Local)").unwrap_or(&def.en).to_owned();
        by_text.entry(key).or_default().push(defs.len());
        defs.push(def);
    }
    Index { defs, by_text }
});

static CATEGORIES: LazyLock<HashMap<&'static str, (&'static str, &'static str)>> = LazyLock::new(|| {
    CATEGORIES_TSV
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut p = l.split('\t');
            Some((p.next()?, (p.next()?, p.next()?)))
        })
        .collect()
});

/// A parser template (`+# to Accuracy Rating`) in the trade site's shape
/// (`# to Accuracy Rating`), plus the sign characters that were folded into `#`.
fn normalise(template: &str) -> (String, Vec<Option<char>>) {
    let mut out = String::with_capacity(template.len());
    let mut signs = Vec::new();
    for c in template.chars() {
        if c == '#' {
            let sign = match out.chars().last() {
                Some(s @ ('+' | '-')) => {
                    out.pop();
                    Some(s)
                }
                _ => None,
            };
            signs.push(sign);
        }
        out.push(c);
    }
    (out, signs)
}

/// Trade category a mod is searched under.
fn trade_category(kind: ModKind) -> &'static str {
    match kind {
        ModKind::Implicit => "implicit",
        ModKind::Rune => "rune",
        ModKind::Enchant => "enchant",
        ModKind::Crafted => "crafted",
        ModKind::Explicit | ModKind::Unique => "explicit",
    }
}

/// How widely the trade site uses an English stat text (`#` for numbers): the most
/// mod categories of its stats, 0 when unknown. Of two texts sharing a translation
/// the wider one (implicit, rune and explicit) is the usual item mod.
pub(crate) fn text_reach(template: &str) -> usize {
    INDEX.by_text.get(&normalise(template).0).map_or(0, |idx| {
        idx.iter()
            .map(|i| INDEX.defs[*i].categories.split(',').count())
            .max()
            .unwrap_or(0)
    })
}

/// One-line stat texts of the trade site, English and Russian.
pub(crate) fn russian_lines() -> impl Iterator<Item = (&'static str, &'static str)> {
    INDEX.defs.iter().filter_map(|d| {
        let en = d.en.strip_suffix(" (Local)").unwrap_or(&d.en);
        let ru = d.ru.strip_suffix(" (На предмете)").unwrap_or(&d.ru);
        (en != ru && !en.contains('\n') && !ru.contains('\n')).then_some((en, ru))
    })
}

/// Finds the stat definition for a parser template.
///
/// `prefer_local` should be true for weapons and armour pieces: their own
/// defence / attack stats are "(Local)" on the trade site.
pub fn find_stat(template: &str, kind: ModKind, prefer_local: bool) -> Option<&'static StatDef> {
    let (key, _) = normalise(template);
    let idx = INDEX.by_text.get(&key)?;
    let cat = trade_category(kind);
    let defs = || idx.iter().map(|i| &INDEX.defs[*i]);
    let in_cat = |d: &&StatDef| d.has_category(cat) || d.has_category("explicit");
    if prefer_local && let Some(d) = defs().filter(in_cat).find(|d| d.is_local()) {
        return Some(d);
    }
    // Two stats may share a text: the one that exists in the mod's own category first.
    defs()
        .find(|d| d.has_category(cat) && !d.is_local())
        .or_else(|| defs().filter(in_cat).find(|d| !d.is_local()))
        .or_else(|| defs().find(|d| !d.is_local()))
        .or_else(|| defs().next())
}

/// A mod line resolved to a trade stat filter.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeStat {
    /// `explicit.stat_3299347043`
    pub id: String,
    /// The trade site only knows the "increased" form: `20% reduced X` is
    /// `-20% increased X`, so bounds must be negated (and min/max swapped).
    pub negated: bool,
}

/// Trade stat filter for a parser template.
pub fn trade_stat(template: &str, kind: ModKind, prefer_local: bool) -> Option<TradeStat> {
    let (def, negated) = match find_stat(template, kind, prefer_local) {
        Some(d) => (d, false),
        None if template.contains(" reduced ") => (
            find_stat(&template.replacen(" reduced ", " increased ", 1), kind, prefer_local)?,
            true,
        ),
        // "Has 2 Charm Slots" is "Has # Charm Slot" on the trade site.
        None => (find_stat(template.strip_suffix('s')?, kind, prefer_local)?, false),
    };
    let mut cat = trade_category(kind);
    if !def.has_category(cat) {
        cat = "explicit";
    }
    Some(TradeStat {
        id: format!("{cat}.{}", def.number),
        negated,
    })
}

/// The mod line in another language, with the item's own numbers.
/// Returns `None` when the stat is unknown (callers keep the game text).
///
/// Russian uses the trade site's texts; every language (Russian too, as a fallback)
/// uses the game's own texts from [`crate::l10n`].
pub fn localize_line(template: &str, text: &str, lang: Lang) -> Option<String> {
    match lang {
        Lang::En => None,
        Lang::Ru => localize_trade(template, text, lang).or_else(|| crate::l10n::stat_line(text, lang)),
        _ => crate::l10n::stat_line(text, lang),
    }
}

fn localize_trade(template: &str, text: &str, lang: Lang) -> Option<String> {
    let def = find_stat(template, ModKind::Explicit, false)?;
    let (_, signs) = normalise(template);
    let values = extract_values(template, text)?;
    let target = def.text(lang);
    let target = target.strip_suffix(" (На предмете)").unwrap_or(target);
    if target.matches('#').count() != values.len() {
        return None;
    }
    let mut out = String::with_capacity(target.len() + 8);
    let mut n = 0;
    for c in target.chars() {
        if c == '#' {
            if let Some(Some(sign)) = signs.get(n) {
                out.push(*sign);
            }
            out.push_str(values[n]);
            n += 1;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// Pulls the numbers out of `text` using `template` (`#` = one number).
fn extract_values<'a>(template: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let pieces: Vec<&str> = template.split('#').collect();
    let mut rest = text.strip_prefix(pieces[0])?;
    let mut values = Vec::with_capacity(pieces.len() - 1);
    for (i, piece) in pieces[1..].iter().enumerate() {
        let last = i == pieces.len() - 2;
        let end = if last && piece.is_empty() {
            rest.len()
        } else if piece.is_empty() {
            return None; // two numbers back to back: ambiguous
        } else {
            rest.find(piece)?
        };
        values.push(&rest[..end]);
        rest = &rest[end + piece.len()..];
    }
    rest.is_empty().then_some(values)
}

/// Trade category id for a clipboard item class (English game text).
pub fn category_for_class(item_class: &str) -> Option<&'static str> {
    Some(match item_class {
        "Claws" => "weapon.claw",
        "Daggers" => "weapon.dagger",
        "One Hand Swords" => "weapon.onesword",
        "One Hand Axes" => "weapon.oneaxe",
        "One Hand Maces" => "weapon.onemace",
        "Spears" => "weapon.spear",
        "Flails" => "weapon.flail",
        "Two Hand Swords" => "weapon.twosword",
        "Two Hand Axes" => "weapon.twoaxe",
        "Two Hand Maces" => "weapon.twomace",
        "Quarterstaves" => "weapon.warstaff",
        "Talismans" => "weapon.talisman",
        "Bows" => "weapon.bow",
        "Crossbows" => "weapon.crossbow",
        "Wands" => "weapon.wand",
        "Sceptres" => "weapon.sceptre",
        "Staves" => "weapon.staff",
        "Fishing Rods" => "weapon.rod",
        "Traps" => "weapon.trap",
        "Helmets" => "armour.helmet",
        "Body Armours" => "armour.chest",
        "Gloves" => "armour.gloves",
        "Boots" => "armour.boots",
        "Quivers" => "armour.quiver",
        "Shields" => "armour.shield",
        "Foci" => "armour.focus",
        "Bucklers" => "armour.buckler",
        "Amulets" => "accessory.amulet",
        "Belts" => "accessory.belt",
        "Rings" => "accessory.ring",
        "Jewels" => "jewel",
        "Life Flasks" => "flask.life",
        "Mana Flasks" => "flask.mana",
        "Charms" => "flask.charm",
        "Waystones" => "map.waystone",
        "Tablet" | "Tablets" => "map.tablet",
        "Relics" => "sanctum.relic",
        _ => return None,
    })
}

/// Whether the item's own stats are "(Local)" on the trade site.
pub fn has_local_stats(category: Option<&str>) -> bool {
    category.is_some_and(|c| (c.starts_with("weapon.") || c.starts_with("armour.")) && c != "armour.quiver")
}

/// Localised label of a trade category ("weapon.bow" -> "Лук").
pub fn category_label(category: &str, lang: Lang) -> Option<&'static str> {
    let (en, ru) = CATEGORIES.get(category)?;
    Some(match lang {
        Lang::Ru => ru,
        _ => en,
    })
}

// ---------------------------------------------------------------------------
// Leagues
// ---------------------------------------------------------------------------

/// A PoE2 trade league: id used in trade URLs plus display names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct League {
    pub id: &'static str,
    pub en: &'static str,
    pub ru: &'static str,
    /// Launch time (Unix seconds, UTC) of a challenge league; `None` for the
    /// permanent ones.
    pub start: Option<i64>,
}

impl League {
    /// League names exist in English and Russian; other languages use English.
    pub fn name(&self, lang: Lang) -> &'static str {
        match lang {
            Lang::Ru => self.ru,
            _ => self.en,
        }
    }

    fn is_permanent(&self) -> bool {
        matches!(self.id, "Standard" | "Hardcore")
    }

    fn is_hardcore(&self) -> bool {
        self.id == "Hardcore" || self.id.starts_with("HC ")
    }
}

/// Snapshot of `/api/trade2/data/leagues` (www + ru), newest challenge league first.
/// Refreshed from the API once the live trade source lands.
pub const LEAGUES: &[League] = &[
    League {
        id: "Conquerors of Wraeclast",
        en: "Conquerors of Wraeclast",
        ru: "Завоеватели Рэкласта",
        // 2026-12-11 19:00 UTC (Path of Exile 2 1.0).
        start: Some(1_797_015_600),
    },
    League {
        id: "HC Conquerors of Wraeclast",
        en: "HC Conquerors of Wraeclast",
        ru: "HC Conquerors of Wraeclast",
        start: Some(1_797_015_600),
    },
    League {
        id: "Standard",
        en: "Standard",
        ru: "Стандарт",
        start: None,
    },
    League {
        id: "Hardcore",
        en: "Hardcore",
        ru: "Одна жизнь",
        start: None,
    },
];

/// The latest softcore challenge league (falls back to Standard).
pub fn latest_league() -> &'static League {
    LEAGUES
        .iter()
        .find(|l| !l.is_permanent() && !l.is_hardcore())
        .or_else(|| LEAGUES.iter().find(|l| l.id == "Standard"))
        .unwrap_or(&LEAGUES[0])
}

/// Resolves a configured league id; empty means "latest". Unknown ids are kept as-is
/// (the user may type a league this build does not know yet).
pub fn resolve_league(configured: &str) -> &str {
    let id = configured.trim();
    if id.is_empty() { latest_league().id } else { id }
}

pub fn league_by_id(id: &str) -> Option<&'static League> {
    LEAGUES.iter().find(|l| l.id == id)
}

/// Launch time (Unix seconds, UTC) of the configured league (empty = latest); `None`
/// for permanent and unknown leagues.
pub fn league_start(configured: &str) -> Option<i64> {
    league_by_id(resolve_league(configured))?.start
}

#[cfg(test)]
mod tests {
    #[test]
    fn latest_league_is_softcore_challenge() {
        assert_eq!(super::latest_league().id, "Conquerors of Wraeclast");
        assert_eq!(super::resolve_league(""), "Conquerors of Wraeclast");
        assert_eq!(super::resolve_league(" Standard "), "Standard");
        assert_eq!(super::league_start(""), Some(1_797_015_600));
        assert_eq!(super::league_start("Standard"), None);
    }

    use super::*;

    #[test]
    fn normalise_folds_signs() {
        let (t, signs) = normalise("+# to Accuracy Rating");
        assert_eq!(t, "# to Accuracy Rating");
        assert_eq!(signs, vec![Some('+')]);
        let (t, signs) = normalise("Adds # to # Lightning Damage");
        assert_eq!(t, "Adds # to # Lightning Damage");
        assert_eq!(signs, vec![None, None]);
    }

    #[test]
    fn finds_common_stats() {
        let life = trade_stat("+# to maximum Life", ModKind::Explicit, false).unwrap();
        assert_eq!(life.id, "explicit.stat_3299347043");
        assert!(!life.negated);
        let local = trade_stat("+# to Accuracy Rating", ModKind::Explicit, true).unwrap();
        let global = trade_stat("+# to Accuracy Rating", ModKind::Explicit, false).unwrap();
        assert_ne!(local.id, global.id);
        let slots = trade_stat("Has # Charm Slots", ModKind::Implicit, false).unwrap();
        assert_eq!(slots.id, "implicit.stat_1416292992");
        let unique = trade_stat("Has +# Charm Slots", ModKind::Unique, false).unwrap();
        assert_eq!(unique.id, "explicit.stat_2582079000");
        assert!(trade_stat("Nothing like thiss", ModKind::Implicit, false).is_none());
        let reduced = trade_stat("#% reduced Projectile Range", ModKind::Implicit, false);
        assert!(reduced.is_some_and(|r| r.negated && r.id.starts_with("implicit.")));
    }

    #[test]
    fn localizes_with_item_numbers() {
        assert_eq!(
            localize_line("+# to maximum Life", "+57 to maximum Life", Lang::Ru).as_deref(),
            Some("+57 к максимуму здоровья")
        );
        assert_eq!(
            localize_line(
                "Adds # to # Lightning Damage",
                "Adds 5 to 82 Lightning Damage",
                Lang::Ru
            )
            .as_deref(),
            Some("Добавляет от 5 до 82 урона от молнии")
        );
        assert_eq!(
            localize_line("+# to maximum Life", "+57 to maximum Life", Lang::En),
            None
        );
    }

    #[test]
    fn categories() {
        assert_eq!(category_for_class("Bows"), Some("weapon.bow"));
        assert_eq!(category_label("weapon.bow", Lang::Ru), Some("Лук"));
    }
}

#[cfg(test)]
mod coverage {
    use crate::parse_item;

    /// How many mod lines of the real fixtures map to a trade stat (printed with
    /// `--nocapture`); a sanity floor guards against a broken data file.
    #[test]
    fn fixture_coverage() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/items/ee2");
        let (mut total, mut found) = (0, 0);
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_none_or(|x| x != "txt") {
                continue;
            }
            let Ok(r) = parse_item(&std::fs::read_to_string(&p).unwrap()) else {
                continue;
            };
            for m in &r.item.mods {
                for l in &m.lines {
                    if l.values.is_empty() {
                        continue;
                    }
                    total += 1;
                    if super::trade_stat(&l.template, m.kind, false).is_some() {
                        found += 1;
                    } else {
                        println!("unmapped: {:?} {}", m.kind, l.template);
                    }
                }
            }
        }
        println!("mapped {found}/{total}");
        assert!(found * 10 >= total * 8, "only {found}/{total} mapped");
    }
}
