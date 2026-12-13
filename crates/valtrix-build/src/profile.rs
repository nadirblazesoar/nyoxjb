// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! poe.ninja character pages: account / league / character name, as typed by the user
//! or taken from a pasted poe.ninja link, and the page links built from them (opened in
//! the user's browser; the app itself never requests them).

/// Site root (also used for the links the user opens in the browser).
pub const NINJA: &str = "https://poe.ninja";

/// One character's poe.ninja profile, in poe.ninja's URL form.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProfileRef {
    /// Account in URL form: `Name-1234` (the `#` of `Name#1234` becomes `-`).
    pub account: String,
    /// League slug, e.g. `conquerorsofwraeclast`.
    pub league: String,
    pub character: String,
}

impl ProfileRef {
    /// Builds a reference from user input (`Name#1234` or `Name-1234`), a league
    /// *name* (as the trade site / config spells it) and a character name.
    pub fn new(account: &str, league_name: &str, character: &str) -> Option<Self> {
        let account = account_slug(account)?;
        let character = character.trim();
        let league = league_slug(league_name);
        if character.is_empty() || !valid_name(character) || league.is_empty() {
            return None;
        }
        Some(Self {
            account,
            league,
            character: character.to_owned(),
        })
    }

    /// The character page on poe.ninja (opened in the browser).
    pub fn page_url(&self) -> String {
        format!(
            "{NINJA}/poe2/profile/{}/{}/character/{}",
            enc(&self.account),
            enc(&self.league),
            enc(&self.character)
        )
    }

    /// `Name#1234` for display.
    pub fn account_display(&self) -> String {
        account_display(&self.account)
    }
}

/// The account's character list on poe.ninja.
pub fn account_page_url(account: &str) -> Option<String> {
    account_slug(account).map(|a| format!("{NINJA}/poe2/profile/{}", enc(&a)))
}

/// `Name#1234` / `Name-1234` → `Name-1234` (poe.ninja replaces the `#` before the
/// trailing digits with `-`). `None` for empty or obviously invalid input.
pub fn account_slug(input: &str) -> Option<String> {
    let s = input.trim();
    if s.is_empty() || !valid_name(s) {
        return None;
    }
    Some(swap_discriminator(s, '#', '-'))
}

/// `Name-1234` → `Name#1234`.
pub fn account_display(slug: &str) -> String {
    swap_discriminator(slug.trim(), '-', '#')
}

/// Replaces `from` with `to` when it directly precedes the trailing digits (the same
/// rule poe.ninja's front end uses, so names containing `-` elsewhere are kept).
fn swap_discriminator(s: &str, from: char, to: char) -> String {
    let digits = s.chars().rev().take_while(char::is_ascii_digit).count();
    let head_len = s.len() - digits; // digits are ASCII: byte count == char count
    match s[..head_len].strip_suffix(from) {
        Some(head) if digits > 0 => format!("{head}{to}{}", &s[head_len..]),
        _ => s.to_owned(),
    }
}

fn valid_name(s: &str) -> bool {
    s.len() <= 64
        && !s
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '/' | '?' | '&' | '\\'))
}

/// League name → poe.ninja slug: `Conquerors of Wraeclast` → `conquerorsofwraeclast`,
/// `HC SSF Conquerors of Wraeclast` → `conquerorsofwraeclasthcssf`,
/// `Some Private League (PL12345)` → `pl12345`. An existing slug is returned as is.
pub fn league_slug(name: &str) -> String {
    let name = name.trim();
    if let Some(open) = name.rfind("(PL")
        && let Some(id) = name[open + 1..].strip_suffix(')')
        && id.len() > 2
        && id[2..].chars().all(|c| c.is_ascii_digit())
    {
        return id.to_ascii_lowercase();
    }
    let mut rest = name;
    let mut suffix = String::new();
    loop {
        if let Some(r) = rest.strip_prefix("HC ") {
            suffix.push_str("hc");
            rest = r;
        } else if let Some(r) = rest.strip_prefix("SSF ") {
            suffix.push_str("ssf");
            rest = r;
        } else {
            break;
        }
    }
    let mut slug: String = rest
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    slug.push_str(&suffix);
    slug
}

/// What a pasted poe.ninja link points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLink {
    /// URL form (`Name-1234`).
    pub account: String,
    pub league: Option<String>,
    pub character: Option<String>,
}

/// Understands poe.ninja PoE 2 profile links
/// (`/poe2/profile/{account}[/{league}/character/{name}]`) and build-ladder character
/// links (`/poe2/builds/{league}/character/{account}/{name}`), with or without the
/// scheme, query or fragment.
pub fn parse_link(input: &str) -> Option<ParsedLink> {
    let s = input.trim();
    let at = s.find("poe.ninja/")?;
    let path = &s[at + "poe.ninja/".len()..];
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let parts: Vec<String> = path.split('/').filter(|p| !p.is_empty()).map(decode).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    // An optional locale segment (`/ru/poe2/...`, `/pt-br/poe2/...`) is skipped.
    let parts = match parts.as_slice() {
        [loc, rest @ ..] if matches!(loc.len(), 2 | 5) && rest.first() == Some(&"poe2") => rest,
        all => all,
    };
    let account = |a: &str| account_slug(a);
    match parts {
        ["poe2", "profile", acc, league, "character", name, ..] => Some(ParsedLink {
            account: account(acc)?,
            league: Some((*league).to_owned()),
            character: Some((*name).to_owned()),
        }),
        ["poe2", "profile", acc, ..] => Some(ParsedLink {
            account: account(acc)?,
            league: None,
            character: None,
        }),
        ["poe2", "builds", league, "character", acc, name, ..] => Some(ParsedLink {
            account: account(acc)?,
            league: Some((*league).to_owned()),
            character: Some((*name).to_owned()),
        }),
        _ => None,
    }
}

