// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! PoE 2 crafting: the bundled item bases and modifier pools (`data`), the currency
//! and omen rules (`rules`), the item model (`item`), eligible pools and equal-weight
//! odds (`pool`), currency application (`craft`), a seeded simulator with undo / redo
//! (`sim`), the item's damage and defences (`stats`), wanted modifiers and likely
//! outcomes (`plan`), what to do next for the wanted modifiers (`advice`), import of
//! in-game item text (`import`) and reading a finished item's tiers (`inspect`).
//!
//! Pure logic: no I/O at run time. The data is generated offline by
//! `tools/craft_data.py` from the RePoE fork export and Path of Building (PoE 2), plus
//! the hand-written `tools/craft_rules.json`.
//!
//! Modifier spawn weights are not public (the game client only has 0/1 eligibility
//! flags), so every probability here assumes **equal weights** among the eligible
//! modifiers. Callers must present odds as estimates.

pub mod advice;
pub mod craft;
pub mod data;
pub mod import;
pub mod inspect;
pub mod item;
pub mod plan;
pub mod pool;
pub mod rng;
pub mod rules;
pub mod sim;
pub mod stats;

pub use craft::{Action, Blocked, Event, Outcome, Preview};
pub use data::{Base, CraftData, Essence, ModDef, ModIdx, ModKind, data};
pub use item::{CraftItem, Rarity, RolledMod, Side};
pub use plan::Goal;
pub use rules::{CurrencyDef, CurrencyKind, OmenDef, OmenEffect, Rules, rules};
pub use sim::Simulator;
pub use stats::{ItemStats, Metric};
