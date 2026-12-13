// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Notification-area (tray) icon: the app keeps running there when its window is
//! closed. Left click or double click opens the window; the menu has Open and Quit.
//!
//! Tray events arrive on the UI thread's message loop; they are forwarded through a
//! channel and the app is woken with `request_repaint`, so they are handled in
//! `App::logic` even while the window is hidden.

use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    open: MenuItem,
    quit: MenuItem,
    pub rx: Receiver<TrayAction>,
}

impl Tray {
    /// Creates the tray icon; must run on the UI thread (it owns the message loop).
    pub fn new(ctx: &egui::Context, open_label: &str, quit_label: &str) -> Option<Self> {
        let open = MenuItem::new(open_label, true, None);
        let quit = MenuItem::new(quit_label, true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit])
            .map_err(|e| tracing::warn!("tray menu: {e}"))
            .ok()?;
        let icon = tray_icon::Icon::from_rgba(crate::icon::logo_rgba(32), 32, 32)
            .map_err(|e| tracing::warn!("tray icon image: {e}"))
            .ok()?;
        let tray = TrayIconBuilder::new()
            .with_icon(icon)
            .with_tooltip("Valtrix")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| tracing::warn!("tray icon: {e}"))
            .ok()?;

        let (tx, rx) = channel();
        let tx = Arc::new(Mutex::new(tx));
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
        {
            let (tx, ctx) = (tx.clone(), ctx.clone());
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                let action = if e.id == open_id {
                    TrayAction::Show
                } else if e.id == quit_id {
                    TrayAction::Quit
                } else {
                    return;
                };
                if let Ok(tx) = tx.lock() {
                    let _ = tx.send(action);
                }
                ctx.request_repaint();
            })));
        }
        {
            let ctx = ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                let show = matches!(
                    e,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    }
                );
                if show {
                    if let Ok(tx) = tx.lock() {
                        let _ = tx.send(TrayAction::Show);
                    }
                    ctx.request_repaint();
                }
            }));
        }
        Some(Self {
            _icon: tray,
            open,
            quit,
            rx,
        })
    }

    /// Follows the interface language.
    pub fn set_labels(&self, open_label: &str, quit_label: &str) {
        self.open.set_text(open_label);
        self.quit.set_text(quit_label);
    }
}
