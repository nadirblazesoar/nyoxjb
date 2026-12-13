//! Item text copied from a game client in another language, turned into the English
//! text the parser reads.
//!
//! Path of Exile 2 copies an item in the client's language: Russian, German, French,
//! Spanish, Portuguese (Brazil), Korean, Japanese, Traditional Chinese or Thai. The
//! language is told by the first line (`Класс предмета: …`, `アイテムクラス: …`); then
//! line by line:
//! * the client's own words (`Rarity: `, `Item Level: `, `Requires: Level 51, 103 Dex`,
//!   `Corrupted`, the `{ Prefix Modifier "…" (Tier: 4) — … }` headers of the advanced
//!   copy) from Exiled Exchange 2's `client_strings` (`data/l10n/client_text.tsv.gz`);
//! * base types, unique, gem and currency names from the game's own names, and
//!   modifier lines by their shape (numbers as `#`), both in
//!   `data/l10n/game_text.tsv.gz` (see [`crate::l10n`]);
//! * the item class from the base type (the client names the class in its language).
//!
//! What is not known (a rare item's random name, flavour text, a modifier line the data
//! lacks) stays as it is: the item is still priced, with that line left out of the
//! search.

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::LazyLock;

use crate::l10n;

/// The language of a game client's item text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ClientLang {
    En,
    Ru,
    De,
    Fr,
    Es,
    Pt,
    Ko,
    Ja,
    /// Traditional Chinese (Taiwan client).
    ZhHant,
    Th,
}

impl ClientLang {
    pub const ALL: [Self; 10] = [
        Self::En,
        Self::Ru,
        Self::De,
        Self::Fr,
        Self::Es,
        Self::Pt,
        Self::Ko,
        Self::Ja,
        Self::ZhHant,
        Self::Th,
    ];

    /// Column in `client_text.tsv` (English first).
    fn col(self) -> usize {
        Self::ALL.iter().position(|l| *l == self).unwrap_or(0)
    }

    /// Column of the translated texts in `game_text.tsv` (`None` for English).
    fn text_col(self) -> Option<usize> {
        self.col().checked_sub(1)
    }

    pub fn code(self) -> &'static str {
        ["en", "ru", "de", "fr", "es", "pt", "ko", "ja", "zh-Hant", "th"][self.col()]
    }
}

const CLIENT_TEXT_GZ: &[u8] = include_bytes!("../data/l10n/client_text.tsv.gz");

type Texts = [&'static str; 10];

struct Data {
    /// Client strings (`ITEM_CLASS` → `["Item Class: ", "Класс предмета: ", …]`).
    keys: HashMap<&'static str, Texts>,
    /// Requirement words and the superior wrapper.
    words: HashMap<&'static str, Texts>,
    /// English base type → Exiled Exchange 2 item category (`Ring`, `Body Armour`).
    classes: HashMap<&'static str, &'static str>,
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    let mut raw = String::new();
    let _ = flate2::read::GzDecoder::new(CLIENT_TEXT_GZ).read_to_string(&mut raw);
    let raw: &'static str = Box::leak(raw.into_boxed_str());
    let mut d = Data {
        keys: HashMap::new(),
        words: HashMap::new(),
        classes: HashMap::new(),
    };
    for line in raw.lines().filter(|l| !l.starts_with('#')) {
        let mut cells = line.split('\t');
        let (Some(kind), Some(key)) = (cells.next(), cells.next()) else {
            continue;
        };
        match kind {
            "k" | "w" => {
                let mut texts: Texts = [""; 10];
                for (slot, cell) in texts.iter_mut().zip(cells) {
                    *slot = cell;
                }
                if kind == "k" {
                    d.keys.insert(key, texts);
                } else {
                    d.words.insert(key, texts);
                }
            }
            "c" => {
                if let Some(cat) = cells.next() {
                    d.classes.insert(key, cat);
                }
            }
            _ => {}
        }
    }
    d
});

fn key(k: &str, lang: ClientLang) -> &'static str {
    DATA.keys.get(k).map_or("", |t| t[lang.col()])
}

/// "Grants Skill: " in translated column `col` of the game texts.
pub(crate) fn grants_skill(col: usize) -> Option<&'static str> {
    let lang = ClientLang::ALL.into_iter().find(|l| l.text_col() == Some(col))?;
    Some(key("GRANTS_SKILL", lang)).filter(|s| !s.is_empty())
}

