// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Getting item text from the game: send one copy combination, then read the
//! clipboard once when its sequence number changes.

use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKeys {
    /// Advanced description (tiers, ranges).
    CtrlAltC,
    CtrlC,
    /// Send nothing: read what the user copied manually.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureOutcome {
    pub text: String,
    /// True when keys were sent to the game for this capture.
    pub sent_keys: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CaptureError {
    #[error("the game did not put anything into the clipboard in time")]
    Timeout,
    #[error("clipboard contains no text")]
    NoText,
    #[error("clipboard error: {0}")]
    Clipboard(String),
    #[error("keyboard input was blocked (is the game running as administrator?)")]
    InputBlocked,
    #[error("not supported on this platform")]
    Unsupported,
}

/// Captures item text.
///
/// Keys are sent only if `keys != None` **and** the game window is in the foreground;
/// otherwise the current clipboard is read as-is.
pub fn capture_item_text(
    keys: CopyKeys,
    timeout: Duration,
    restore_clipboard: bool,
) -> Result<CaptureOutcome, CaptureError> {
    if keys == CopyKeys::None || !crate::window::game_is_foreground() {
        let text = imp::read_text()?;
        return Ok(CaptureOutcome { text, sent_keys: false });
    }

    let previous = if restore_clipboard { imp::read_text().ok() } else { None };
    let seq_before = imp::sequence_number();
    // True once the game has put something into the clipboard.
    let copied = |wait: Duration| {
        let deadline = Instant::now() + wait;
        loop {
            // The game answers within a frame or two: a short step keeps the check prompt.
            std::thread::sleep(Duration::from_millis(5));
            if imp::sequence_number() != seq_before {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
        }
    };
    imp::send_copy(keys)?;
    if !copied(timeout) {
        // The game answers the advanced copy for some items only (with Alt held it offers
        // "Inspect" on currency instead): the plain copy once, with Alt let go.
        if keys != CopyKeys::CtrlAltC {
            return Err(CaptureError::Timeout);
        }
        tracing::info!("no answer to Ctrl+Alt+C: trying Ctrl+C");
        imp::send_copy(CopyKeys::CtrlC)?;
        if !copied(timeout / 2) {
            return Err(CaptureError::Timeout);
        }
    }
    // The game may still hold the clipboard open for a moment.
    let text = retry(imp::read_text, 10)?;
    if let Some(prev) = previous
        && let Err(e) = imp::write_text(&prev)
    {
        tracing::warn!("could not restore clipboard: {e}");
    }
    Ok(CaptureOutcome { text, sent_keys: true })
}

fn retry<T>(mut f: impl FnMut() -> Result<T, CaptureError>, attempts: u32) -> Result<T, CaptureError> {
    let mut last = CaptureError::NoText;
    for _ in 0..attempts {
        match f() {
            Ok(v) => return Ok(v),
            Err(e @ CaptureError::NoText) => return Err(e),
            Err(e) => last = e,
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(last)
}

/// Current clipboard text, for an explicit "Paste" button in the UI (never polled).
pub fn read_clipboard_text() -> Option<String> {
    imp::read_text().ok().filter(|s| !s.trim().is_empty())
}

/// What [`close_tab`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseTab {
    Closed,
    /// The user still holds a modifier key: try again shortly.
    KeysHeld,
    /// Another window or tab is in front now, or the input was blocked.
    Gone,
}

/// The browser window in front, when the text just copied came from it: the tab the user has
/// copied from. Call it right after the clipboard changed. Some browsers leave the clipboard
/// without an owner; then the window in front decides. A known other owner means no tab.
pub fn copied_from_browser() -> Option<crate::window::Foreground> {
    let front = crate::window::foreground()?;
    let same = imp::clipboard_owner_process().is_none_or(|owner| owner == front.process);
    (same && crate::window::is_browser(front.process)).then_some(front)
}

/// Closes the tab shown in `target` with one Ctrl+W, only while that window is still in
/// front with the same title (so the same tab).
pub fn close_tab(target: &crate::window::Foreground) -> CloseTab {
    if crate::window::foreground().as_ref() != Some(target) {
        CloseTab::Gone
    } else if imp::modifier_held() {
        CloseTab::KeysHeld
    } else if imp::send_close_tab() {
        CloseTab::Closed
    } else {
        CloseTab::Gone
    }
}

#[cfg(windows)]
mod imp {
    use super::{CaptureError, CopyKeys};
    use windows::Win32::System::DataExchange::{GetClipboardOwner, GetClipboardSequenceNumber};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        VIRTUAL_KEY, VK_C, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_W,
    };

    pub fn sequence_number() -> u32 {
        // SAFETY: no arguments, no preconditions.
        unsafe { GetClipboardSequenceNumber() }
    }

    pub fn read_text() -> Result<String, CaptureError> {
        match clipboard_win::get_clipboard_string() {
            Ok(s) if !s.trim().is_empty() => Ok(s),
            Ok(_) => Err(CaptureError::NoText),
            Err(e) => {
                let msg = e.to_string();
                // ERROR_CLIPBOARD_NOT_OPEN / format unavailable → there is no text.
                if e.raw_code() == 0 || msg.contains("format") {
                    Err(CaptureError::NoText)
                } else {
                    Err(CaptureError::Clipboard(msg))
                }
            }
        }
    }

    pub fn write_text(text: &str) -> Result<(), CaptureError> {
        clipboard_win::set_clipboard_string(text).map_err(|e| CaptureError::Clipboard(e.to_string()))
    }

    fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    fn is_down(vk: VIRTUAL_KEY) -> bool {
        // SAFETY: plain query.
        unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 }
    }

    /// Process that put the current content on the clipboard.
    pub fn clipboard_owner_process() -> Option<u32> {
        // SAFETY: plain queries; the window handle is only passed back to Win32.
        unsafe { GetClipboardOwner().ok().and_then(crate::window::process_of) }
    }

    pub fn modifier_held() -> bool {
        [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .into_iter()
            .any(is_down)
    }

    /// One Ctrl+W. The caller checks the window and the modifier keys.
    pub fn send_close_tab() -> bool {
        let inputs = [
            key(VK_CONTROL, false),
            key(VK_W, false),
            key(VK_W, true),
            key(VK_CONTROL, true),
        ];
        // SAFETY: `inputs` is a valid array of INPUT structs and cbsize matches.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        sent as usize == inputs.len()
    }

    /// Sends exactly one copy combination in a single `SendInput` call.
    /// Modifiers the user still holds from the hotkey are reused or released as needed.
    pub fn send_copy(keys: CopyKeys) -> Result<(), CaptureError> {
        let want_alt = keys == CopyKeys::CtrlAltC;
        let mut inputs = Vec::with_capacity(12);
        let mut pressed_by_us = Vec::new();

        for vk in [VK_SHIFT, VK_LWIN, VK_RWIN] {
            if is_down(vk) {
                inputs.push(key(vk, true));
            }
        }
        let alt_down = is_down(VK_MENU);
        if alt_down && !want_alt {
            inputs.push(key(VK_MENU, true));
        } else if !alt_down && want_alt {
            inputs.push(key(VK_MENU, false));
            pressed_by_us.push(VK_MENU);
        }
        if !is_down(VK_CONTROL) {
            inputs.push(key(VK_CONTROL, false));
            pressed_by_us.push(VK_CONTROL);
        }
        inputs.push(key(VK_C, false));
        inputs.push(key(VK_C, true));
        for vk in pressed_by_us.into_iter().rev() {
            inputs.push(key(vk, true));
        }

        // SAFETY: `inputs` is a valid slice of INPUT structs and cbsize matches.
        let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
        if sent as usize != inputs.len() {
            return Err(CaptureError::InputBlocked);
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{CaptureError, CopyKeys};
    pub fn sequence_number() -> u32 {
        0
    }
    pub fn read_text() -> Result<String, CaptureError> {
        Err(CaptureError::Unsupported)
    }
    pub fn write_text(_: &str) -> Result<(), CaptureError> {
        Err(CaptureError::Unsupported)
    }
    pub fn clipboard_owner_process() -> Option<u32> {
        None
    }
    pub fn modifier_held() -> bool {
        false
    }
    pub fn send_close_tab() -> bool {
        false
    }
    pub fn send_copy(_: CopyKeys) -> Result<(), CaptureError> {
        Err(CaptureError::Unsupported)
    }
}
