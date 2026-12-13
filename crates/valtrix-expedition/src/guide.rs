// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Island rumours of the Expedition waters: which island a line means and what players
//! say about it.
//!
//! Names are the game's (`data/rumours.tsv`, read from poe2db.tw; game texts (c) Grinding
//! Gear Games). The ratings are opinions from community guides for 0.5 and 0.5.5; there
//! was no list for 1.0 when this was written (December 2026).

use std::sync::LazyLock;

use crate::GameLang;

/// What the guides say about an island.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Go first.
    Best,
    Good,
    /// For one purpose only (gold, levels, a boss).
    Special,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Island {
    Moor,
    Jade,
    Frigid,
    Stagnant,
    Temple,
    Craggy,
    Scorched,
    Obscure,
    Ruins,
    Castaway,
    Lush,
    Paradise,
    Prairie,
    Shoals,
    Atoll,
    Zen,
    Gully,
    Lake,
    Jungle,
    Cliffside,
}

pub struct Rumour {
    pub island: Island,
    pub verdict: Verdict,
    rumours: [&'static str; 6],
    islands: [&'static str; 6],
}

impl Rumour {
    /// The line the game shows.
    pub fn text(&self, lang: GameLang) -> &'static str {
        self.rumours[column(lang)]
    }

    /// The island's name on the map.
    pub fn name(&self, lang: GameLang) -> &'static str {
        self.islands[column(lang)]
    }
}

fn column(lang: GameLang) -> usize {
    (lang as usize).min(6) % 6
}

/// Island, English name, rating: best first.
const ORDER: [(Island, &str, Verdict); 20] = [
    (Island::Moor, "Moor of Fallen Skies", Verdict::Best),
    (Island::Jade, "The Jade Isles", Verdict::Best),
    (Island::Frigid, "Frigid Bluffs", Verdict::Best),
    (Island::Stagnant, "Stagnant Basin", Verdict::Best),
    (Island::Temple, "Secluded Temple", Verdict::Best),
    (Island::Craggy, "Craggy Peninsula", Verdict::Good),
    (Island::Scorched, "Scorched Cay", Verdict::Good),
    (Island::Obscure, "Obscure Island", Verdict::Special),
    (Island::Ruins, "Exhumed Ruins", Verdict::Special),
    (Island::Castaway, "Castaway", Verdict::Special),
    (Island::Lush, "Lush Isle", Verdict::Special),
    (Island::Paradise, "Untainted Paradise", Verdict::Special),
    (Island::Prairie, "Grazed Prairie", Verdict::Special),
    (Island::Shoals, "Bleached Shoals", Verdict::Skip),
    (Island::Atoll, "Barren Atoll", Verdict::Skip),
    (Island::Zen, "Moment of Zen", Verdict::Skip),
    (Island::Gully, "Sloughed Gully", Verdict::Skip),
    (Island::Lake, "The Fractured Lake", Verdict::Skip),
    (Island::Jungle, "Sprawling Jungle", Verdict::Skip),
    (Island::Cliffside, "Mournful Cliffside", Verdict::Skip),
];

/// All rumours, the best islands first.
pub fn rumours() -> &'static [Rumour] {
    static ALL: LazyLock<Vec<Rumour>> = LazyLock::new(|| {
        let rows: Vec<Vec<&'static str>> = include_str!("../data/rumours.tsv")
            .lines()
            .map(|l| l.split('\t').collect())
            .filter(|r: &Vec<_>| r.len() == 12)
            .collect();
        ORDER
            .iter()
            .filter_map(|&(island, en, verdict)| {
                let r = rows.iter().find(|r| r[6] == en)?;
                Some(Rumour {
                    island,
                    verdict,
                    rumours: std::array::from_fn(|i| r[i]),
                    islands: std::array::from_fn(|i| r[6 + i]),
                })
            })
            .collect()
    });
    &ALL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_island_has_its_rumour() {
        let all = rumours();
        assert_eq!(all.len(), 20);
        let find = |name: &str| all.iter().find(|r| r.name(GameLang::En) == name).unwrap();
        assert_eq!(find("Moor of Fallen Skies").text(GameLang::En), "Fallen stars...");
        assert_eq!(find("Scorched Cay").text(GameLang::Ru), "Сульфит!");
        // Interface languages without game texts show English.
        assert_eq!(find("Lush Isle").name(GameLang::Th), "Lush Isle");
    }
}