fn en(k: &str) -> &'static str {
    key(k, ClientLang::En)
}

/// The client language of an item text, from its first line.
pub fn detect(text: &str) -> Option<ClientLang> {
    let first = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    ClientLang::ALL.into_iter().find(|&lang| {
        [key("ITEM_CLASS", lang), key("RARITY", lang)]
            .iter()
            .any(|k| !k.is_empty() && first.starts_with(k.trim_end()))
    })
}

/// `text` (copied from a non-English client) in English, with the client's language.
/// `None` for English text or text that is not an item in a known language.
pub fn to_english(text: &str) -> Option<(String, ClientLang)> {
    let lang = detect(text)?;
    if lang == ClientLang::En {
        return None;
    }
    Some((translate(text, lang), lang))
}

const SEPARATOR: &str = "--------";

fn translate(text: &str, lang: ClientLang) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut sections: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines().map(str::trim) {
        if line == SEPARATOR {
            sections.push(Vec::new());
        } else if !line.is_empty() {
            sections.last_mut().expect("one section").push(line);
        }
    }
    let mut out: Vec<String> = Vec::new();
    for (i, section) in sections.iter().enumerate() {
        if i > 0 {
            out.push(SEPARATOR.to_owned());
        }
        if i == 0 {
            out.extend(header(section, lang));
        } else {
            out.extend(section.iter().map(|l| line(l, lang)));
        }
    }
    out.join("\n")
}

/// `Item Class`, `Rarity` and the name lines.
fn header(lines: &[&str], lang: ClientLang) -> Vec<String> {
    let mut class = None;
    let mut rarity = None;
    let mut names = Vec::new();
    for l in lines {
        if let Some(v) = strip(l, key("ITEM_CLASS", lang)) {
            class = Some(v.trim());
        } else if let Some(v) = strip(l, key("RARITY", lang)) {
            rarity = Some(v.trim());
        } else {
            names.push(*l);
        }
    }
    let rarity_key = rarity.and_then(|r| {
        [
            "RARITY_NORMAL",
            "RARITY_MAGIC",
            "RARITY_RARE",
            "RARITY_UNIQUE",
            "RARITY_GEM",
            "RARITY_CURRENCY",
            "RARITY_DIVCARD",
            "RARITY_QUEST",
        ]
        .into_iter()
        .find(|k| key(k, lang).trim() == r)
    });
    let col = lang.text_col();
    let name_en = |n: &str| col.and_then(|c| l10n::english_name(n, c));

    // Names: the base type (and a unique's name) in English; a rare's random name and
    // anything unknown stay as they are.
    let mut base_en: Option<&'static str> = None;
    let names_en: Vec<String> = match rarity_key {
        Some("RARITY_NORMAL") => names
            .iter()
            .map(|n| {
                let bare = unwrap_superior(n, lang).unwrap_or(n);
                match name_en(bare) {
                    Some(b) => {
                        base_en = Some(b);
                        b.to_owned()
                    }
                    None => (*n).to_owned(),
                }
            })
            .collect(),
        Some("RARITY_MAGIC") => names
            .iter()
            .map(|n| match name_en(n).or_else(|| col.and_then(|c| base_inside(n, c))) {
                Some(b) => {
                    base_en = Some(b);
                    b.to_owned()
                }
                None => (*n).to_owned(),
            })
            .collect(),
        Some("RARITY_RARE") => names
            .iter()
            .enumerate()
            .map(|(i, n)| {
                // The last line is the base type; a single line is an unidentified base.
                if i + 1 == names.len()
                    && let Some(b) = name_en(n)
                {
                    base_en = Some(b);
                    return b.to_owned();
                }
                (*n).to_owned()
            })
            .collect(),
        _ => names
            .iter()
            .map(|n| match name_en(n) {
                Some(b) => {
                    if DATA.classes.contains_key(b) {
                        base_en = Some(b);
                    }
                    b.to_owned()
                }
                None => (*n).to_owned(),
            })
            .collect(),
    };

    let mut out = Vec::new();
    if let Some(c) = class {
        let class_en = base_en.and_then(class_of).unwrap_or(c);
        out.push(format!("{}{class_en}", en("ITEM_CLASS")));
    }
    if let Some(r) = rarity {
        let r_en = match rarity_key {
            Some(k) => en(k),
            None => r,
        };
        out.push(format!("{}{r_en}", en("RARITY")));
    }
    out.extend(names_en);
    out
}

