// free signals: https://194-242-56-10.sslip.io/m/gh
//! Build module: shows a Path of Exile 2 build.
//!
//! The main source is a Path of Building (PoE 2) code — exported from Path of
//! Building or copied from a poe.ninja character page — or a `pobb.in` /
//! `pastebin.com` link to one ([`pob`]). Codes are decoded locally; a link is
//! downloaded once, only when the user pastes it. Character JSON from poe.ninja that
//! the user pastes is understood as well ([`parse_character`]).
//!
//! The app never calls poe.ninja's character / build / profile endpoints: they are
//! internal to poe.ninja and not for third-party use. [`profile`] only builds links
//! to normal poe.ninja pages, which the user opens in the browser.

pub mod compare;
pub mod damage;
pub mod data;
pub mod game_text;
pub mod library;
pub mod local;
mod model;
pub mod pob;
pub mod profile;
mod service;
pub mod sources;

pub use local::LocalBuild;
pub use model::{
    Attribute, Character, EngineCalc, Gem, Item, Keystone, MainSkillCalc, ModKind, ParseError, QuestReward, Rarity,
    SkillDps, SkillFacts, SkillGroup, Stats, TreeSpec, WeaponSets, parse_character, strip_markup,
};
pub use pob::{Input, PobError, PobLink};
pub use profile::{ParsedLink, ProfileRef};
pub use service::{BuildService, BuildState, ImportError, LocalList, Mine, Resolved, Source, parse_text};
