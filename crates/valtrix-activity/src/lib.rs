// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Play activity read from Path of Exile 2's `Client.txt`, for the dashboard.
//!
//! Built on `valtrix-clientlog` (path detection, incremental tailing, line splitting);
//! this crate only adds the meaning of the lines:
//!
//! - [`events`]: the messages that matter (area generated / named, level-up, death,
//!   AFK, game start) and the kind of an area (map, campaign, town, other);
//! - [`stats`]: play time per day and per kind of area, sessions, maps, level-ups and
//!   deaths per character, recent areas, the current area;
//! - [`watch`]: a background reader with a small on-disk cache;
//! - [`demo`]: synthetic data for screenshots.
//!
//! Reading the log is opt-in (off by default); the file is only ever read.

pub mod demo;
pub mod events;
pub mod stats;
pub mod watch;

pub use events::{AreaKind, Event, classify, parse_event};
pub use stats::{Activity, Character, DayStats, MapStat, Session, Visit};
pub use valtrix_clientlog::LogTime;
pub use watch::{Snapshot, Status, Watcher};
