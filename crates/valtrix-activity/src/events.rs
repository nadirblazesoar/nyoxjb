// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! The `Client.txt` messages the dashboard counts.
//!
//! `valtrix_clientlog::parse_line` strips the timestamp and the `[LEVEL Client PID]`
//! header; this module reads the remaining message. Formats (English client; level-ups
//! are recognised in every client language, see `LEVEL_UP`):
//!
//! ```text
//! ***** LOG FILE OPENING *****                         game start (banner line, no header)
//! Generating level 79 area "MapSavanna" with seed 4021337   new area instance (DEBUG)
//! [SCENE] Set Source [Savannah]                         display name of that area (INFO)
//! : DemoExile (Stormweaver) is now level 42             level-up
//! : DemoExile has been slain.                           death
//! : AFK mode is now ON. Autoreply "…"                   AFK on / `: AFK mode is now OFF.`
//! : PartyFriend has joined the area.                    another player (also `has left the area.`)
//! ```
//!
//! All of them were checked against a real PoE 2 log (client 4.x, December 2026).
//! PoE 2 no longer writes PoE 1's `: You have entered <area>.`; the area comes from
//! `Generating level … area "<id>"` and its name from the first `[SCENE] Set Source`
//! after it that is not `(null)` / `(unknown)` (a `Set Source` *before* it names the
//! world-map panel, not the area). The same lines drive the area / level tracking of
//! community tools such as Lailloken UI (<https://github.com/Lailloken/Lailloken-UI>,
//! "client.txt" features: area transitions and character level) and the PoE 1 parsers
//! it grew from (`is now level`, `has been slain`).
//!
//! System messages start with `": "`; chat lines start with a channel prefix or the
//! speaker's name (`#Name: …`, `@From Name: …`, `Name: …`), so a player typing
//! "X is now level 5" in chat can never produce an event here.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event<'a> {
    /// The game started (new `Client.txt` session).
    LogOpened,
    /// A new area instance was generated (`level` = area level).
    AreaGenerated {
        level: u32,
        id: &'a str,
        seed: u64,
    },
    /// Display name of the area being entered.
    Scene(&'a str),
    LevelUp {
        name: &'a str,
        class: &'a str,
        level: u32,
    },
    Slain {
        name: &'a str,
    },
    /// Another player came into or left the area: that name is not the user's character.
    OtherPlayer {
        name: &'a str,
    },
    Afk(bool),
}

/// Recognises one message (the part after the line header).
pub fn parse_event(msg: &str) -> Option<Event<'_>> {
    let msg = msg.trim_end();
    if msg.starts_with("***** LOG FILE OPENING") {
        return Some(Event::LogOpened);
    }
    if let Some(rest) = msg.strip_prefix("Generating level ") {
        let (level, rest) = rest.split_once(" area \"")?;
        let (id, rest) = rest.split_once('"')?;
        let seed = rest
            .trim()
            .strip_prefix("with seed ")
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        if id.is_empty() {
            return None;
        }
        return Some(Event::AreaGenerated {
            level: level.trim().parse().ok()?,
            id,
            seed,
        });
    }
    if let Some(rest) = msg.strip_prefix("[SCENE] Set Source [") {
        let name = rest.strip_suffix(']')?.trim();
        if name.is_empty() || name.starts_with('(') {
            // `(null)` / `(unknown)` while loading.
            return None;
        }
        return Some(Event::Scene(name));
    }
    let sys = msg.strip_prefix(": ")?;
    if let Some(state) = sys.strip_prefix("AFK mode is now ") {
        return match state.get(..3) {
            Some("ON.") => Some(Event::Afk(true)),
            Some("OFF") => Some(Event::Afk(false)),
            _ => None,
        };
    }
    // Russian client: `Режим "отошёл" включён. Авто-ответ "…"` / `Режим "отошёл" выключен.`
    if let Some(state) = sys.strip_prefix("Режим \"отошёл\" ") {
        return if state.starts_with("включён") {
            Some(Event::Afk(true))
        } else if state.starts_with("выключен") {
            Some(Event::Afk(false))
        } else {
            None
        };
    }
    if let Some(name) = SLAIN.iter().find_map(|s| sys.strip_suffix(s)) {
        return valid_name(name).then_some(Event::Slain { name });
    }
    if let Some(name) = OTHER_PLAYER.iter().find_map(|s| sys.strip_suffix(s)) {
        return valid_name(name).then_some(Event::OtherPlayer { name });
    }
    level_up(sys)
}

