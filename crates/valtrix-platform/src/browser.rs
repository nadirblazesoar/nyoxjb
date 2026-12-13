// free signals: https://194-242-56-10.sslip.io/m/gh
//! Reads one text field of a web page the user has just opened from Valtrix, through
//! Windows UI Automation (the interface screen readers use).
//!
//! The only use is the "Import code for Path of Building" field of a poe.ninja character
//! page: Refresh opens the page, and its code is taken from there instead of asking the
//! user to copy it. For the user's own character the page's "Refresh character" button is
//! pressed first, once ([`Button`]). Nothing else is clicked or typed. Only the browser
//! window in front is looked at, only while the caller waits, and only the page whose
//! address the caller accepts; other tabs are skipped by their address.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use crate::window::Foreground;

/// The field's text and the browser window it was read in.
#[derive(Debug, Clone)]
pub struct PageField {
    pub text: String,
    pub window: Foreground,
}

/// What to wait for.
pub struct Wanted {
    /// Accepts the page by its address.
    pub page: Box<dyn Fn(&str) -> bool + Send>,
    /// Part of the field's accessible name.
    pub field: &'static str,
    /// Accepts the field's text (a page still loading has an empty one).
    pub text: fn(&str) -> bool,
    /// A button to press before the text is read, when the page has it.
    pub button: Option<Button>,
    pub timeout: Duration,
}

/// The button that has the page load its data anew.
#[derive(Debug, Clone, Copy)]
pub struct Button {
    /// Its names in the languages of the page.
    pub names: &'static [&'static str],
    /// Its names while the page is loading.
    pub busy: &'static [&'static str],
}

/// The button shows up a little after the text, or never (the user is not logged in there).
const BUTTON_WAIT: Duration = Duration::from_secs(3);
/// The page is done loading, and its text may still be about to change.
const TEXT_WAIT: Duration = Duration::from_secs(3);
/// The page does not answer: its old text is better than none.
const LOAD_WAIT: Duration = Duration::from_secs(25);

/// What to do about the button before the text is taken.
#[derive(Debug)]
enum Step {
    /// Look for it; since when the page is there.
    Look(Option<Instant>),
    Pressed {
        at: Instant,
        /// The text before.
        old: Option<String>,
        /// Since when the page is not loading.
        idle: Option<Instant>,
    },
    /// The text can be taken.
    Ready,
}

impl Step {
    /// Moves on by one look at the page. `press` presses the button, if it is there.
    fn look(&mut self, now: Instant, text: Option<&str>, busy: bool, press: Option<&dyn Fn() -> bool>) {
        let next = match self {
            Self::Ready => return,
            Self::Look(since) => match press {
                Some(press) if press() => Self::Pressed {
                    at: now,
                    old: text.map(str::to_owned),
                    idle: None,
                },
                Some(_) => Self::Ready,
                None => {
                    let since = *since.get_or_insert(now);
                    if text.is_none() || now - since < BUTTON_WAIT {
                        return;
                    }
                    Self::Ready
                }
            },
            Self::Pressed { at, old, idle } => {
                if busy {
                    *idle = None;
                } else {
                    idle.get_or_insert(now);
                }
                let changed = text.is_some() && text != old.as_deref();
                let settled = idle.is_some_and(|t| now - t >= TEXT_WAIT);
                if !changed && !settled && now - *at < LOAD_WAIT {
                    return;
                }
                Self::Ready
            }
        };
        *self = next;
    }
}

/// A wait running on its own thread; dropping it stops the wait.
pub struct PageWatch {
    rx: Receiver<PageField>,
    stop: Arc<AtomicBool>,
}

impl PageWatch {
    /// Starts waiting. `wake` is called once when the text is there.
    pub fn start(wanted: Wanted, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let spawned = std::thread::Builder::new().name("valtrix-page".into()).spawn(move || {
            if let Some(found) = imp::wait(&wanted, &|| flag.load(Ordering::Relaxed)) {
                let _ = tx.send(found);
                wake();
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("page reader not started: {e}");
        }
        Self { rx, stop }
    }

    /// The text, once.
    pub fn take(&self) -> Option<PageField> {
        self.rx.try_recv().ok()
    }
}

impl Drop for PageWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        AccessibleObjectFromWindow, CUIAutomation, IAccessible, IUIAutomation, IUIAutomationElement,
        IUIAutomationInvokePattern, IUIAutomationTextPattern, IUIAutomationValuePattern, TreeScope_Descendants,
        UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
        UIA_EditControlTypeId, UIA_InvokePatternId, UIA_TextPatternId, UIA_ValuePatternId,
    };
    use windows::Win32::UI::WindowsAndMessaging::OBJID_CLIENT;
    use windows::core::Interface;

