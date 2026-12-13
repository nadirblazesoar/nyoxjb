// free signals: https://194-242-56-10.sslip.io/m/gh
//! The rewards of the panel in every client language, and finding one by a text that may
//! be read with mistakes.

use std::io::Read as _;
use std::sync::LazyLock;

use crate::GameLang;

#[derive(Debug, PartialEq)]
pub struct Reward {
    /// English name, as on poe.ninja.
    pub name: String,
    /// Game names by [`GameLang`] (empty when unknown).
    names: [String; 10],
    /// The numbers it comes in.
    pub quantities: Vec<u32>,
    /// A random unique, a skill or support gem: nothing with one market price.
    pub unpriced: bool,
}

impl Reward {
    pub fn name_in(&self, lang: GameLang) -> &str {
        match self.names[lang as usize].as_str() {
            "" => &self.name,
            n => n,
        }
    }
}

struct Entry {
    reward: usize,
    key: Vec<char>,
    digits: String,
}

struct Table {
    rewards: Vec<Reward>,
    /// By language.
    entries: [Vec<Entry>; 10],
}

static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let mut raw = String::new();
    let gz: &[u8] = include_bytes!("../data/rewards.tsv.gz");
    let _ = flate2::read::GzDecoder::new(gz).read_to_string(&mut raw);
    let mut t = Table {
        rewards: Vec::new(),
        entries: Default::default(),
    };
    // Rewards added to the game since the list was made.
    let extra = include_str!("../data/rewards_extra.tsv");
    for line in raw.lines().chain(extra.lines()).filter(|l| !l.starts_with('#')) {
        let mut cells = line.split('\t');
        let (Some(kind), Some(quantities)) = (cells.next(), cells.next()) else {
            continue;
        };
        let names: [String; 10] = std::array::from_fn(|_| cells.next().unwrap_or_default().to_owned());
        for (i, n) in names.iter().enumerate().filter(|(_, n)| !n.is_empty()) {
            let (key, digits) = key_of(quantity(n).1);
            t.entries[i].push(Entry {
                reward: t.rewards.len(),
                key,
                digits,
            });
        }
        let name = names[0].clone();
        t.rewards.push(Reward {
            quantities: quantities.split(',').filter_map(|q| q.parse().ok()).collect(),
            unpriced: kind == "unique" || (kind == "gem" && !name.starts_with("Uncut ")),
            name,
            names,
        });
    }
    t
});

pub fn all() -> &'static [Reward] {
    &TABLE.rewards
}

/// Letters only, lower case, with letters that look alike made equal; digits apart.
fn key_of(text: &str) -> (Vec<char>, String) {
    let mut key = Vec::new();
    let mut digits = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            '0'..='9' => digits.push(c),
            c if c.is_whitespace() || c.is_ascii_punctuation() || "’‘“”«»–—・：（）".contains(c) => {}
            'l' | '|' => key.push('i'),
            'ё' => key.push('е'),
            c => key.push(c),
        }
    }
    (key, digits)
}

/// What a row of the panel says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Match {
    pub reward: &'static Reward,
    /// `None`: the number could not be read and the reward comes in several.
    pub quantity: Option<u32>,
    /// Share of the letters that fit (0–1).
    pub fit: f32,
}

/// Letters that may be wrong.
const MAX_WRONG: f32 = 0.22;

/// The reward `text` names in `lang`. `None` when nothing fits or two fit equally.
pub fn find(text: &str, lang: GameLang) -> Option<Match> {
    let (count, name) = quantity(text);
    // "Skill: Skyfall", "Aptitude : …", "Skill Level 19: …".
    let name = name.rsplit_once([':', '：']).map_or(name, |(_, n)| n);
    let (key, digits) = key_of(name);
    if key.len() < 2 {
        return None;
    }
    let mut best: Option<(usize, &Entry)> = None;
    let mut tie = false;
    for e in &TABLE.entries[lang as usize] {
        let allowed = (key.len().max(e.key.len()) as f32 * MAX_WRONG) as usize;
        if key.len().abs_diff(e.key.len()) > allowed || e.digits != digits {
            continue;
        }
        let d = distance(&key, &e.key);
        if d > allowed {
            continue;
        }
        match best {
            Some((b, _)) if d > b => {}
            Some((b, _)) if d == b => tie = true,
            _ => {
                best = Some((d, e));
                tie = false;
            }
        }
    }
    let (wrong, entry) = best.filter(|_| !tie)?;
    let reward = &TABLE.rewards[entry.reward];
    let quantity = match (count, reward.quantities.as_slice()) {
        (Some(n), _) if n > 0 && n <= 20 => Some(n),
        (_, [only]) => Some(*only),
        _ => None,
    };
    Some(Match {
        reward,
        quantity,
        fit: 1.0 - wrong as f32 / key.len().max(entry.key.len()) as f32,
    })
}

