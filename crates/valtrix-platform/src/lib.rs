// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Windows integration. The only crate in the workspace that calls WinAPI.
//!
//! Account safety rules (GGG third-party policy) are enforced here:
//! * one hotkey press → at most one copy key combination sent to the game;
//! * keys are only sent when the Path of Exile 2 window is in the foreground;
//! * the clipboard is read once per press; it is never monitored in the background.
//!
//! `screen` takes one picture of the game window per press of its own hotkey (off by
//! default) and reads the text on it; the picture is never saved or sent.
//!
//! `browser` reads one field of a web page the user opened from the app; it never
//! touches the game.

pub mod autostart;
pub mod browser;
pub mod capture;
pub mod hotkey;
pub mod instance;
pub mod screen;
pub mod window;

/// Window title of the game client (same default EE2 uses).
pub const GAME_WINDOW_TITLE: &str = "Path of Exile 2";
