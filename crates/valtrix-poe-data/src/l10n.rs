// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! The game's own texts in the interface language: item / unique / gem / currency
//! names, passive (notable, keystone) names and modifier lines.
//!
//! Bundled from `data/l10n/game_text.tsv.gz` (built by `tools/l10n_data.py` from
//! Exiled Exchange 2's per-language game data and the game's own tables; game texts
//! © Grinding Gear Games), so nothing is downloaded at run time. English stays the internal key everywhere: these
//! functions are for display only, and every lookup falls back to the English text.
//!
//! Stat lines are matched by *shape*: every number (`+57`, `12.5`, a range `(10-20)`)
//! becomes `#`, the shape is looked up, and the line's own numbers are written into the
//! translated template in order.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read as _;
use std::sync::LazyLock;

pub use crate::trade_data::Lang;

const GAME_TEXT_GZ: &[u8] = include_bytes!("../data/l10n/game_text.tsv.gz");

/// Number of translated columns (ru, de, fr, es, pt, then ko, ja, zh-Hant, th: those
/// four are only read back, for item text copied from a client in that language).
pub(crate) const COLS: usize = 9;
/// The Russian column.
const RU: usize = 0;

fn column(lang: Lang) -> Option<usize> {
    match lang {
        Lang::En => None,
        Lang::Ru => Some(0),
        Lang::De => Some(1),
        Lang::Fr => Some(2),
        Lang::Es => Some(3),
        Lang::Pt => Some(4),
    }
}

type Row = [Option<Cow<'static, str>>; COLS];

struct StatEntry {
    /// For each `#` of the English shape: true when it is a value (`#` in the game
    /// text), false when it is a literal number of the text (`per 100 Life`).
    slots: Vec<bool>,
    /// The literal numbers, in order (to prefer the right entry on equal shapes).
    literals: Vec<String>,
    row: Row,
}

#[derive(Default)]
struct Table {
    names: HashMap<&'static str, Row>,
    passives: HashMap<&'static str, Row>,
    stats: HashMap<String, Vec<StatEntry>>,
    descriptions: HashMap<String, Row>,
    tags: HashMap<&'static str, Row>,
}

static RAW: LazyLock<String> = LazyLock::new(|| {
    let mut s = String::new();
    let mut gz = flate2::read::GzDecoder::new(GAME_TEXT_GZ);
    if gz.read_to_string(&mut s).is_err() {
        s.clear();
    }
    s
});

fn unescape(s: &'static str) -> Option<Cow<'static, str>> {
    if s.is_empty() {
        None
    } else if s.contains("\\n") {
        Some(Cow::Owned(s.replace("\\n", "\n")))
    } else {
        Some(Cow::Borrowed(s))
    }
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let mut t = Table::default();
    for line in RAW.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let mut cells = line.split('\t');
        let (Some(kind), Some(en)) = (cells.next(), cells.next()) else {
            continue;
        };
        let mut row: Row = Default::default();
        for (slot, cell) in row.iter_mut().zip(cells) {
            *slot = unescape(cell);
        }
        match kind {
            "n" => {
                t.names.entry(en).or_insert(row);
            }
            "p" => {
                t.passives.entry(en).or_insert(row);
            }
            "d" => {
                t.descriptions.entry(en.replace("\\n", "\n")).or_insert(row);
            }
            "t" => {
                t.tags.entry(en).or_insert(row);
            }
            "s" => {
                let en = en.replace("\\n", "\n");
                let shape = Shape::of(&en);
                let entry = StatEntry {
                    slots: shape.tokens.iter().map(|tok| tok.contains('#')).collect(),
                    literals: shape
                        .tokens
                        .iter()
                        .filter(|tok| !tok.contains('#'))
                        .map(|tok| (*tok).to_owned())
                        .collect(),
                    row,
                };
                t.stats.entry(shape.key).or_default().push(entry);
            }
            _ => {}
        }
    }
    t
});

fn pick<'a>(row: Option<&'static Row>, lang: Lang, en: &'a str) -> &'a str {
    column(lang).and_then(|c| row?[c].as_deref()).unwrap_or(en)
}

