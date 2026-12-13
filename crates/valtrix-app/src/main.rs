// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
// No console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod card;
mod demo_items;
mod devshot;
mod engine;
mod game_text;
mod i18n;
mod icon;
mod icons;
mod keys;
mod league;
mod overlay;
mod pages;
mod rune_overlay;
mod shared;
mod theme;
#[cfg(windows)]
mod tray;
mod widgets;

use valtrix_core::config::AppConfig;
use valtrix_core::paths::AppPaths;

/// Per-user lock and "show yourself" signal shared by all launches.
pub const INSTANCE_NAME: &str = "Valtrix.SingleInstance";

/// Name of the "start with Windows" entry.
pub const AUTOSTART_NAME: &str = "Valtrix";

const WINDOW_TITLE: &str = "Valtrix — PoE 2 Companion";

fn main() -> eframe::Result {
    // One instance: a second launch brings the first window back (it may sit in the
    // tray) instead of starting a copy that cannot register the hotkey. Dev screenshot
    // runs are exempt so they work next to a running app.
    // Started by an update: the previous version may still be closing and hold the lock.
    let lock_wait = if std::env::var_os(valtrix_update::RELAUNCH_ENV).is_some() {
        std::time::Duration::from_secs(20)
    } else {
        std::time::Duration::ZERO
    };
    if std::env::var_os("VALTRIX_DEV_SHOT").is_none()
        && !valtrix_platform::instance::claim_waiting(INSTANCE_NAME, lock_wait)
    {
        valtrix_platform::instance::signal_show(INSTANCE_NAME);
        return Ok(());
    }
    let paths = AppPaths::resolve();
    let _log_guard = valtrix_core::logging::init(&paths.log_dir);
    std::panic::set_hook(Box::new(|info| {
        tracing::error!("panic: {info}");
    }));

    let config = match AppConfig::load(&paths.config_file()) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("config could not be loaded, using defaults: {e}");
            AppConfig::default()
        }
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: icon::logo_rgba(64),
                width: 64,
                height: 64,
            }))
            // Started by Windows: in the tray when asked (the app shows the window if the
            // tray fails). Started by hand, the window is always shown.
            .with_visible(
                !(config.general.start_minimized
                    && valtrix_platform::autostart::started_by_windows()
                    && std::env::var_os("VALTRIX_DEV_SHOT").is_none()),
            )
            .with_inner_size([1120.0, if devshot::tall() { devshot::tall_height() } else { 760.0 }])
            .with_min_inner_size([900.0, 600.0])
            // Own rounded chrome (see app.rs `window_chrome`): no Windows title bar.
            .with_decorations(false)
            .with_transparent(true),
        // glow: window transparency works reliably on Windows (wgpu/DX12 does not, egui#4451).
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "Valtrix",
        options,
        Box::new(move |cc| Ok(Box::new(app::ValtrixApp::new(cc, paths, config)))),
    )
}