/// A poe.ninja character page as pasted: its address (same path, no query) and the
/// character's name. `None` for anything else, also for a page without a character.
pub fn character_page(input: &str) -> Option<(String, String)> {
    let s = input.trim();
    let character = parse_link(s)?.character?;
    let path = &s[s.find("poe.ninja/")? + "poe.ninja/".len()..];
    let path = path.split(['?', '#']).next()?;
    let odd = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\' | '<' | '>');
    (!path.contains(odd)).then(|| (format!("{NINJA}/{path}"), character))
}

/// Minimal percent-decoding for URL path segments (UTF-8 aware).
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Percent-encodes everything except unreserved characters.
fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_forms() {
        assert_eq!(account_slug("Exile#0001").as_deref(), Some("Exile-0001"));
        assert_eq!(account_slug(" Exile-0001 ").as_deref(), Some("Exile-0001"));
        assert_eq!(account_slug("Some-Name#42").as_deref(), Some("Some-Name-42"));
        assert_eq!(account_slug("NoTag").as_deref(), Some("NoTag"));
        assert_eq!(account_slug(""), None);
        assert_eq!(account_slug("two words"), None);
        assert_eq!(account_display("Some-Name-42"), "Some-Name#42");
        assert_eq!(account_display("NoTag"), "NoTag");
    }

    #[test]
    fn league_slugs() {
        assert_eq!(league_slug("Conquerors of Wraeclast"), "conquerorsofwraeclast");
        assert_eq!(league_slug("HC Conquerors of Wraeclast"), "conquerorsofwraeclasthc");
        assert_eq!(league_slug("SSF Conquerors of Wraeclast"), "conquerorsofwraeclastssf");
        assert_eq!(
            league_slug("HC SSF Conquerors of Wraeclast"),
            "conquerorsofwraeclasthcssf"
        );
        assert_eq!(league_slug("Standard"), "standard");
        assert_eq!(league_slug("Hardcore"), "hardcore");
        assert_eq!(league_slug("Rat Swarm (PL89856)"), "pl89856");
        assert_eq!(league_slug("conquerorsofwraeclast"), "conquerorsofwraeclast");
    }

    #[test]
    fn urls() {
        let r = ProfileRef::new("Exile#0001", "Conquerors of Wraeclast", "SomeChar").unwrap();
        assert_eq!(
            r.page_url(),
            "https://poe.ninja/poe2/profile/Exile-0001/conquerorsofwraeclast/character/SomeChar"
        );
        assert_eq!(r.account_display(), "Exile#0001");
        assert!(ProfileRef::new("Exile#0001", "Standard", " ").is_none());
        assert_eq!(
            account_page_url("Exile#0001").as_deref(),
            Some("https://poe.ninja/poe2/profile/Exile-0001")
        );
    }

    #[test]
    fn links() {
        let l =
            parse_link("https://poe.ninja/poe2/profile/Exile-0001/conquerorsofwraeclast/character/SomeChar").unwrap();
        assert_eq!(l.account, "Exile-0001");
        assert_eq!(l.league.as_deref(), Some("conquerorsofwraeclast"));
        assert_eq!(l.character.as_deref(), Some("SomeChar"));

        let l = parse_link("poe.ninja/poe2/profile/Exile%230001?x=1").unwrap();
        assert_eq!(l.account, "Exile-0001");
        assert_eq!(l.character, None);

        assert!(parse_link("https://poe.ninja/pt-br/poe2/profile/Exile-0001/standard/character/A").is_some());
        let l = parse_link("https://poe.ninja/poe2/builds/standard/character/Exile-0001/Other#tree").unwrap();
        assert_eq!(l.league.as_deref(), Some("standard"));
        assert_eq!(l.character.as_deref(), Some("Other"));

        let l = parse_link("https://poe.ninja/ru/poe2/profile/Exile-0001").unwrap();
        assert_eq!(l.account, "Exile-0001");

        assert_eq!(parse_link("https://poe.ninja/poe2/economy"), None);
        assert_eq!(parse_link("Exile#0001"), None);
    }

    #[test]
    fn character_pages() {
        let (url, name) = character_page("poe.ninja/poe2/builds/wraeclast/character/Some-1234/My%C3%A9?i=2#x").unwrap();
        assert_eq!(
            url,
            "https://poe.ninja/poe2/builds/wraeclast/character/Some-1234/My%C3%A9"
        );
        assert_eq!(name, "Myé");
        assert!(character_page("https://poe.ninja/poe2/profile/Some-1234").is_none());
        assert!(character_page("https://poe.ninja/poe2/builds").is_none());
        assert!(character_page("pobb.in/abc").is_none());
    }
}
