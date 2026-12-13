// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! PoE 2 item model and clipboard item text parser.
//!
//! The parser is intentionally tolerant: it never invents values. Anything it cannot
//! recognise is kept (as unknown mods or description lines) and reported through
//! [`ParseWarning`]s so the UI can show the user that recognition was partial.

pub mod client_lang;
pub mod item;
pub mod item_names;
pub mod item_stats;
pub mod l10n;
pub mod modline;
pub mod parser;
pub mod trade_data;

pub use item::*;
pub use parser::{ParseError, ParseResult, ParseWarning, parse_item};
