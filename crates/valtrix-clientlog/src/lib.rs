// free signals: https://194-242-56-10.sslip.io/m/gh
//! Read-only access to Path of Exile 2's text log, `Client.txt`.
//!
//! This crate is the one place in Valtrix that knows where the log lives and how to
//! read it; feature crates (the dashboard's play statistics) build their
//! own parsing on top of it:
//!
//! - [`detect`]: finds `…\Path of Exile 2\logs\Client.txt` (Steam libraries from
//!   `libraryfolders.vdf`, the standalone client's default folder);
//! - [`tail`]: incremental reader that remembers its byte offset, survives truncation
//!   and rotation, and reads in bounded chunks (a multi-hundred-MB log is never held
//!   in memory);
//! - [`line`]: splits a log line into its timestamp and the raw message;
//! - [`time`]: the log's local wall-clock time as plain seconds.
//!
//! The game file is only ever opened for reading (shared, never locked or written).
//! Reading it is opt-in in the app (`config.general.client_log`, off by default).

pub mod detect;
pub mod line;
pub mod tail;
pub mod time;

pub use detect::{candidates, detect};
pub use line::{LogLine, parse_line};
pub use tail::{Poll, TailState, Tailer};
pub use time::LogTime;