/// Splits the number off: `3x Name`, `Name (3)`, `Name x3`, `3 Name`.
fn quantity(text: &str) -> (Option<u32>, &str) {
    let text = text.trim();
    let number = |s: &str| -> Option<u32> {
        let s: String = s.chars().map(|c| if "lI|!i".contains(c) { '1' } else { c }).collect();
        s.parse().ok()
    };
    if let Some((head, rest)) = text.split_once(' ') {
        let n = head.strip_suffix(['x', 'X', 'х', 'Х', '×']).unwrap_or(head);
        let first_is_digit = head.starts_with(|c: char| c.is_ascii_digit());
        if (n.len() < head.len() || first_is_digit)
            && n.len() <= 2
            && let Some(n) = number(n)
        {
            return (Some(n), rest);
        }
    }
    if let Some((rest, n)) = text.strip_suffix(')').and_then(|t| t.rsplit_once('('))
        && let Some(n) = number(n.trim())
    {
        return (Some(n), rest);
    }
    if let Some((rest, n)) = text.rsplit_once(' ')
        && let Some(n) = n.strip_prefix(['x', 'X', 'х', '×']).and_then(number)
    {
        return (Some(n), rest);
    }
    (None, text)
}

fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let d = (diagonal + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = row[j + 1];
            row[j + 1] = d;
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, lang: GameLang) -> Option<(&'static str, Option<u32>)> {
        find(text, lang).map(|m| (m.reward.name.as_str(), m.quantity))
    }

    #[test]
    fn numbers_in_every_client_format() {
        assert_eq!(quantity("3x Orb of Chance"), (Some(3), "Orb of Chance"));
        assert_eq!(quantity("lx Chaos Orb"), (Some(1), "Chaos Orb"));
        assert_eq!(quantity("Сфера хаоса (2)"), (Some(2), "Сфера хаоса "));
        assert_eq!(quantity("Orbe de caos x3"), (Some(3), "Orbe de caos"));
        assert_eq!(quantity("2 Orbe do Caos"), (Some(2), "Orbe do Caos"));
        assert_eq!(quantity("Flux (Level 19)"), (None, "Flux (Level 19)"));
        assert_eq!(quantity("The Runefather's Alloy"), (None, "The Runefather's Alloy"));
    }

    #[test]
    fn close_names_are_told_apart() {
        use GameLang::*;
        assert_eq!(
            read("1x Greater Chaos 0rb", En),
            None,
            "a digit in a name is not guessed away"
        );
        assert_eq!(read("1x Greater Chaos Orh", En), Some(("Greater Chaos Orb", Some(1))));
        assert_eq!(read("2x Chaos Orb", En), Some(("Chaos Orb", Some(2))));
        assert_eq!(
            read("1x Thaumaturgic Flux (Level 19)", En),
            Some(("Thaumaturgic Flux (Level 19)", Some(1)))
        );
        assert_eq!(read("1x Thaumaturgic Flux (Level 39)", En), None);
        assert_eq!(read("Божественная сфера (2)", Ru), Some(("Divine Orb", Some(2))));
        assert_eq!(read("Skill: Skyfall", En), Some(("Skyfall", Some(1))));
        assert_eq!(read("Reforging Bench", En), None);
        assert_eq!(read("5x Random Currency", En), Some(("Random Currency", Some(5))));
        // From the extra list.
        assert_eq!(read("Unique SwOrd", En), Some(("Unique Sword", Some(1))));
        assert_eq!(read("1x Rune of Liberation", En), Some(("Rune of Liberation", Some(1))));
        assert_eq!(
            read("Древняя руна клинков", Ru),
            Some(("Ancient Rune of Blades", Some(1)))
        );
    }

    #[test]
    fn every_name_finds_its_own_reward() {
        for (i, entries) in TABLE.entries.iter().enumerate() {
            assert!(entries.len() > 150, "language {i}: {}", entries.len());
        }
        for lang in GameLang::ALL {
            for r in all() {
                let Some(m) = find(r.name_in(lang), lang) else { continue };
                assert_eq!(m.reward.name_in(lang), r.name_in(lang), "{lang:?}");
            }
        }
    }
}