/// The English item class of a base type (as the English client writes it).
fn class_of(base: &str) -> Option<&'static str> {
    let cat = *DATA.classes.get(base)?;
    Some(match cat {
        "Ring" => "Rings",
        "Amulet" => "Amulets",
        "Belt" => "Belts",
        "Helmet" => "Helmets",
        "Body Armour" => "Body Armours",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Shield" | "Targe" | "CrestShield" | "TowerShield" => "Shields",
        "Buckler" => "Bucklers",
        "Focus" => "Foci",
        "Quiver" => "Quivers",
        "Jewel" => "Jewels",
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
        "Flask" if base.contains("Mana") => "Mana Flasks",
        "Flask" => "Life Flasks",
        "Charm" => "Charms",
        "Map" => "Waystones",
        "Relic" => "Relics",
        "Currency" => "Stackable Currency",
        "Active Skill Gem" | "MetaSkillGem" => "Skill Gems",
        "Support Skill Gem" => "Support Gems",
        "UncutSkillGem" if base.starts_with("Uncut Spirit") => "Uncut Spirit Gems",
        "UncutSkillGem" if base.starts_with("Uncut Support") => "Uncut Support Gems",
        "UncutSkillGem" => "Uncut Skill Gems",
        _ => return None,
    })
}

/// The longest known base type name inside a magic item's name ("Prefix Base Suffix").
fn base_inside(name: &str, col: usize) -> Option<&'static str> {
    l10n::names_of(col)
        .filter(|(loc, en)| loc.chars().count() >= 3 && DATA.classes.contains_key(en) && name.contains(loc))
        .max_by_key(|(loc, _)| loc.len())
        .map(|(_, en)| en)
}

/// "{} высокого качества" around a name → the bare name.
fn unwrap_superior(name: &str, lang: ClientLang) -> Option<&str> {
    let pattern = DATA.words.get("SUPERIOR")?[lang.col()];
    let (pre, post) = pattern.split_once("{}")?;
    name.strip_prefix(pre)?.strip_suffix(post).map(str::trim)
}

/// `l` without the client string `prefix` (compared without trailing spaces, and with a
/// full-width colon written as `:`).
fn strip<'a>(l: &'a str, prefix: &str) -> Option<&'a str> {
    if prefix.is_empty() {
        return None;
    }
    if let Some(rest) = l.strip_prefix(prefix) {
        return Some(rest);
    }
    let p = prefix.trim_end();
    let rest = l.strip_prefix(p)?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim_start())
}

/// Client strings that start a line, followed by a value (`Item Level: 82`), longest
/// first so `Уровень предмета: ` wins over `Уровень: `.
const PREFIX_KEYS: &[&str] = &[
    "ITEM_LEVEL",
    "GEM_LEVEL",
    "STACK_SIZE",
    "SOCKETS",
    "QUALITY",
    "PHYSICAL_DAMAGE",
    "ELEMENTAL_DAMAGE",
    "LIGHTNING_DAMAGE",
    "COLD_DAMAGE",
    "FIRE_DAMAGE",
    "CRIT_CHANCE",
    "ATTACK_SPEED",
    "ARMOUR",
    "EVASION",
    "ENERGY_SHIELD",
    "RUNIC_WARD",
    "BLOCK_CHANCE",
    "CHARM_SLOTS",
    "BASE_SPIRIT",
    "PRICE_NOTE",
    "WAYSTONE_TIER",
    "RELOAD_SPEED",
    "AREA_LEVEL",
    "WAYSTONE_MONSTER_LEVEL",
    "WAYSTONE_REVIVES",
    "WAYSTONE_PACK_SIZE",
    "WAYSTONE_MAGIC_MONSTERS",
    "WAYSTONE_RARE_MONSTERS",
    "WAYSTONE_DROP_CHANCE",
    "WAYSTONE_RARITY",
    "WAYSTONE_MONSTER_RARITY",
    "WAYSTONE_EFFECTIVENESS",
];