/// Item, unique, gem or currency name (`Exalted Orb` → `Erhabene Sphäre`).
pub fn name(en: &str, lang: Lang) -> &str {
    if lang == Lang::En {
        return en;
    }
    pick(TABLE.names.get(en.trim()), lang, en)
}

/// The translation of an item, unique, gem or currency name, if known.
pub fn translated_name(en: &str, lang: Lang) -> Option<&'static str> {
    name_in(en, column(lang)?)
}

/// [`translated_name`] by column (any of the client languages).
pub(crate) fn name_in(en: &str, col: usize) -> Option<&'static str> {
    TABLE.names.get(en.trim())?.get(col)?.as_deref()
}

/// Whether [`name`] knows a translation for `en` in `lang`.
pub fn has_name(en: &str, lang: Lang) -> bool {
    translated_name(en, lang).is_some()
}

/// Whether `en` is a known item, unique, gem or currency name (translated or not).
pub fn is_name(en: &str) -> bool {
    TABLE.names.contains_key(en.trim())
}

/// What a skill or support gem does, as its tooltip says.
pub fn gem_description(en: &str, lang: Lang) -> &str {
    pick(TABLE.descriptions.get(en.trim()), lang, en)
}

/// A gem tag (`Herald` → `Вестник`).
pub fn gem_tag(en: &str, lang: Lang) -> &str {
    pick(TABLE.tags.get(en), lang, en)
}

/// Name of a passive tree node.
pub fn passive_name(en: &str, lang: Lang) -> &str {
    if lang == Lang::En {
        return en;
    }
    pick(TABLE.passives.get(en.trim()), lang, en)
}

/// A number-carrying text reduced to its shape: numbers become `#`.
struct Shape<'a> {
    key: String,
    /// The text of every `#` of the key, in order.
    tokens: Vec<&'a str>,
}

impl<'a> Shape<'a> {
    fn of(text: &'a str) -> Self {
        let (key, spans) = shape_spans(text);
        Shape {
            key,
            tokens: spans.iter().map(|&(a, b)| &text[a..b]).collect(),
        }
    }
}

/// The shape key of `text` and the byte span of each `#` token.
fn shape_spans(text: &str) -> (String, Vec<(usize, usize)>) {
    let b = text.as_bytes();
    let mut key = String::with_capacity(text.len());
    let mut spans = Vec::new();
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        if let Some(end) = token_end(b, i) {
            key.push_str(&text[last..i]);
            key.push('#');
            spans.push((i, end));
            i = end;
            last = end;
        } else {
            i += 1;
        }
    }
    key.push_str(&text[last..]);
    (key, spans)
}

/// End of a number token starting at `i`: `#`, `+#`, `12`, `-1.5`, `(10-20)`,
/// `+(10-20)`. A token never starts in the middle of a word or number.
fn token_end(b: &[u8], i: usize) -> Option<usize> {
    let prev_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'.' || b[i - 1] == b'#');
    if !prev_ok {
        return None;
    }
    let mut j = i;
    if matches!(b[j], b'+' | b'-') {
        j += 1;
    }
    let end = match b.get(j)? {
        b'#' => j + 1,
        c if c.is_ascii_digit() => number_end(b, j)?,
        b'(' => {
            let mut k = j + 1;
            if matches!(b.get(k), Some(b'+' | b'-')) {
                k += 1;
            }
            k = number_end(b, k)?;
            k = skip_spaces(b, k);
            // '-' or an en dash (E2 80 93).
            if b.get(k) == Some(&b'-') {
                k += 1;
            } else if b.get(k..k + 3) == Some(&[0xE2, 0x80, 0x93]) {
                k += 3;
            } else {
                return None;
            }
            k = skip_spaces(b, k);
            if matches!(b.get(k), Some(b'+' | b'-')) {
                k += 1;
            }
            k = number_end(b, k)?;
            k = skip_spaces(b, k);
            if b.get(k) != Some(&b')') {
                return None;
            }
            k + 1
        }
        _ => return None,
    };
    // "1st", "x2y": a number glued to letters is part of a word.
    if b.get(end).is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    Some(end)
}

