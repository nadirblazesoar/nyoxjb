// free signals: https://194-242-56-10.sslip.io/m/gh
//! Global hotkeys via `RegisterHotKey` (global-hotkey crate).
//!
//! The manager must be created on the thread that runs the Win32 message loop
//! (eframe's main thread, inside the app creator).

use std::str::FromStr;

use global_hotkey::hotkey::{Code, HotKey};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

#[derive(Debug, thiserror::Error)]
pub enum HotkeyError {
    #[error("invalid hotkey \"{0}\"")]
    Invalid(String),
    #[error("hotkey \"{0}\" is reserved by the game")]
    Reserved(String),
    #[error("cannot register hotkey (already used by another program?): {0}")]
    Register(String),
    #[error("cannot create hotkey manager: {0}")]
    Manager(String),
}

/// Combinations the game itself needs; registering them would break the game.
const RESERVED: &[&str] = &[
    "Ctrl+C",
    "Ctrl+V",
    "Ctrl+A",
    "Ctrl+F",
    "Ctrl+Enter",
    "Ctrl+Alt+C",
    "Enter",
    "Escape",
];

pub fn parse_hotkey(spec: &str) -> Result<HotKey, HotkeyError> {
    let normalized = spec.trim();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(normalized)) {
        return Err(HotkeyError::Reserved(normalized.to_owned()));
    }
    // The key is the last part. The settings page records egui's key names; some of
    // them are called differently here (or are the shifted symbol of a key).
    let (mods, key) = normalized.rsplit_once('+').unwrap_or(("", normalized));
    let key = match key.trim() {
        "Equals" | "Plus" => "Equal",
        "OpenBracket" | "OpenCurlyBracket" => "BracketLeft",
        "CloseBracket" | "CloseCurlyBracket" => "BracketRight",
        "Backtick" => "Backquote",
        "Colon" => "Semicolon",
        "Pipe" => "Backslash",
        "Questionmark" => "Slash",
        "Exclamationmark" => "1",
        k => k,
    };
    let name = if mods.is_empty() {
        key.to_owned()
    } else {
        format!("{mods}+{key}")
    };
    HotKey::from_str(&name).map_err(|_| HotkeyError::Invalid(normalized.to_owned()))
}

pub struct HotkeyService {
    manager: GlobalHotKeyManager,
    price_check: Option<HotKey>,
    expedition: Option<HotKey>,
    craft: Option<HotKey>,
    escape: Option<HotKey>,
}

impl HotkeyService {
    pub fn new() -> Result<Self, HotkeyError> {
        let manager = GlobalHotKeyManager::new().map_err(|e| HotkeyError::Manager(e.to_string()))?;
        Ok(Self {
            manager,
            price_check: None,
            expedition: None,
            craft: None,
            escape: None,
        })
    }

    /// Registers (or re-registers) the price check hotkey and returns its id.
    pub fn set_price_check(&mut self, spec: &str) -> Result<u32, HotkeyError> {
        let hotkey = parse_hotkey(spec)?;
        if let Some(old) = self.price_check.take() {
            let _ = self.manager.unregister(old);
        }
        self.manager
            .register(hotkey)
            .map_err(|e| HotkeyError::Register(e.to_string()))?;
        self.price_check = Some(hotkey);
        Ok(hotkey.id())
    }

    /// Gives the price check combination back.
    pub fn clear_price_check(&mut self) {
        if let Some(old) = self.price_check.take() {
            let _ = self.manager.unregister(old);
        }
    }

    pub fn price_check_id(&self) -> Option<u32> {
        self.price_check.map(|h| h.id())
    }

    /// Registers the Expedition reward hotkey; `None` gives the combination back.
    pub fn set_expedition(&mut self, spec: Option<&str>) -> Result<(), HotkeyError> {
        let hotkey = spec.map(parse_hotkey).transpose()?;
        if let Some(old) = self.expedition.take() {
            let _ = self.manager.unregister(old);
        }
        if let Some(hotkey) = hotkey {
            self.manager
                .register(hotkey)
                .map_err(|e| HotkeyError::Register(e.to_string()))?;
            self.expedition = Some(hotkey);
        }
        Ok(())
    }

    pub fn expedition_id(&self) -> Option<u32> {
        self.expedition.map(|h| h.id())
    }

    /// Registers the crafting assistant hotkey; `None` gives the combination back.
    pub fn set_craft(&mut self, spec: Option<&str>) -> Result<(), HotkeyError> {
        let hotkey = spec.map(parse_hotkey).transpose()?;
        if let Some(old) = self.craft.take() {
            let _ = self.manager.unregister(old);
        }
        if let Some(hotkey) = hotkey {
            self.manager
                .register(hotkey)
                .map_err(|e| HotkeyError::Register(e.to_string()))?;
            self.craft = Some(hotkey);
        }
        Ok(())
    }

    pub fn craft_id(&self) -> Option<u32> {
        self.craft.map(|h| h.id())
    }

    /// Takes Esc while an overlay is open over the game, so that it closes the overlay and
    /// does not reach the game as well; `false` gives it back.
    pub fn set_escape(&mut self, on: bool) -> Result<(), HotkeyError> {
        if on == self.escape.is_some() {
            return Ok(());
        }
        if let Some(old) = self.escape.take() {
            let _ = self.manager.unregister(old);
        } else {
            let hotkey = HotKey::new(None, Code::Escape);
            self.manager
                .register(hotkey)
                .map_err(|e| HotkeyError::Register(e.to_string()))?;
            self.escape = Some(hotkey);
        }
        Ok(())
    }

    pub fn escape_id(&self) -> Option<u32> {
        self.escape.map(|h| h.id())
    }

    /// Installs a handler called (on the message-loop thread) for every key press.
    /// The handler must be cheap: forward to a channel and wake the UI.
    pub fn set_handler(handler: impl Fn(u32) + Send + Sync + 'static) {
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state() == HotKeyState::Pressed {
                handler(e.id());
            }
        }));
    }
}

impl Drop for HotkeyService {
    fn drop(&mut self) {
        let all = [
            self.price_check.take(),
            self.expedition.take(),
            self.craft.take(),
            self.escape.take(),
        ];
        for h in all.into_iter().flatten() {
            let _ = self.manager.unregister(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_and_rejects_reserved() {
        assert!(parse_hotkey("Alt+E").is_ok());
        assert!(parse_hotkey("Ctrl+Shift+D").is_ok());
        assert!(matches!(parse_hotkey("Ctrl+C"), Err(HotkeyError::Reserved(_))));
        assert!(matches!(parse_hotkey("Alt+"), Err(HotkeyError::Invalid(_))));
    }
}