/// Lines that are a client string on their own (`Corrupted`).
const FLAG_KEYS: &[&str] = &[
    "DOUBLE_CORRUPTED",
    "CORRUPTED",
    "MIRRORED",
    "FRACTURED_ITEM",
    "UNMODIFIABLE",
    "SANCTIFIED",
];

fn line(l: &str, lang: ClientLang) -> String {
    if l.starts_with('{') && l.ends_with('}') {
        return mod_header(l, lang);
    }
    if let Some(rest) = strip(l, key("REQUIRES", lang)) {
        return format!("{}{}", en("REQUIRES"), requirements(rest, lang));
    }
    if let Some(rest) = strip(l, key("REQUIREMENTS", lang)).filter(|r| r.is_empty() || *r == ":") {
        let _ = rest;
        return format!("{}:", en("REQUIREMENTS"));
    }
    if let Some(rest) = strip(l, key("GRANTS_SKILL", lang)) {
        // The game's own line when the data has it, else level and gem name apart.
        if let Some(col) = lang.text_col()
            && let Some(s) = l10n::english_stat(l, col)
            && s.starts_with(en("GRANTS_SKILL").trim_end())
        {
            return s;
        }
        return format!("{}{}", en("GRANTS_SKILL"), granted_skill(rest, lang));
    }
    let mut prefixes: Vec<(&str, &str)> = PREFIX_KEYS.iter().map(|k| (key(k, lang), en(k))).collect();
    prefixes.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    for (p, e) in prefixes {
        if let Some(rest) = strip(l, p) {
            return format!("{e}{rest}");
        }
    }
    for k in FLAG_KEYS {
        if !key(k, lang).trim().is_empty() && l == key(k, lang).trim() {
            return en(k).to_owned();
        }
    }
    if let Some(un) = DATA.words.get("UNIDENTIFIED")
        && !un[lang.col()].is_empty()
        && let Some(rest) = l.strip_prefix(un[lang.col()])
    {
        // "Неопознано (Ранг 3)" -> "Unidentified (Tier 3)".
        let tier: String = rest.chars().filter(char::is_ascii_digit).collect();
        return if tier.is_empty() {
            un[0].to_owned()
        } else {
            format!("{} (Tier {tier})", un[0])
        };
    }
    if let Some(col) = lang.text_col()
        && let Some(s) = l10n::english_stat(l, col)
    {
        return s;
    }
    l.to_owned()
}