fn number_end(b: &[u8], mut k: usize) -> Option<usize> {
    let start = k;
    while b.get(k).is_some_and(u8::is_ascii_digit) {
        k += 1;
    }
    if k == start {
        return None;
    }
    if b.get(k) == Some(&b'.') && b.get(k + 1).is_some_and(u8::is_ascii_digit) {
        k += 1;
        while b.get(k).is_some_and(u8::is_ascii_digit) {
            k += 1;
        }
    }
    Some(k)
}

fn skip_spaces(b: &[u8], mut k: usize) -> usize {
    while b.get(k) == Some(&b' ') {
        k += 1;
    }
    k
}

/// One English stat line (possibly spanning several lines of the game text) in
/// `lang`, with the line's own numbers. `None` when unknown or for English.
pub fn stat_line(text: &str, lang: Lang) -> Option<String> {
    stat_line_in(text, column(lang)?)
}

/// [`stat_line`] by column (any of the client languages).
pub(crate) fn stat_line_in(text: &str, col: usize) -> Option<String> {
    if let Some(skill) = text.trim().strip_prefix("Grants Skill: ")
        && let Some(skill) = name_in(skill, col)
    {
        return Some(format!("{}{skill}", crate::client_lang::grants_skill(col)?));
    }
    let shape = Shape::of(text.trim());
    let entries = TABLE.stats.get(&shape.key)?;
    let literal_tokens = |e: &StatEntry| -> Vec<&str> {
        shape
            .tokens
            .iter()
            .zip(&e.slots)
            .filter(|(_, v)| !**v)
            .map(|(t, _)| *t)
            .collect()
    };
    let entry = entries
        .iter()
        .filter(|e| e.row[col].is_some() && e.slots.len() == shape.tokens.len())
        .find(|e| literal_tokens(e) == e.literals)
        .or_else(|| {
            entries
                .iter()
                .find(|e| e.row[col].is_some() && e.slots.len() == shape.tokens.len())
        })?;
    let values: Vec<&str> = shape
        .tokens
        .iter()
        .zip(&entry.slots)
        .filter(|(_, v)| **v)
        .map(|(t, _)| *t)
        .collect();
    fill(entry.row[col].as_deref()?, &values)
}

