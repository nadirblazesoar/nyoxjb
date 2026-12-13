//! Small local history of price checks for the dashboard (the price checker itself
//! only keeps the last 30 in memory). One line per check in a tab-separated file:
//! `local time<TAB>estimate in exalted (or empty)<TAB>rarity<TAB>item name`.
//! Only what the overlay already showed is stored; nothing leaves the PC.

use std::path::PathBuf;
use std::time::SystemTime;

use valtrix_activity::LogTime;
use valtrix_poe_data::Rarity;

use crate::shared::HistoryEntry;

/// Checks kept on disk (older ones are dropped).
const KEEP: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Local wall-clock time (same scale as the game log).
    pub time: LogTime,
    pub estimate_ex: Option<f64>,
    pub rarity: Option<Rarity>,
    pub name: String,
}

pub struct ChecksLog {
    path: Option<PathBuf>,
    pub checks: Vec<Check>,
    /// Newest history entry already recorded.
    seen: Option<SystemTime>,
}

impl ChecksLog {
    pub fn load(path: PathBuf) -> Self {
        let checks = std::fs::read_to_string(&path)
            .map(|t| t.lines().filter_map(parse).collect())
            .unwrap_or_default();
        Self {
            path: Some(path),
            checks,
            seen: Some(SystemTime::now()),
        }
    }

    /// Forgets every recorded check (memory and file). Checks already in the price
    /// checker's session history are not recorded again.
    pub fn clear(&mut self) {
        self.checks.clear();
        if self.path.is_some() {
            self.seen = Some(SystemTime::now());
        }
        if let Some(path) = &self.path
            && let Err(e) = std::fs::remove_file(path)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("removing {}: {e}", path.display());
        }
    }

    /// In-memory only (screenshots).
    pub fn fixed(checks: Vec<Check>) -> Self {
        Self {
            path: None,
            checks,
            seen: None,
        }
    }

    /// Records checks that finished since the last call (newest first in `history`).
    pub fn record(&mut self, history: &[HistoryEntry]) {
        let Some(newest) = history.first().map(|h| h.time) else {
            return;
        };
        if self.path.is_none() || self.seen.is_some_and(|s| newest <= s) {
            return;
        }
        let since = self.seen;
        self.seen = Some(newest);
        let now = LogTime::now_local();
        let fresh: Vec<Check> = history
            .iter()
            .filter(|h| since.is_none_or(|s| h.time > s))
            .rev()
            .map(|h| Check {
                time: LogTime(
                    now.0
                        - SystemTime::now()
                            .duration_since(h.time)
                            .map_or(0, |d| d.as_secs() as i64),
                ),
                estimate_ex: h.estimate_ex,
                rarity: h.rarity.clone(),
                name: h.name.clone(),
            })
            .collect();
        if fresh.is_empty() {
            return;
        }
        self.checks.extend(fresh);
        let drop = self.checks.len().saturating_sub(KEEP);
        self.checks.drain(..drop);
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let text: String = self.checks.iter().map(|c| line(c) + "\n").collect();
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("tsv.tmp");
            std::fs::write(&tmp, text)?;
            std::fs::rename(&tmp, path)
        };
        if let Err(e) = write() {
            tracing::warn!("saving price-check history: {e}");
        }
    }
}

fn rarity_code(r: Option<&Rarity>) -> &'static str {
    match r {
        Some(Rarity::Normal) => "normal",
        Some(Rarity::Magic) => "magic",
        Some(Rarity::Rare) => "rare",
        Some(Rarity::Unique) => "unique",
        Some(Rarity::Gem) => "gem",
        Some(Rarity::Currency) => "currency",
        _ => "",
    }
}

fn line(c: &Check) -> String {
    let est = c.estimate_ex.map(|v| format!("{v:.3}")).unwrap_or_default();
    let name = c.name.replace(['\t', '\n', '\r'], " ");
    format!("{}\t{est}\t{}\t{name}", c.time, rarity_code(c.rarity.as_ref()))
}

fn parse(line: &str) -> Option<Check> {
    let mut f = line.splitn(4, '\t');
    let time = LogTime::parse(f.next()?)?;
    let estimate_ex = f.next()?.parse().ok();
    let rarity = match f.next()? {
        "normal" => Some(Rarity::Normal),
        "magic" => Some(Rarity::Magic),
        "rare" => Some(Rarity::Rare),
        "unique" => Some(Rarity::Unique),
        "gem" => Some(Rarity::Gem),
        "currency" => Some(Rarity::Currency),
        _ => None,
    };
    Some(Check {
        time,
        estimate_ex,
        rarity,
        name: f.next()?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_round_trip() {
        let c = Check {
            time: LogTime::parse("2026/12/17 21:04:05").unwrap(),
            estimate_ex: Some(312.5),
            rarity: Some(Rarity::Unique),
            name: "Demo\tRing".into(),
        };
        let back = parse(&line(&c)).unwrap();
        assert_eq!(back.time, c.time);
        assert_eq!(back.estimate_ex, Some(312.5));
        assert_eq!(back.rarity, Some(Rarity::Unique));
        assert_eq!(back.name, "Demo Ring");
        let none = Check {
            estimate_ex: None,
            rarity: None,
            ..c
        };
        let back = parse(&line(&none)).unwrap();
        assert_eq!((back.estimate_ex, back.rarity), (None, None));
        assert!(parse("garbage").is_none());
    }
}
