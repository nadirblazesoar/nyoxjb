// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Economy overview for the hub's "Economy" module.
//!
//! Prices are poe.ninja's public PoE 2 exchange overviews (no login, not GGG). poe.ninja
//! asks desktop apps to go through their own backend instead of calling it from every
//! user's machine, so the app reads the project's hourly mirror on GitHub Pages
//! ([`MIRROR`], built by `tools/ninja_mirror.py` in GitHub Actions) and only falls
//! back to poe.ninja itself while the mirror is unavailable. One request per category,
//! cached on disk for [`FRESH_FOR`]. Item icons come from poe.ninja's image CDN and are
//! cached on disk too. Nothing here talks to the game or to pathofexile.com.

mod category;
mod model;
mod service;

pub use category::Category;
pub use model::{EconItem, Overview, ParseError, parse_overview};
pub use service::{CategoryState, EconomyService, IconImage};

use std::time::Duration;

/// How long a fetched category counts as fresh (poe.ninja updates about hourly).
pub const FRESH_FOR: Duration = Duration::from_secs(15 * 60);

/// Minimum time between two requests for the same category (manual refresh included).
pub const MIN_REFETCH: Duration = Duration::from_secs(60);

/// Base URL of the data mirror (`<MIRROR>/<league-slug>/<Type>.json`). Override with the
/// `VALTRIX_NINJA_MIRROR` environment variable (`off` = always ask poe.ninja directly).
pub const MIRROR: &str = "https://dvxzr.github.io/poe2-valtrix/ninja";

/// File-name form of a league id, shared with `tools/ninja_mirror.py`:
/// `"HC Conquerors of Wraeclast"` → `"hc-conquerors-of-wraeclast"`.
pub fn league_slug(league: &str) -> String {
    let mut out = String::new();
    for c in league.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn league_slug_matches_the_mirror_script() {
        assert_eq!(
            super::league_slug("HC Conquerors of Wraeclast"),
            "hc-conquerors-of-wraeclast"
        );
        assert_eq!(super::league_slug("  Standard "), "standard");
        assert_eq!(super::league_slug("Early Access"), "early-access");
    }
}