/// Writes `values` into the `#` placeholders of `template` (a sign in front of a
/// placeholder gives way to the value's own sign).
fn fill(template: &str, values: &[&str]) -> Option<String> {
    if template.matches('#').count() != values.len() {
        return None;
    }
    let mut out = String::with_capacity(template.len() + 8);
    let mut n = 0;
    for c in template.chars() {
        if c == '#' {
            let v = values[n];
            if v.starts_with(['+', '-']) && out.ends_with(['+', '-']) {
                out.pop();
            }
            out.push_str(v);
            n += 1;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// A modifier text of one or more lines in `lang`: the whole text first, then line by
/// line (untranslated lines stay English). Borrowed when nothing changed.
pub fn stat_text(text: &str, lang: Lang) -> Cow<'_, str> {
    if lang == Lang::En || text.is_empty() {
        return Cow::Borrowed(text);
    }
    if let Some(t) = stat_line(text, lang) {
        return Cow::Owned(t);
    }
    if !text.contains('\n') {
        return Cow::Borrowed(text);
    }
    let lines: Vec<Cow<str>> = text
        .split('\n')
        .map(|l| stat_line(l, lang).map_or(Cow::Borrowed(l), Cow::Owned))
        .collect();
    if lines.iter().all(|l| matches!(l, Cow::Borrowed(_))) {
        return Cow::Borrowed(text);
    }
    Cow::Owned(lines.join("\n"))
}

// ---------------------------------------------------------------------------
// Back to English: item text copied from a game client in another language
// ---------------------------------------------------------------------------

/// A translated stat template, keyed by its own shape, pointing back to English.
struct RevStat {
    /// English shape key (`#` per number token) and which of its tokens are values.
    en_key: &'static str,
    en_slots: &'static [bool],
    en_literals: &'static [String],
    /// Which tokens of the translated template are values, and its literal numbers.
    slots: Vec<bool>,
    literals: Vec<String>,
}

struct Reverse {
    names: HashMap<&'static str, &'static str>,
    stats: HashMap<String, Vec<RevStat>>,
}

static REVERSE: LazyLock<Vec<Reverse>> = LazyLock::new(|| {
    (0..COLS)
        .map(|col| {
            let mut names = HashMap::new();
            for (en, row) in &TABLE.names {
                if let Some(loc) = row[col].as_deref() {
                    let loc: &'static str = match row[col].as_ref() {
                        Some(Cow::Borrowed(b)) => b,
                        _ => Box::leak(loc.to_owned().into_boxed_str()),
                    };
                    // Two English names can share a translation (a base and its
                    // variant); the shorter one, the base, wins.
                    names
                        .entry(loc)
                        .and_modify(|e: &mut &'static str| {
                            if (en.len(), *en) < (e.len(), *e) {
                                *e = en;
                            }
                        })
                        .or_insert(*en);
                }
            }
            let mut stats: HashMap<String, Vec<RevStat>> = HashMap::new();
            for (en_key, entries) in &TABLE.stats {
                for e in entries {
                    let Some(loc) = e.row[col].as_deref() else {
                        continue;
                    };
                    let shape = Shape::of(loc);
                    stats.entry(shape.key.clone()).or_default().push(RevStat {
                        en_key: en_key.as_str(),
                        en_slots: &e.slots,
                        en_literals: &e.literals,
                        slots: shape.tokens.iter().map(|t| t.contains('#')).collect(),
                        literals: shape
                            .tokens
                            .iter()
                            .filter(|t| !t.contains('#'))
                            .map(|t| (*t).to_owned())
                            .collect(),
                    });
                }
            }
            // The game texts lack some Russian lines ("#% increased Rarity of Items
            // found"): the trade site's own Russian text fills in.
            if col == RU {
                for (en, ru) in crate::trade_data::russian_lines() {
                    let en = Shape::of(en);
                    let known = |e: &StatEntry| e.row[col].is_some();
                    if TABLE.stats.get(&en.key).is_some_and(|l| l.iter().any(known)) {
                        continue;
                    }
                    let ru = Shape::of(ru);
                    let value = |t: &&str| t.contains('#');
                    let literals = |tokens: &[&str]| -> Vec<String> {
                        tokens.iter().filter(|t| !value(t)).map(|t| (*t).to_owned()).collect()
                    };
                    stats.entry(ru.key).or_default().push(RevStat {
                        en_slots: en.tokens.iter().map(value).collect::<Vec<_>>().leak(),
                        en_literals: literals(&en.tokens).leak(),
                        en_key: en.key.leak(),
                        slots: ru.tokens.iter().map(value).collect(),
                        literals: literals(&ru.tokens),
                    });
                }
            }
            // Same order on every run (the table is a hash map).
            for c in stats.values_mut() {
                c.sort_by_key(|r| r.en_key);
            }
            Reverse { names, stats }
        })
        .collect()
});

/// The English item, unique, gem or currency name for a name in translated column
/// `col` (see [`crate::client_lang::ClientLang`]).
pub(crate) fn english_name(loc: &str, col: usize) -> Option<&'static str> {
    REVERSE.get(col)?.names.get(loc.trim()).copied()
}

/// Every translated name of column `col` with its English name (for finding a base
/// type inside a magic item's name).
pub(crate) fn names_of(col: usize) -> impl Iterator<Item = (&'static str, &'static str)> {
    REVERSE
        .get(col)
        .into_iter()
        .flat_map(|r| r.names.iter().map(|(k, v)| (*k, *v)))
}