/// `Уровень 78, 89 Сила, 89 Ловк (unmet)` → `Level 78, 89 Str, 89 Dex (unmet)`.
fn requirements(rest: &str, lang: ClientLang) -> String {
    let w = |k: &str| DATA.words.get(k).map_or("", |t| t[lang.col()]);
    rest.split(',')
        .map(|part| {
            let mut p = part.trim().to_owned();
            if let Some(level) = Some(w("LEVEL")).filter(|s| !s.is_empty()) {
                p = p.replacen(level, "Level", 1);
            }
            for (k, short) in [("STR", "Str"), ("DEX", "Dex"), ("INT", "Int")] {
                for word in w(k).split('|').filter(|s| !s.is_empty()) {
                    if p.contains(word) {
                        p = p.replacen(word, short, 1);
                        break;
                    }
                }
            }
            p
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `Уровень 20 <gem>` → `Level 20 <gem in English>`; the level word and number may
/// also come after the name (`<gem> เลเวล 18`) or be glued to it (`18레벨 <gem>`).
fn granted_skill(rest: &str, lang: ClientLang) -> String {
    let level = DATA.words.get("LEVEL").map_or("", |t| t[lang.col()]);
    let rest = rest.trim();
    if level.is_empty() || !rest.contains(level) {
        return rest.to_owned();
    }
    let Some(start) = rest.find(|c: char| c.is_ascii_digit()) else {
        return rest.to_owned();
    };
    let digits: String = rest[start..].chars().take_while(char::is_ascii_digit).collect();
    let gem = format!("{}{}", &rest[..start], &rest[start + digits.len()..])
        .replacen(level, "", 1)
        .trim()
        .to_owned();
    let gem = lang
        .text_col()
        .and_then(|c| l10n::english_name(&gem, c))
        .map_or(gem, str::to_owned);
    format!("Level {digits} {gem}")
}

/// `{ Префикс "Злокачественный" (Уровень: 4) — Урон, Хаос }` →
/// `{ Prefix Modifier "Злокачественный" (Tier: 4) — Damage, Chaos }`.
fn mod_header(l: &str, lang: ClientLang) -> String {
    let inner = l.trim_start_matches('{').trim_end_matches('}').trim();
    let (left, tags) = match inner.split_once(" — ") {
        Some((a, b)) => (a, Some(b)),
        None => (inner, None),
    };
    // The client word without decoration ("Préfixe : «" -> "Préfixe").
    let word_in = |k: &str, lang: ClientLang| {
        key(k, lang)
            .split([':', '«', '"'])
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches(':')
            .to_owned()
    };
    // The client's word, or the English one (some headers stay English).
    let lower = left.to_lowercase();
    let has = |k: &str| {
        [lang, ClientLang::En].into_iter().any(|lg| {
            let w = word_in(k, lg);
            !w.is_empty() && lower.contains(&w.to_lowercase())
        })
    };
    let mut parts: Vec<&str> = Vec::new();
    for (k, e) in [
        ("FRACTURED_MODIFIER", "Fractured"),
        ("DESECRATED_MODIFIER", "Desecrated"),
        ("CRAFTED_MODIFIER", "Crafted"),
    ] {
        if has(k) {
            parts.push(e);
        }
    }
    let kind = if has("CORRUPTED_MODIFIER") {
        "Corruption Implicit Modifier"
    } else if has("UNIQUE_MODIFIER") {
        "Unique Modifier"
    } else if has("IMPLICIT_MODIFIER") {
        "Implicit Modifier"
    } else if has("PREFIX_MODIFIER") {
        "Prefix Modifier"
    } else if has("SUFFIX_MODIFIER") {
        "Suffix Modifier"
    } else if has("ENCHANT_MODIFIER") {
        "Enchant Modifier"
    } else {
        "Modifier"
    };
    parts.push(kind);
    let mut out = format!("{{ {}", parts.join(" "));
    // The affix name between quotes of any kind.
    let opens = ['"', '«', '「', '“', '『'];
    if let Some(start) = left.find(opens) {
        let open_len = left[start..].chars().next().map_or(1, char::len_utf8);
        let rest = &left[start + open_len..];
        if let Some(end) = rest.find(['"', '»', '」', '”', '』']) {
            out.push_str(&format!(" \"{}\"", rest[..end].trim()));
        }
    }
    // The tier: the first number in parentheses.
    if let Some(open) = left.find(['(', '（']) {
        let digits: String = left[open..]
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(char::is_ascii_digit)
            .collect();
        if !digits.is_empty() {
            out.push_str(&format!(" (Tier: {digits})"));
        }
    }
    if let Some(tags) = tags {
        let tags: Vec<String> = tags.split(',').map(|t| tag(t.trim(), lang)).collect();
        out.push_str(" — ");
        out.push_str(&tags.join(", "));
    }
    out.push_str(" }");
    out
}

fn tag(t: &str, lang: ClientLang) -> String {
    const TAGS: &[&str] = &[
        "LIFE_TAG",
        "MANA_TAG",
        "ARMOUR_TAG",
        "EVASION_TAG",
        "ENERGY_SHIELD_TAG",
        "PHYSICAL_TAG",
        "FIRE_TAG",
        "COLD_TAG",
        "LIGHTNING_TAG",
        "CHAOS_TAG",
        "ATTACK_TAG",
        "CASTER_TAG",
        "SPEED_TAG",
        "ATTRIBUTE_TAG",
        "MINION_TAG",
    ];
    TAGS.iter()
        .find(|k| key(k, lang).eq_ignore_ascii_case(t))
        .map_or_else(|| t.to_owned(), |k| en(k).to_owned())
}

#[cfg(test)]
mod tests_support {
    use super::*;

    /// The client's words for `k` in `lang` (test helper for writing localized items).
    fn k(k: &str, lang: ClientLang) -> &'static str {
        key(k, lang)
    }

    /// An English item text as a client in `lang` would copy it: client words, names and
    /// modifier lines translated (what the data knows).
    pub(super) fn localize(text: &str, lang: ClientLang) -> String {
        let col = lang.text_col().unwrap();
        text.lines()
            .map(|l| {
                for key_name in ["ITEM_CLASS", "RARITY", "ITEM_LEVEL", "QUALITY", "REQUIRES"] {
                    if let Some(rest) = l.strip_prefix(en(key_name)) {
                        let rest = match key_name {
                            "RARITY" => ["RARITY_NORMAL", "RARITY_MAGIC", "RARITY_RARE", "RARITY_UNIQUE"]
                                .into_iter()
                                .find(|r| en(r) == rest)
                                .map_or_else(|| rest.to_owned(), |rk| k(rk, lang).to_owned()),
                            "REQUIRES" => rest.replace("Level", DATA.words["LEVEL"][lang.col()]).replace(
                                " Int",
                                &format!(" {}", DATA.words["INT"][lang.col()].split('|').next().unwrap()),
                            ),
                            _ => rest.to_owned(),
                        };
                        return format!("{}{rest}", k(key_name, lang));
                    }
                }
                if let Some(n) = crate::l10n::name_in(l, col) {
                    return n.to_owned();
                }
                crate::l10n::stat_line_in(l, col).unwrap_or_else(|| l.to_owned())
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::localize;
    use super::*;
    use crate::parse_item;

    const RING: &str = "Item Class: Rings\nRarity: Rare\nRune Loop\nPrismatic Ring\n--------\nRequires: Level 51, 103 Int\n--------\nItem Level: 79\n--------\n+8% to all Elemental Resistances (implicit)\n--------\n+143 to Evasion Rating\n+12 to Strength\n+57 to maximum Life\n";

    #[test]
    fn detects_the_client_language() {
        assert_eq!(detect(RING), Some(ClientLang::En));
        assert_eq!(detect("Класс предмета: Кольца\nРедкость: Редкий"), Some(ClientLang::Ru));
        assert_eq!(detect("アイテムクラス: 指輪"), Some(ClientLang::Ja));
        assert_eq!(detect("hello"), None);
        assert!(to_english(RING).is_none());
    }

    #[test]
    fn russian_ring_reads_like_the_english_one() {
        let ru = localize(RING, ClientLang::Ru);
        assert!(ru.starts_with("Класс предмета: "), "{ru}");
        assert!(ru.contains("к максимуму здоровья"), "{ru}");
        let (en_text, lang) = to_english(&ru).unwrap();
        assert_eq!(lang, ClientLang::Ru);
        let a = parse_item(RING).unwrap().item;
        let b = parse_item(&en_text).unwrap().item;
        assert_eq!(b.item_class.as_deref(), Some("Rings"), "{en_text}");
        assert_eq!(b.base_type, a.base_type, "{en_text}");
        assert_eq!(b.rarity, a.rarity);
        assert_eq!(b.item_level, a.item_level);
        assert_eq!(b.requirements, a.requirements, "{en_text}");
        let lines = |i: &crate::ItemData| -> Vec<String> {
            i.mods
                .iter()
                .flat_map(|m| m.lines.iter().map(|l| l.text.clone()))
                .collect()
        };
        assert_eq!(lines(&b), lines(&a), "{en_text}");
    }

    #[test]
    fn every_language_parses_through_the_parser() {
        for lang in super::coverage::ALL_FOREIGN {
            let loc = localize(RING, lang);
            let parsed = parse_item(&loc)
                .unwrap_or_else(|e| panic!("{lang:?}: {e:?}\n{loc}"))
                .item;
            assert_eq!(parsed.base_type.as_deref(), Some("Prismatic Ring"), "{lang:?}\n{loc}");
            assert_eq!(parsed.item_class.as_deref(), Some("Rings"), "{lang:?}");
            assert!(parsed.mods.len() >= 3, "{lang:?}: {:?}", parsed.mods);
        }
    }

    #[test]
    fn advanced_header_and_ranges() {
        let l = "{ Префикс \"Злокачественный\" (Уровень: 4) — Хаос }";
        assert_eq!(
            mod_header(l, ClientLang::Ru),
            "{ Prefix Modifier \"Злокачественный\" (Tier: 4) — Chaos }"
        );
        let ru = crate::l10n::stat_line("71% increased Chaos Damage", crate::l10n::Lang::Ru).unwrap();
        let ranged = ru.replacen("71", "71(65-74)", 1);
        assert_eq!(
            crate::l10n::english_stat(&ranged, 0).as_deref(),
            Some("71(65-74)% increased Chaos Damage")
        );
        let marked = format!("{ru} (implicit)");
        assert_eq!(
            crate::l10n::english_stat(&marked, 0).as_deref(),
            Some("71% increased Chaos Damage (implicit)")
        );
    }

    #[test]
    fn requirements_and_flags() {
        assert_eq!(
            requirements("Уровень 78, 89 Сила, 89 Ловк", ClientLang::Ru),
            "Level 78, 89 Str, 89 Dex"
        );
        assert_eq!(line("Осквернено", ClientLang::Ru), "Corrupted");
        assert_eq!(line("Неопознано", ClientLang::Ru), "Unidentified");
        assert_eq!(line("Уровень предмета: 82", ClientLang::Ru), "Item Level: 82");
    }
}

#[cfg(test)]
mod coverage {
    use super::*;
    use crate::parse_item;

    pub(super) const ALL_FOREIGN: [ClientLang; 9] = [
        ClientLang::Ru,
        ClientLang::De,
        ClientLang::Fr,
        ClientLang::Es,
        ClientLang::Pt,
        ClientLang::Ko,
        ClientLang::Ja,
        ClientLang::ZhHant,
        ClientLang::Th,
    ];

    /// English fixtures written as each client would copy them, read back: the base
    /// type, class and every modifier line must come back unchanged.
    #[test]
    fn fixtures_round_trip() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/items/ee2");
        let mut report = Vec::new();
        for lang in super::coverage::ALL_FOREIGN {
            let (mut total, mut same, mut untranslated, mut all_lines) = (0, 0, 0, 0);
            for e in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = e.path();
                if path.extension().is_none_or(|x| x != "txt") {
                    continue;
                }
                // Ranges out ("10(1-16)" -> "10") so the helper can write every line in
                // the client's language; glued ranges have their own test.
                let text = without_ranges(&std::fs::read_to_string(&path).unwrap());
                let Ok(a) = parse_item(&text) else { continue };
                let loc = super::tests_support::localize(&text, lang);
                let b = parse_item(&loc)
                    .unwrap_or_else(|e| panic!("{lang:?} {}: {e:?}\n{loc}", path.display()))
                    .item;
                total += 1;
                let (en_lines, loc_lines) = (text.lines().count(), loc.lines().filter(|l| text.contains(*l)).count());
                untranslated += loc_lines;
                all_lines += en_lines;
                let lines = |i: &crate::ItemData| -> Vec<String> {
                    i.mods
                        .iter()
                        .flat_map(|m| m.lines.iter().map(|l| l.text.clone()))
                        .collect()
                };
                if b.base_type == a.item.base_type && b.item_class == a.item.item_class && lines(&b) == lines(&a.item) {
                    same += 1;
                } else {
                    report.push(format!(
                        "{lang:?} {}: base {:?}/{:?} class {:?}/{:?}\n  en {:?}\n  tr {:?}",
                        path.file_name().unwrap().to_string_lossy(),
                        a.item.base_type,
                        b.base_type,
                        a.item.item_class,
                        b.item_class,
                        lines(&a.item),
                        lines(&b)
                    ));
                }
            }
            report.push(format!(
                "{lang:?}: {same}/{total} identical, {untranslated}/{all_lines} lines left as in English"
            ));
            // German names "Gemini Crossbow" and "Twin Crossbow" alike: one miss is allowed.
            assert!(total >= 20 && same + 1 >= total, "{}", report.join("\n"));
        }
        println!("{}", report.join("\n"));
    }

    fn without_ranges(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            out.push(c);
            if c.is_ascii_digit() && chars.peek() == Some(&'(') {
                let rest: String = chars.clone().take_while(|&c| c != ')').collect();
                if rest[1..].chars().all(|c| c.is_ascii_digit() || c == '-' || c == '.') && rest.len() > 1 {
                    for _ in 0..=rest.chars().count() {
                        chars.next();
                    }
                }
            }
        }
        out
    }
}
