// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Names of rare and magic items in the interface language, put together from the
//! game's own words as its client does it (`Oblivion Strike` → `Беспамятный налетчик`).
//!
//! The first word of a rare name and a magic item's prefix agree in gender and number
//! with the noun they stand next to. Data: `data/l10n/item_words.tsv.gz`.

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::LazyLock;

use crate::l10n;
use crate::trade_data::Lang;

const WORDS_GZ: &[u8] = include_bytes!("../data/l10n/item_words.tsv.gz");

type Row = [&'static str; 5];

#[derive(Default)]
struct Words {
    first: HashMap<&'static str, Row>,
    second: HashMap<&'static str, Row>,
    prefix: HashMap<&'static str, Row>,
    suffix: HashMap<&'static str, Row>,
    base: HashMap<&'static str, Row>,
}

static WORDS: LazyLock<Words> = LazyLock::new(|| {
    let mut raw = String::new();
    let _ = flate2::read::GzDecoder::new(WORDS_GZ).read_to_string(&mut raw);
    let raw: &'static str = Box::leak(raw.into_boxed_str());
    let mut w = Words::default();
    for line in raw.lines().filter(|l| !l.starts_with('#')) {
        let mut cells = line.split('\t');
        let (Some(kind), Some(en)) = (cells.next(), cells.next()) else {
            continue;
        };
        let mut row: Row = [""; 5];
        for (slot, cell) in row.iter_mut().zip(cells) {
            *slot = cell;
        }
        let table = match kind {
            "1" => &mut w.first,
            "2" => &mut w.second,
            "p" => &mut w.prefix,
            "s" => &mut w.suffix,
            "b" => &mut w.base,
            _ => continue,
        };
        table.insert(en, row);
    }
    w
});

fn column(lang: Lang) -> Option<usize> {
    Some(match lang {
        Lang::En => return None,
        Lang::Ru => 0,
        Lang::De => 1,
        Lang::Fr => 2,
        Lang::Es => 3,
        Lang::Pt => 4,
    })
}

/// The form of `word` for `gender`; languages with fewer forms list only those they
/// have (Spanish `MS=…;MP=…` for words that do not change by gender).
fn form(word: &'static str, gender: &str) -> Option<&'static str> {
    if !word.contains('=') {
        return Some(word).filter(|w| !w.is_empty());
    }
    let get = |g: &str| word.split(';').find_map(|f| f.strip_prefix(g)?.strip_prefix('='));
    let number = if gender.ends_with('P') { "MP" } else { "MS" };
    get(gender).or_else(|| get(number)).or_else(|| get("MS"))
}

fn joined(parts: &[&str]) -> String {
    parts
        .iter()
        .flat_map(|p| p.split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A rare item's two-word name. `None`: not one the game makes.
pub fn rare_name(en: &str, lang: Lang) -> Option<String> {
    let col = column(lang)?;
    let w = &*WORDS;
    en.match_indices(' ').find_map(|(i, _)| {
        let first = w.first.get(&en[..i])?[col];
        let (gender, noun) = w.second.get(en[i + 1..].trim())?[col].split_once(':')?;
        let first = form(first, gender)?;
        if noun.is_empty() {
            return None;
        }
        Some(match lang {
            Lang::Ru => joined(&[first, noun]),
            // Compounds: "Vergessens-" + "Schlag".
            Lang::De => joined(&[&format!("{first}{noun}")]),
            _ => joined(&[noun, first]),
        })
    })
}

/// A magic item's name: prefix and suffix around the base type.
pub fn magic_name(en: &str, base: &str, lang: Lang) -> Option<String> {
    let col = column(lang)?;
    let w = &*WORDS;
    let at = en.find(base)?;
    let (prefix, suffix) = (en[..at].trim(), en[at + base.len()..].trim());
    let gender = w.base.get(base).map_or("MS", |r| r[col]);
    let prefix = match prefix {
        "" => "",
        p => form(w.prefix.get(p)?[col], gender)?,
    };
    let suffix = match suffix {
        "" => "",
        s => form(w.suffix.get(s)?[col], gender)?,
    };
    let base = l10n::translated_name(base, lang)?;
    Some(match lang {
        Lang::Ru | Lang::De => joined(&[prefix, base, suffix]),
        _ => joined(&[base, prefix, suffix]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rare_names_agree_in_gender() {
        let ru = |en| rare_name(en, Lang::Ru).unwrap();
        assert_eq!(ru("Oblivion Strike"), "Беспамятный налетчик");
        assert_eq!(ru("Hate Pelt"), "Ненавистная кожа");
        assert_eq!(ru("Dragon Core"), "Драконье чистилище");
        assert_eq!(rare_name("Oblivion Strike", Lang::De).unwrap(), "Vergessens-Schlag");
        assert_eq!(rare_name("Oblivion Strike", Lang::Fr).unwrap(), "Atteinte de l'oubli");
        assert_eq!(rare_name("Oblivion Strike", Lang::En), None);
        assert_eq!(rare_name("Беспамятный налетчик", Lang::Ru), None);
    }

    #[test]
    fn magic_names_keep_their_base() {
        let name = "Crackling Temple Maul of the Brute";
        let of = |lang| magic_name(name, "Temple Maul", lang).unwrap();
        assert_eq!(of(Lang::Ru), "Пульсирующая Храмовая дубина силача");
        assert_eq!(of(Lang::De), "Knisternder Tempelhammer des Wüstlings");
        assert_eq!(of(Lang::Es), "Mazo de templo chisporroteante del bruto");
        assert_eq!(magic_name("Odd Temple Maul", "Temple Maul", Lang::Ru), None);
    }

    /// Every rare name in the test items is known in Russian.
    #[test]
    fn names_of_the_test_items_are_covered() {
        let dir = format!("{}/../../tests/fixtures/items/ee2", env!("CARGO_MANIFEST_DIR"));
        let mut seen = 0;
        for f in std::fs::read_dir(dir).unwrap() {
            let Ok(text) = std::fs::read_to_string(f.unwrap().path()) else {
                continue;
            };
            let Ok(parsed) = crate::parse_item(&text) else { continue };
            let item = parsed.item;
            if item.rarity == Some(crate::Rarity::Rare)
                && let Some(name) = item.name.as_deref().filter(|n| item.base_type.as_deref() != Some(n))
            {
                assert!(rare_name(name, Lang::Ru).is_some(), "{name}");
                seen += 1;
            }
        }
        assert!(seen > 10, "{seen}");
    }
}