/// One modifier line of translated column `col` in English, with its own numbers.
/// Advanced-copy ranges glued to a number (`71(65-74)%`) and a trailing marker
/// (`(implicit)`, `(rune)`, kept as the game writes them) are carried over.
pub(crate) fn english_stat(line: &str, col: usize) -> Option<String> {
    let rev = REVERSE.get(col)?;
    let (body, marker) = split_marker(line.trim());
    // Take ranges out: "71(65-74)%" -> "71%" with "(65-74)" remembered after the 71.
    let mut plain = String::with_capacity(body.len());
    let mut ranges: Vec<(usize, &str)> = Vec::new();
    let b = body.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'('
            && i > 0
            && b[i - 1].is_ascii_digit()
            && let Some(end) = token_end_range(b, i)
        {
            ranges.push((plain.len(), &body[i..end]));
            i = end;
            continue;
        }
        let ch_len = utf8_len(b[i]);
        plain.push_str(&body[i..i + ch_len]);
        i += ch_len;
    }
    let (key, spans) = shape_spans(&plain);
    let tokens: Vec<&str> = spans.iter().map(|&(a, e)| &plain[a..e]).collect();
    let range_of = |n: usize| ranges.iter().find(|(at, _)| *at == spans[n].1).map(|(_, r)| *r);
    let cands = rev.stats.get(&key)?;
    let literal_ok = |c: &RevStat| {
        tokens
            .iter()
            .zip(&c.slots)
            .filter(|(_, v)| !**v)
            .map(|(t, _)| *t)
            .eq(c.literals.iter().map(String::as_str))
    };
    // Several English texts can share one translation ("Leeches #% of Physical Damage
    // as Life" and the newer "Leech #% of Physical Attack Damage as Life"): the one the
    // trade site uses most widely wins.
    let fits = || cands.iter().filter(|c| c.slots.len() == tokens.len());
    // Then the fuller English text ("Has # Charm Slots" over "# Charm Slots").
    let rank = |c: &&RevStat| {
        (
            crate::trade_data::text_reach(c.en_key),
            c.en_key.len(),
            std::cmp::Reverse(c.en_key),
        )
    };
    let c = fits()
        .filter(|c| literal_ok(c))
        .max_by_key(rank)
        .or_else(|| fits().max_by_key(rank))?;
    // Values in order, each with its range.
    let values: Vec<(&str, Option<&str>)> = (0..tokens.len())
        .filter(|&n| c.slots[n])
        .map(|n| (tokens[n], range_of(n)))
        .collect();
    if values.len() != c.en_slots.iter().filter(|v| **v).count() {
        return None;
    }
    let mut out = String::with_capacity(c.en_key.len() + 16);
    let (mut v, mut lit, mut slot) = (0, 0, 0);
    for ch in c.en_key.chars() {
        if ch != '#' {
            out.push(ch);
            continue;
        }
        if c.en_slots.get(slot).copied().unwrap_or(true) {
            let (val, range) = values.get(v)?;
            if val.starts_with(['+', '-']) && out.ends_with(['+', '-']) {
                out.pop();
            }
            out.push_str(val);
            if let Some(r) = range {
                out.push_str(r);
            }
            v += 1;
        } else {
            out.push_str(c.en_literals.get(lit)?);
            lit += 1;
        }
        slot += 1;
    }
    if let Some(m) = marker {
        out.push(' ');
        out.push_str(m);
    }
    Some(out)
}

/// `(65-74)` (or with an en dash) starting at `i`: its end.
fn token_end_range(b: &[u8], i: usize) -> Option<usize> {
    let mut k = i + 1;
    if matches!(b.get(k), Some(b'+' | b'-')) {
        k += 1;
    }
    k = number_end(b, k)?;
    k = skip_spaces(b, k);
    if b.get(k) == Some(&b'-') {
        k += 1;
    } else if b.get(k..k + 3) == Some(&[0xE2, 0x80, 0x93]) {
        k += 3;
    } else {
        return None;
    }
    k = skip_spaces(b, k);
    if matches!(b.get(k), Some(b'+' | b'-')) {
        k += 1;
    }
    k = number_end(b, k)?;
    k = skip_spaces(b, k);
    (b.get(k) == Some(&b')')).then_some(k + 1)
}

fn utf8_len(first: u8) -> usize {
    match first {
        0xF0..=0xFF => 4,
        0xE0..=0xEF => 3,
        0xC0..=0xDF => 2,
        _ => 1,
    }
}

