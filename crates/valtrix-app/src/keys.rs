// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Key combinations as text ("Ctrl+Shift+Z"): recording one from the keyboard,
//! parsing it back, and testing whether it was pressed this frame.

use egui::{Key, Modifiers, Ui};

/// What the user pressed while a combination was being recorded.
pub enum Recorded {
    /// Esc: keep the old combination.
    Cancel,
    Combo(String),
}

/// "Ctrl+Alt+Shift+Key" (the order the parser and the settings page use).
pub fn spec(key: Key, m: Modifiers) -> String {
    let mut parts = Vec::new();
    if m.ctrl || m.command {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    parts.push(key.name());
    parts.join("+")
}

/// Parses a [`spec`] string. Modifier names are case-insensitive.
pub fn parse(spec: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE;
    let mut key = None;
    for part in spec.split('+').map(str::trim).filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => m.ctrl = true,
            "alt" => m.alt = true,
            "shift" => m.shift = true,
            _ => key = Some(Key::from_name(part)?),
        }
    }
    Some((m, key.filter(|k| !is_modifier(*k))?))
}

/// The next combination pressed this frame, if any. Plain keys need a modifier
/// (except F1–F12), so typing a letter does not become a shortcut.
pub fn record(ui: &Ui) -> Option<Recorded> {
    ui.input(|i| recorded(&i.events))
}

fn recorded(events: &[egui::Event]) -> Option<Recorded> {
    let (key, m) = events.iter().find_map(|e| match e {
        // Alt, Ctrl and Shift arrive as keys of their own before the key they
        // modify: keep waiting for that one.
        egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            modifiers,
            ..
        } if !is_modifier(*key) => Some((*key, *modifiers)),
        _ => None,
    })?;
    if key == Key::Escape {
        return Some(Recorded::Cancel);
    }
    if !(m.ctrl || m.command || m.alt || m.shift) && !is_function_key(key) {
        return None;
    }
    Some(Recorded::Combo(spec(key, m)))
}

/// Ctrl, Alt, Shift and the Windows key themselves: never the key of a combination.
fn is_modifier(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
}

fn is_function_key(key: Key) -> bool {
    let name = key.name();
    name.len() > 1 && name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit())
}

/// True when exactly this combination was pressed this frame (Ctrl+Z does not
/// fire on Ctrl+Shift+Z).
pub fn pressed(ui: &Ui, spec: &str) -> bool {
    let Some((want, key)) = parse(spec) else {
        return false;
    };
    ui.input(|i| {
        i.events.iter().any(|e| match e {
            egui::Event::Key {
                key: k,
                pressed: true,
                modifiers,
                ..
            } => {
                *k == key
                    && (modifiers.ctrl || modifiers.command) == want.ctrl
                    && modifiers.alt == want.alt
                    && modifiers.shift == want.shift
            }
            _ => false,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_round_trips() {
        let m = Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::NONE
        };
        let s = spec(Key::Z, m);
        assert_eq!(s, "Ctrl+Shift+Z");
        let (pm, k) = parse(&s).unwrap();
        assert_eq!(k, Key::Z);
        assert!(pm.ctrl && pm.shift && !pm.alt);
        assert_eq!(parse("alt + F5").map(|(_, k)| k), Some(Key::F5));
        assert!(parse("Ctrl+").is_none());
        assert!(parse("Ctrl+NoSuchKey").is_none());
        assert!(is_function_key(Key::F12) && !is_function_key(Key::F));
    }

    fn press(key: Key, modifiers: Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn a_modifier_alone_is_not_a_combination() {
        let alt = press(Key::AltLeft, Modifiers::ALT);
        assert!(recorded(std::slice::from_ref(&alt)).is_none());
        assert!(recorded(&[press(Key::ControlLeft, Modifiers::CTRL)]).is_none());
        // Both in one frame, or the letter in a later one.
        for events in [
            vec![alt, press(Key::D, Modifiers::ALT)],
            vec![press(Key::D, Modifiers::ALT)],
        ] {
            assert!(matches!(recorded(&events), Some(Recorded::Combo(s)) if s == "Alt+D"));
        }
        // A combination saved by 0.2.0 and older.
        assert!(parse("Ctrl+ControlLeft").is_none());
    }

    /// Every key that can be recorded under a name the global hotkey parser knows.
    #[test]
    fn recorded_names_register_as_global_hotkeys() {
        for key in [
            Key::D,
            Key::Num5,
            Key::F9,
            Key::Space,
            Key::Home,
            Key::ArrowUp,
            Key::Minus,
            Key::Plus,
            Key::Equals,
            Key::Comma,
            Key::Period,
            Key::Semicolon,
            Key::Colon,
            Key::Slash,
            Key::Questionmark,
            Key::Backslash,
            Key::Pipe,
            Key::OpenBracket,
            Key::CloseBracket,
            Key::OpenCurlyBracket,
            Key::CloseCurlyBracket,
            Key::Backtick,
            Key::Quote,
            Key::Exclamationmark,
        ] {
            let s = spec(key, Modifiers::ALT);
            assert!(valtrix_platform::hotkey::parse_hotkey(&s).is_ok(), "{s}");
        }
    }
}