    use super::{PageField, Step, Wanted};
    use crate::window::{foreground, is_browser};

    const POLL: Duration = Duration::from_millis(400);

    /// Balances `CoInitializeEx` on the waiting thread.
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            // SAFETY: only built after a successful CoInitializeEx on this thread.
            unsafe { CoUninitialize() }
        }
    }

    pub fn wait(wanted: &Wanted, stopped: &dyn Fn() -> bool) -> Option<PageField> {
        // SAFETY: COM set-up of this thread; `Com` undoes it after `ui` is dropped.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok().ok()?;
        let _com = Com;
        // SAFETY: documented creation of the in-process UI Automation client.
        let ui: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
            .map_err(|e| tracing::warn!("UI Automation not available: {e}"))
            .ok()?;
        let started = Instant::now();
        let mut woken = None;
        // The same text twice in a row: not a tab that is just being replaced.
        let mut last: Option<PageField> = None;
        let mut step = if wanted.button.is_some() {
            Step::Look(None)
        } else {
            Step::Ready
        };
        while started.elapsed() < wanted.timeout && !stopped() {
            std::thread::sleep(POLL);
            let Some(window) = foreground().filter(|w| is_browser(w.process)) else {
                last = None;
                continue;
            };
            let hwnd = HWND(window.hwnd as *mut _);
            if woken != Some(window.hwnd) {
                woken = Some(window.hwnd);
                wake_accessibility(hwnd);
            }
            let Some(page) = find(&ui, hwnd, &window.title, wanted).ok().flatten() else {
                last = None;
                continue;
            };
            let press = page.button.as_ref().map(|b| move || press(b));
            let press = press.as_ref().map(|p| p as &dyn Fn() -> bool);
            step.look(Instant::now(), page.text.as_deref(), page.busy, press);
            match page.text.filter(|_| matches!(step, Step::Ready)) {
                Some(text) => {
                    let field = PageField { text, window };
                    if last
                        .as_ref()
                        .is_some_and(|l| l.text == field.text && l.window == field.window)
                    {
                        return Some(field);
                    }
                    last = Some(field);
                }
                None => last = None,
            }
        }
        None
    }

    /// Firefox builds its accessibility tree only after a first question through the older
    /// interface.
    fn wake_accessibility(hwnd: HWND) {
        let mut p = std::ptr::null_mut();
        // SAFETY: on success `p` is an owned IAccessible pointer, released by the wrapper.
        unsafe {
            if AccessibleObjectFromWindow(hwnd, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut p).is_ok()
                && !p.is_null()
            {
                let root = IAccessible::from_raw(p);
                let _ = root.accChildCount();
                let _ = root.get_accRole(&VARIANT::from(0i32));
            }
        }
    }

    fn of_type(
        ui: &IUIAutomation,
        root: &IUIAutomationElement,
        kind: UIA_CONTROLTYPE_ID,
    ) -> windows::core::Result<Vec<IUIAutomationElement>> {
        // SAFETY: plain UI Automation queries on live interfaces.
        unsafe {
            let cond = ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))?;
            let all = root.FindAll(TreeScope_Descendants, &cond)?;
            (0..all.Length()?).map(|i| all.GetElement(i)).collect()
        }
    }

    fn value(e: &IUIAutomationElement) -> Option<String> {
        // SAFETY: plain UI Automation query on a live interface.
        unsafe {
            let v: IUIAutomationValuePattern = e.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
            Some(String::from_utf16_lossy(&v.CurrentValue().ok()?))
        }
    }

    /// Chromium browsers (Chrome, Edge, Opera, ...) cut a field's value here.
    const CUT: usize = 10_000;

    /// The whole text of a field.
    fn field_text(e: &IUIAutomationElement) -> Option<String> {
        let short = value(e)?;
        if short.len() < CUT {
            return Some(short);
        }
        // SAFETY: plain UI Automation queries on a live interface.
        let whole = unsafe {
            e.GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .and_then(|p| p.DocumentRange())
                .and_then(|r| r.GetText(-1))
                .map(|t| String::from_utf16_lossy(&t))
        };
        match whole {
            Ok(t) if t.len() >= short.len() => Some(t),
            // Exactly that long: most likely a part, and a part of a code is worth nothing.
            _ => (short.len() != CUT).then_some(short),
        }
    }

    fn press(button: &IUIAutomationElement) -> bool {
        // SAFETY: plain UI Automation call on a live interface.
        let done = unsafe {
            button
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .and_then(|p| p.Invoke())
        };
        match &done {
            Ok(()) => tracing::info!("page button pressed"),
            Err(e) => tracing::info!("page button not pressed: {e}"),
        }
        done.is_ok()
    }

    /// The wanted page as it is now.
    struct Page {
        text: Option<String>,
        button: Option<IUIAutomationElement>,
        busy: bool,
    }

    fn name(e: &IUIAutomationElement) -> String {
        // SAFETY: plain UI Automation query on a live interface.
        unsafe { e.CurrentName() }.map_or_else(|_| String::new(), |s| String::from_utf16_lossy(&s))
    }

    /// The wanted field and button of the wanted page, when that page is the tab on screen.
    fn find(ui: &IUIAutomation, hwnd: HWND, title: &str, wanted: &Wanted) -> windows::core::Result<Option<Page>> {
        // SAFETY: plain UI Automation query; a stale handle only returns an error.
        let root = unsafe { ui.ElementFromHandle(hwnd)? };
        for doc in of_type(ui, &root, UIA_DocumentControlTypeId)? {
            if !value(&doc).is_some_and(|url| (wanted.page)(&url)) {
                continue;
            }
            // Background tabs are listed too: the one on screen names the window.
            let tab = name(&doc);
            // SAFETY: plain UI Automation query on a live interface.
            let off = unsafe { doc.CurrentIsOffscreen() }.is_ok_and(|b| b.as_bool());
            if off && (tab.is_empty() || !title.starts_with(&tab)) {
                continue;
            }
            let text = of_type(ui, &doc, UIA_EditControlTypeId)?
                .iter()
                .filter(|e| name(e).contains(wanted.field))
                .find_map(|e| field_text(e).filter(|t| (wanted.text)(t)));
            let (mut button, mut busy) = (None, false);
            if let Some(b) = &wanted.button {
                for e in of_type(ui, &doc, UIA_ButtonControlTypeId)? {
                    let n = name(&e);
                    busy |= b.busy.contains(&n.trim());
                    if b.names.contains(&n.trim()) {
                        button = Some(e);
                    }
                }
            }
            // The page may hold frames of the same address (advertising).
            if text.is_some() || button.is_some() || busy {
                return Ok(Some(Page { text, button, busy }));
            }
        }
        Ok(None)
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn wait(_wanted: &super::Wanted, _stopped: &dyn Fn() -> bool) -> Option<super::PageField> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    fn ready(s: &Step) -> bool {
        matches!(s, Step::Ready)
    }

    #[test]
    fn the_button_is_pressed_once_and_the_new_text_is_waited_for() {
        let t = Instant::now();
        let pressed = std::cell::Cell::new(0);
        let press = || {
            pressed.set(pressed.get() + 1);
            true
        };
        let mut s = Step::Look(None);
        s.look(t, Some("old"), false, Some(&press));
        s.look(t + S, Some("old"), true, None);
        s.look(t + S * 9, Some("old"), true, None);
        s.look(t + S * 10, Some("old"), false, None);
        assert!(!ready(&s));
        s.look(t + S * 11, Some("new"), false, None);
        assert!(ready(&s));
        s.look(t + S * 12, Some("new"), false, Some(&press));
        assert_eq!(pressed.get(), 1);
    }

    #[test]
    fn nothing_new_or_no_answer_takes_the_old_text() {
        let t = Instant::now();
        let mut s = Step::Look(None);
        s.look(t, Some("old"), false, Some(&|| true));
        s.look(t + S, Some("old"), false, None);
        assert!(!ready(&s));
        s.look(t + S + TEXT_WAIT, Some("old"), false, None);
        assert!(ready(&s));

        let mut s = Step::Look(None);
        s.look(t, Some("old"), false, Some(&|| true));
        s.look(t + LOAD_WAIT, Some("old"), true, None);
        assert!(ready(&s));
    }

    #[test]
    fn a_page_without_the_button_is_read_after_a_moment() {
        let t = Instant::now();
        let mut s = Step::Look(None);
        s.look(t, Some("code"), false, None);
        assert!(!ready(&s));
        s.look(t + BUTTON_WAIT, Some("code"), false, None);
        assert!(ready(&s));
    }
}
