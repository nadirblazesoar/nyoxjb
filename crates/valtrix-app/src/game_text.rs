// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! The game's own texts (item, gem, currency and passive names, modifier lines) in the
//! game language of the interface (see [`crate::i18n::data_lang`]).
//!
//! Data and matching live in [`valtrix_poe_data::l10n`]; English stays the key in every
//! model, so these helpers are for display only and return the English text when no
//! translation is known. The language is app-wide state, set once per frame from the
//! config ([`set_lang`]), so deeply nested drawing code needs no extra parameter.

use std::borrow::Cow;
use std::sync::atomic::{AtomicU8, Ordering};

use valtrix_core::config::Language;
use valtrix_poe_data::trade_data::Lang;
use valtrix_poe_data::{ItemData, Rarity, item_names, l10n};

#[cfg(not(test))]
static LANG: AtomicU8 = AtomicU8::new(0);
// Tests run side by side: each thread has its own language.
#[cfg(test)]
thread_local!(static LANG: AtomicU8 = const { AtomicU8::new(0) });

#[cfg(not(test))]
fn with_lang<R>(f: impl FnOnce(&AtomicU8) -> R) -> R {
    f(&LANG)
}
#[cfg(test)]
fn with_lang<R>(f: impl FnOnce(&AtomicU8) -> R) -> R {
    LANG.with(f)
}

const LANGS: [Lang; 6] = [Lang::En, Lang::Ru, Lang::De, Lang::Fr, Lang::Es, Lang::Pt];

/// Sets the game language from the interface language.
pub fn set_lang(lang: Language) {
    let data = crate::i18n::data_lang(lang);
    let i = LANGS.iter().position(|l| *l == data).unwrap_or(0);
    with_lang(|l| l.store(i as u8, Ordering::Relaxed));
}

/// Current game language.
pub fn lang() -> Lang {
    LANGS[(with_lang(|l| l.load(Ordering::Relaxed)) as usize).min(LANGS.len() - 1)]
}

/// Item, unique, gem or currency name.
pub fn name(en: &str) -> &str {
    l10n::name(en, lang())
}

/// Skill gem name. Builds may carry a support's name without the rank 1.0 added
/// (`Fire Penetration` for `Fire Penetration II`): then the ranked name is translated
/// and shown without its rank.
pub fn gem(en: &str) -> &str {
    let lang = lang();
    if lang == Lang::En || l10n::has_name(en, lang) {
        return name(en);
    }
    [" I", " II", " III"]
        .iter()
        .find_map(|rank| l10n::translated_name(&format!("{}{rank}", en.trim()), lang)?.strip_suffix(rank))
        .unwrap_or(en)
}

/// What a gem does.
pub fn gem_description(en: &str) -> &str {
    l10n::gem_description(en, lang())
}

/// Tags of a gem in one line.
pub fn gem_tags(tags: &[String]) -> String {
    let tags: Vec<&str> = tags.iter().map(|t| l10n::gem_tag(t, lang())).collect();
    tags.join(", ")
}

/// Name of a passive tree node.
pub fn passive(en: &str) -> &str {
    l10n::passive_name(en, lang())
}

/// Modifier / stat text (one or more lines); untranslated lines stay English.
pub fn stat(en: &str) -> Cow<'_, str> {
    l10n::stat_text(en, lang())
}

/// [`stat`] for an owned text (no copy when nothing is translated).
pub fn stat_string(en: String) -> String {
    match l10n::stat_text(&en, lang()) {
        Cow::Owned(s) => s,
        Cow::Borrowed(_) => en,
    }
}

/// An item as a trade whisper names it (`Exalted Orb`, `Astramentis Onyx Amulet`):
/// the whole name, a unique or rare name with or without its base, or a magic name around
/// its base. What the game's words do not cover stays as written.
pub fn item_line(en: &str) -> Cow<'_, str> {
    let lang = lang();
    if lang == Lang::En || l10n::has_name(en, lang) {
        return Cow::Borrowed(name(en));
    }
    for (i, _) in en.match_indices(' ') {
        let (head, base) = (&en[..i], &en[i + 1..]);
        if l10n::has_name(base, lang) && l10n::is_name(head) {
            return Cow::Owned(format!("{} {}", name(head), name(base)));
        }
        if l10n::has_name(base, lang)
            && let Some(rare) = item_names::rare_name(head, lang)
        {
            return Cow::Owned(format!("{rare} {}", name(base)));
        }
    }
    if let Some(rare) = item_names::rare_name(en, lang) {
        return Cow::Owned(rare);
    }
    // A magic name: the longest base type inside it.
    let words: Vec<&str> = en.split(' ').collect();
    for len in (1..words.len()).rev() {
        for base in words.windows(len).map(|w| w.join(" ")) {
            if l10n::has_name(&base, lang)
                && let Some(magic) = item_names::magic_name(en, &base, lang)
            {
                return Cow::Owned(magic);
            }
        }
    }
    Cow::Borrowed(en)
}

/// Title and base line of a parsed item. An item without a name of its own (normal or
/// unidentified) has its base for the title and no second line.
pub fn item_title(item: &ItemData) -> (Cow<'_, str>, Option<&str>) {
    let base = item.base_type.as_deref();
    let title = match (&item.rarity, item.name.as_deref()) {
        (Some(Rarity::Unique | Rarity::Currency | Rarity::Gem), Some(n)) => Cow::Borrowed(name(n)),
        (Some(Rarity::Magic), Some(n)) => base
            .and_then(|b| item_names::magic_name(n, b, lang()))
            .map_or_else(|| item_line(n), Cow::Owned),
        (_, Some(n)) => item_line(n),
        (_, None) => Cow::Borrowed(base.map_or("?", name)),
    };
    let base = base.filter(|b| item.name.as_deref().is_some_and(|n| n != *b)).map(name);
    (title, base)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_without_a_name_shows_its_base_once() {
        let item = |text: &str| valtrix_poe_data::parse_item(text).unwrap().item;
        let unidentified = item(include_str!("../../../tests/fixtures/items/ee2/UnidentifiedBase.txt"));
        let (title, base) = item_title(&unidentified);
        assert_eq!(Some(title.as_ref()), unidentified.base_type.as_deref());
        assert_eq!(base, None);
        let rare = item(include_str!("../../../tests/fixtures/items/ee2/RareItem.txt"));
        assert_eq!(item_title(&rare), ("Oblivion Strike".into(), Some("Rider Bow")));
    }

    #[test]
    fn follows_the_interface_language() {
        set_lang(Language::De);
        assert_eq!(lang(), Lang::De);
        assert_eq!(name("Exalted Orb"), "Erhabene Sphäre");
        assert_eq!(item_line("Headhunter Heavy Belt"), "Kopfjäger Robuster Gürtel");
        assert_eq!(item_line("Ab Aeterno Grand Cuisses"), "Ab Aeterno Große Beinschienen");
        assert_eq!(item_line("Doom Grip Of Nothing"), "Doom Grip Of Nothing");
        assert_eq!(gem("Fire Penetration"), "Durchdringendes Feuer");
        assert_eq!(gem("Fireball"), "Feuerball");
        set_lang(Language::Ru);
        assert_eq!(item_line("Doom Grip"), "Роковая цепкость");
        assert_eq!(
            item_line("Crackling Temple Maul of the Brute"),
            "Пульсирующая Храмовая дубина силача"
        );
        set_lang(Language::Pl);
        assert_eq!(lang(), Lang::En);
        assert_eq!(name("Exalted Orb"), "Exalted Orb");
        set_lang(Language::En);
    }
}