/// A trailing ASCII marker the game adds in every language: `(implicit)`, `(rune)`,
/// `(enchant)`, `(crafted)`, `(fractured)`, `(desecrated)`, `(augmented)`, `(unmet)`.
fn split_marker(line: &str) -> (&str, Option<&str>) {
    if line.ends_with(')')
        && let Some(open) = line.rfind(" (")
    {
        let inner = &line[open + 2..line.len() - 1];
        if !inner.is_empty() && inner.bytes().all(|c| c.is_ascii_lowercase() || c == b' ') {
            return (&line[..open], Some(&line[open + 1..]));
        }
    }
    (line, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes() {
        let s = Shape::of("+57 to maximum Life");
        assert_eq!(s.key, "# to maximum Life");
        assert_eq!(s.tokens, ["+57"]);
        let s = Shape::of("Adds (3-5) to (10-12) Fire Damage");
        assert_eq!(s.key, "Adds # to # Fire Damage");
        let s = Shape::of("+# to Level of all Spell Skills");
        assert_eq!(s.key, "# to Level of all Spell Skills");
        let s = Shape::of("Two-Handed 1.5% Life per 100 Mana, Tier1");
        assert_eq!(s.key, "Two-Handed #% Life per # Mana, Tier1");
    }

    #[test]
    fn russian_lines_the_game_texts_lack_come_from_the_trade_site() {
        assert_eq!(
            english_stat("13(6-15)% повышение редкости найденных предметов (implicit)", RU).as_deref(),
            Some("13(6-15)% increased Rarity of Items found (implicit)")
        );
        // Every one-line Russian trade text reads back as some English line.
        let lost: Vec<_> = crate::trade_data::russian_lines()
            .filter(|(_, ru)| english_stat(&ru.replace('#', "7"), RU).is_none())
            .collect();
        assert!(lost.len() < 20, "{} lost: {lost:#?}", lost.len());
    }

    #[test]
    fn names() {
        assert_eq!(name("Exalted Orb", Lang::De), "Erhabene Sphäre");
        assert_eq!(name("Exalted Orb", Lang::Ru), "Сфера возвышения");
        assert_eq!(name("Exalted Orb", Lang::En), "Exalted Orb");
        assert_eq!(name("No Such Thing", Lang::Fr), "No Such Thing");
        assert!(has_name("Vile Robe", Lang::Es));
        assert_ne!(passive_name("Acceleration", Lang::De), "Acceleration");
    }

    #[test]
    fn stat_lines() {
        assert_eq!(
            stat_line("+57 to maximum Life", Lang::De).as_deref(),
            Some("+57 zu maximalem Leben")
        );
        assert_eq!(
            stat_line("+57 to maximum Life", Lang::Ru).as_deref(),
            Some("+57 к максимуму здоровья")
        );
        let ranged = stat_line("(10-20)% increased Spell Damage", Lang::Fr).unwrap();
        assert!(ranged.contains("(10-20)%"), "{ranged}");
        assert_eq!(stat_line("+57 to maximum Life", Lang::En), None);
        assert_eq!(stat_line("Nonsense that is not a stat", Lang::De), None);
        // "reduced" is its own line in the game data.
        let r = stat_line("10% reduced Spell Damage", Lang::De).unwrap();
        assert!(r.starts_with("10%") && !r.contains("increased"), "{r}");
    }

    #[test]
    fn gems_and_the_whole_tree() {
        let d = gem_description("Supports Herald Skills, causing them to deal more damage.", Lang::Ru);
        assert!(d.contains("вестник") && !d.contains('['), "{d}");
        assert_eq!(gem_tag("Herald", Lang::Ru), "Вестник");
        assert_eq!(gem_tag("Herald", Lang::En), "Herald");
        let keystone = "Withered you inflict also increases Chaos Hit Damage Taken\nYou deal no Damage over Time";
        assert!(stat_text(keystone, Lang::Ru).ends_with("Вы не наносите постепенный урон"));
        assert_eq!(
            stat_line("Grants Skill: Into the Breach", Lang::Ru).as_deref(),
            Some("Дарует умение: Проход в Разлом")
        );
    }

    #[test]
    fn multi_line_text() {
        let t = stat_text("+57 to maximum Life\nSomething unknown", Lang::De);
        assert_eq!(t, "+57 zu maximalem Leben\nSomething unknown");
        assert!(matches!(stat_text("Something unknown", Lang::De), Cow::Borrowed(_)));
    }
}