/// Messages about another player in the area, after the character name (English client;
/// checked against a real log).
const OTHER_PLAYER: [&str; 2] = [" has joined the area.", " has left the area."];

/// The death message after the character name, per client language (only the ones
/// checked against a real log of that client).
const SLAIN: [&str; 2] = [
    " has been slain.", // English
    " был повержен.",   // Russian
];

/// The level-up message in every client language: the text after the class's `)`, around
/// the level (`LOG_LEVEL_UP` in Exiled Exchange 2's `client_strings.js`, one per language).
const LEVEL_UP: [(&str, &str); 10] = [
    (" is now level ", ""),               // English
    (" достигает ", " уровня"),           // Russian
    (" ist jetzt Stufe ", ""),            // German
    (" vient de passer au niveau ", "."), // French
    (" es ahora nivel ", ""),             // Spanish
    (" chegou ao nível ", ""),            // Portuguese
    ("의 레벨이 ", "이(가) 되었습니다"),  // Korean
    ("は現在レベル", "です"),             // Japanese
    (" 現在等級 ", ""),                   // Traditional Chinese
    (" ขึ้นเลเวล ", " แล้ว"),                // Thai
];

/// `Name (Class) <level-up text>`: the class can hold spaces but no parenthesis.
fn level_up(sys: &str) -> Option<Event<'_>> {
    let (name, rest) = sys.split_once(" (")?;
    let (class, tail) = rest.split_once(')')?;
    if !valid_name(name) || class.is_empty() || class.contains('(') {
        return None;
    }
    LEVEL_UP.iter().find_map(|(before, after)| {
        let n = tail.strip_prefix(before)?;
        let n = n.strip_suffix(after).unwrap_or(n).trim_end_matches('.');
        let level = n.parse().ok()?;
        Some(Event::LevelUp { name, class, level })
    })
}

/// Character names have no spaces or colons and are at most 32 characters long.
fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 32 && !name.contains([' ', ':'])
}

/// What kind of place an area is, from its internal id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AreaKind {
    /// Endgame maps (`Map…`, including pinnacle boss maps).
    Map,
    /// Campaign and interlude zones (`G1_4`, `P2_3`, …).
    Campaign,
    /// Towns and hideouts (`G4_town`, `G_Endgame_Town`, `Hideout…`).
    Town,
    /// Everything else: trials, Abyss depths, league encounters.
    Other,
}

impl AreaKind {
    pub const ALL: [Self; 4] = [Self::Map, Self::Campaign, Self::Town, Self::Other];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// Classifies an area id (ids seen in real logs: `MapSavanna`, `MapUberBoss_Ritual`,
/// `G3_6_2`, `P1_Town`, `G_Endgame_Town`, `HideoutShoreline`, `Abyss_Depths1`,
/// `Sanctum_1_Foyer_1`).
pub fn classify(id: &str) -> AreaKind {
    let lower = id.to_ascii_lowercase();
    if lower.starts_with("hideout") || lower.contains("town") {
        return AreaKind::Town;
    }
    if lower.starts_with("map") {
        return AreaKind::Map;
    }
    // Acts `G<n>_…`, interludes `P<n>_…`.
    let b = id.as_bytes();
    if b.len() > 2 && matches!(b[0], b'G' | b'P') {
        let digits = b[1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && b.get(1 + digits) == Some(&b'_') {
            return AreaKind::Campaign;
        }
    }
    AreaKind::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_every_event() {
        assert_eq!(parse_event("***** LOG FILE OPENING *****"), Some(Event::LogOpened));
        assert_eq!(
            parse_event("Generating level 79 area \"MapSavanna\" with seed 4021337"),
            Some(Event::AreaGenerated {
                level: 79,
                id: "MapSavanna",
                seed: 4021337
            })
        );
        assert_eq!(
            parse_event("[SCENE] Set Source [Sun Temple]"),
            Some(Event::Scene("Sun Temple"))
        );
        // Real logs have names with a trailing space inside the brackets.
        assert_eq!(
            parse_event("[SCENE] Set Source [Sel Khari Sanctuary ]"),
            Some(Event::Scene("Sel Khari Sanctuary"))
        );
        assert_eq!(parse_event("[SCENE] Set Source [(null)]"), None);
        assert_eq!(parse_event("[SCENE] Set Source [(unknown)]"), None);
        assert_eq!(
            parse_event(": DemoExile (Acolyte of Chayula) is now level 62"),
            Some(Event::LevelUp {
                name: "DemoExile",
                class: "Acolyte of Chayula",
                level: 62
            })
        );
        assert_eq!(
            parse_event(": Demo_Exile has been slain."),
            Some(Event::Slain { name: "Demo_Exile" })
        );
        assert_eq!(
            parse_event(": AFK mode is now ON. Autoreply \"This player is AFK.\""),
            Some(Event::Afk(true))
        );
        assert_eq!(parse_event(": AFK mode is now OFF."), Some(Event::Afk(false)));
        for msg in [": PartyFriend has joined the area.", ": PartyFriend has left the area."] {
            assert_eq!(parse_event(msg), Some(Event::OtherPlayer { name: "PartyFriend" }));
        }
    }

    #[test]
    fn level_ups_in_every_client_language() {
        for (msg, class) in [
            (": DemoExile (Чародейка) достигает 42 уровня", "Чародейка"),
            (": DemoExile (Hexe) ist jetzt Stufe 42", "Hexe"),
            (": DemoExile (Sorcière) vient de passer au niveau 42.", "Sorcière"),
            (": DemoExile (Bruja) es ahora nivel 42", "Bruja"),
            (": DemoExile (Bruxa) chegou ao nível 42", "Bruxa"),
            (": DemoExile (위치)의 레벨이 42이(가) 되었습니다", "위치"),
            (": DemoExile (ウィッチ)は現在レベル42です", "ウィッチ"),
            (": DemoExile (女巫) 現在等級 42", "女巫"),
            (": DemoExile (แม่มด) ขึ้นเลเวล 42 แล้ว", "แม่มด"),
            (": DemoExile (Acolyte of Chayula) is now level 42", "Acolyte of Chayula"),
        ] {
            assert_eq!(
                parse_event(msg),
                Some(Event::LevelUp {
                    name: "DemoExile",
                    class,
                    level: 42
                }),
                "{msg}"
            );
        }
        assert_eq!(
            parse_event(": DemoExile был повержен."),
            Some(Event::Slain { name: "DemoExile" })
        );
        assert_eq!(
            parse_event(": Режим \"отошёл\" включён. Авто-ответ \"Игрок отошёл.\""),
            Some(Event::Afk(true))
        );
        assert_eq!(parse_event(": Режим \"отошёл\" выключен."), Some(Event::Afk(false)));
        assert_eq!(parse_event(": два слова был повержен."), None);
        // Chat with the same words is not a system message.
        assert_eq!(parse_event("Кто-то: DemoExile (Ведьма) достигает 42 уровня"), None);
        assert_eq!(parse_event(": DemoExile (Ведьма) достигает много уровня"), None);
    }

    #[test]
    fn ignores_chat_and_noise() {
        for msg in [
            "Someone: DemoExile (Monk) is now level 90",
            "@From Buyer: x has been slain.",
            "#Global: : AFK mode is now ON.",
            ": two words has been slain.",
            ": 7 Items identified",
            ": Trade accepted.",
            "[SHADER] Delay: OFF",
            "Generating level x area \"MapX\" with seed 1",
            "Generating level 5 area \"\" with seed 1",
            "",
        ] {
            assert_eq!(parse_event(msg), None, "{msg}");
        }
    }

    #[test]
    fn classifies_area_ids() {
        use AreaKind::*;
        for (id, kind) in [
            ("MapSavanna", Map),
            ("MapUberBoss_Ritual", Map),
            ("G1_town", Town),
            ("P2_Town", Town),
            ("G_Endgame_Town", Town),
            ("HideoutShoreline", Town),
            ("G3_6_2", Campaign),
            ("P1_4", Campaign),
            ("G10_1", Campaign),
            ("Abyss_Depths1", Other),
            ("Sanctum_1_Foyer_1", Other),
            ("IncursionTemple", Other),
            ("G", Other),
        ] {
            assert_eq!(classify(id), kind, "{id}");
        }
    }
}
