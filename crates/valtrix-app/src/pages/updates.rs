// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Settings → Updates card, the About page status line and the nav badge, on top of
//! `valtrix-update` (GitHub Releases only; nothing is installed without a click).

mod notes;

use std::time::{Duration, Instant};

use egui::{RichText, Ui};
use valtrix_core::config::AppConfig;
use valtrix_update::{Status, Update, UpdateError, Updater};

use super::settings::{hint, row, settings_card};
use crate::app::ValtrixApp;
use crate::i18n::{Tr, fmt1};
use crate::theme::*;
use crate::widgets::*;

/// The automatic check waits a little after start, so it never competes with startup.
const STARTUP_DELAY: Duration = Duration::from_secs(8);

/// What the app shell has to do for the updater.
pub enum Event {
    /// "Updated from version …" once after an update.
    Toast(String),
    /// The new version is installed and started: close this one.
    Quit,
}

pub struct UpdatesUi {
    updater: Updater,
    started: Instant,
    /// Dev screenshots: never contact GitHub.
    offline: bool,
    updated_from: Option<String>,
    quit: bool,
    /// Scroll the settings to the update card (its title bar icon was clicked).
    reveal: bool,
}

impl UpdatesUi {
    pub fn new(ctx: &egui::Context) -> Self {
        let waker_ctx = ctx.clone();
        let updater = Updater::new(
            valtrix_core::APP_VERSION,
            std::sync::Arc::new(move || waker_ctx.request_repaint()),
        );
        let offline = std::env::var_os("VALTRIX_DEV_SHOT").is_some();
        if offline {
            dev_fixture(&updater);
        } else {
            // Leftovers of the previous update (`valtrix.exe.old` stays locked while
            // the old process exits, hence the patient retry off the UI thread).
            let _ = std::thread::Builder::new().name("update-cleanup".into()).spawn(|| {
                if let Ok(s) = valtrix_update::Staging::current() {
                    s.cleanup(Duration::from_secs(60));
                }
            });
        }
        let updated_from = std::env::var(valtrix_update::RELAUNCH_ENV)
            .ok()
            .filter(|v| !offline && !v.is_empty());
        Self {
            updater,
            started: Instant::now(),
            offline,
            updated_from,
            quit: false,
            reveal: false,
        }
    }

    /// Runs every frame: the automatic check and pending shell events.
    pub fn tick(&mut self, ctx: &egui::Context, cfg: &AppConfig) -> Option<Event> {
        if std::mem::take(&mut self.quit) {
            return Some(Event::Quit);
        }
        if !self.offline
            && cfg.updates.check_on_startup
            && let Some(next) = self.updater.next_check()
        {
            let wait = next.max(STARTUP_DELAY.saturating_sub(self.started.elapsed()));
            if wait.is_zero() {
                self.updater.check(&cfg.user_agent(), cfg.updates.beta);
            } else {
                // An idle or hidden window does not repaint by itself.
                ctx.request_repaint_after(wait);
            }
        }
        let from = self.updated_from.take()?;
        let t = crate::i18n::tr(cfg.general.language);
        Some(Event::Toast(fmt1(t.upd_updated_fmt, from)))
    }

    /// The newer version, once known (title bar icon, badge in the navigation).
    pub fn new_version(&self) -> Option<String> {
        match self.updater.status() {
            Status::Available(u) | Status::Ready(u) | Status::Downloading { update: u, .. } => {
                Some(u.version.to_string())
            }
            _ => None,
        }
    }
}

/// Quiet dot on the Settings navigation entry while an update is available.
pub fn nav_badge(ui: &Ui, resp: &egui::Response, tip: &str) {
    let c = egui::pos2(resp.rect.right() - 14.0, resp.rect.center().y);
    let p = ui.painter();
    p.circle_filled(c, 7.0, accent().gamma_multiply(0.18));
    p.circle_filled(c, 3.5, accent());
    if resp.hovered() {
        resp.clone().on_hover_text(tip);
    }
}

impl ValtrixApp {
    /// Settings → Updates.
    pub(crate) fn updates_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        if std::mem::take(&mut self.updates.reveal) {
            let top = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(1.0, 1.0));
            ui.scroll_to_rect(top, Some(egui::Align::TOP));
        }
        settings_card(ui, t.upd_title, |ui| {
            let status = self.updates.updater.status();
            row(ui, t.upd_installed, |ui| {
                ui.label(
                    RichText::new(format!("v{}", valtrix_core::APP_VERSION))
                        .strong()
                        .color(skin().text),
                );
                if !status.busy() && !matches!(status, Status::Ready(_)) && ghost_button(ui, t.upd_check).clicked() {
                    self.updates
                        .updater
                        .check(&self.cfg.user_agent(), self.cfg.updates.beta);
                }
            });
            ui.add_space(4.0);
            self.update_status(ui, t, &status);
            ui.add_space(8.0);
            row(ui, t.upd_on_startup, |ui| {
                toggle(ui, &mut self.cfg.updates.check_on_startup, "");
            });
            row(ui, t.upd_beta, |ui| {
                toggle(ui, &mut self.cfg.updates.beta, "");
            });
            hint(ui, t.upd_hint);
        });
    }

    fn update_status(&mut self, ui: &mut Ui, t: &'static Tr, status: &Status) {
        let ua = self.cfg.user_agent();
        match status {
            Status::Idle => {}
            Status::Checking => {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(13.0).color(accent()));
                    ui.label(RichText::new(t.upd_checking).color(skin().text_dim));
                });
            }
            Status::UpToDate(newest) => {
                let text = if newest.is_some() {
                    t.upd_up_to_date
                } else {
                    t.upd_no_releases
                };
                status_pill(ui, text, OK);
            }
            Status::Available(u) => {
                release_block(ui, t, u);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if u.package.is_some() {
                        if primary_button(ui, t.upd_update).clicked() {
                            self.updates.updater.download(&ua);
                        }
                    } else {
                        ui.label(RichText::new(t.upd_err_no_asset).size(12.5).color(WARN));
                    }
                    release_link(ui, t, u);
                });
            }
            Status::Downloading { update, done, total } => {
                release_heading(ui, t, update);
                ui.add_space(4.0);
                let frac = if *total > 0 { *done as f32 / *total as f32 } else { 0.0 };
                ui.label(
                    RichText::new(format!("{} {}", t.upd_downloading, megabytes(*done, *total)))
                        .size(12.5)
                        .color(skin().text_dim),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        egui::ProgressBar::new(frac.clamp(0.0, 1.0))
                            .desired_width(320.0)
                            .desired_height(8.0)
                            .corner_radius(4)
                            .fill(accent()),
                    );
                    if ghost_button(ui, t.upd_cancel).clicked() {
                        self.updates.updater.cancel();
                    }
                });
            }
            Status::Ready(u) => {
                release_heading(ui, t, u);
                ui.add_space(4.0);
                status_pill(ui, t.upd_ready, OK);
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if primary_button(ui, t.upd_restart).clicked() {
                        self.restart_into_update();
                    }
                    release_link(ui, t, u);
                });
                ui.add(egui::Label::new(RichText::new(t.upd_restart_hint).size(12.0).color(skin().text_faint)).wrap());
            }
            Status::Failed { error, update } => {
                if let Some(u) = update {
                    release_heading(ui, t, u);
                    ui.add_space(4.0);
                }
                let title = if update.is_some() {
                    t.upd_failed
                } else {
                    t.upd_check_failed
                };
                banner(ui, DANGER, title, &error_text(t, error));
                // A failed check is retried with "Check for updates" above.
                if let Some(u) = update {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let retry = u.package.is_some()
                            && !matches!(error, UpdateError::NoWriteAccess(_) | UpdateError::NoAsset);
                        if retry && ghost_button(ui, t.upd_retry).clicked() {
                            self.updates.updater.download(&ua);
                        }
                        release_link(ui, t, u);
                    });
                }
            }
        }
    }

    /// "Restart and update": settings are saved first, then the exe is swapped and the
    /// new one started; this process closes on the next frame. Errors stay in the card.
    fn restart_into_update(&mut self) {
        if let Err(e) = self.cfg.save(&self.paths.config_file()) {
            tracing::error!("saving config before the update failed: {e}");
        }
        let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
        if self.updates.updater.install_and_relaunch(&args).is_ok() {
            self.updates.quit = true;
        }
    }

    /// Opens Settings at the update card.
    pub(crate) fn open_updates(&mut self) {
        self.page = crate::app::Page::Settings;
        self.settings_tab = super::settings::SettingsTab::General;
        self.updates.reveal = true;
    }

    /// About page: one line with the update state.
    pub(crate) fn updates_about(&mut self, ui: &mut Ui) {
        let t = self.t();
        let status = self.updates.updater.status();
        let (text, color) = match &status {
            Status::Available(u) | Status::Downloading { update: u, .. } | Status::Ready(u) => {
                (fmt1(t.upd_available_fmt, &u.version), accent())
            }
            Status::UpToDate(Some(_)) => (t.upd_about_latest.to_owned(), OK),
            _ => return,
        };
        ui.horizontal(|ui| {
            status_pill(ui, &text, color);
            if status.update().is_some() && ghost_button(ui, t.upd_title).clicked() {
                self.open_updates();
            }
        });
    }
}

fn release_heading(ui: &mut Ui, t: &Tr, u: &Update) {
    ui.horizontal(|ui| {
        ui.label(sb(fmt1(t.upd_available_fmt, &u.version), 14.0).color(accent_hi()));
        if u.prerelease {
            chip(ui, t.upd_prerelease, WARN, skin().bg3);
        }
        if let Some(date) = &u.date {
            ui.label(
                RichText::new(fmt1(t.upd_released_fmt, date))
                    .size(12.0)
                    .color(skin().text_faint),
            );
        }
    });
}

/// Version, date and the formatted release notes.
fn release_block(ui: &mut Ui, t: &Tr, u: &Update) {
    release_heading(ui, t, u);
    ui.add_space(4.0);
    caption(ui, t.upd_notes);
    egui::Frame::new()
        .fill(skin().bg1)
        .corner_radius(egui::CornerRadius::same(R_SM))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical()
                .id_salt("update-notes")
                .max_height(240.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if !notes::show(ui, &u.notes) {
                        ui.label(RichText::new(t.upd_no_notes).size(12.5).color(skin().text_dim));
                    }
                });
        });
}

fn release_link(ui: &mut Ui, t: &Tr, u: &Update) {
    if ghost_button(ui, t.upd_open_page).on_hover_text(&u.page_url).clicked() {
        let _ = open::that(&u.page_url);
    }
}

fn error_text(t: &Tr, e: &UpdateError) -> String {
    match e {
        UpdateError::RateLimited => t.upd_err_rate_limited.to_owned(),
        UpdateError::Network(_) => t.upd_err_network.to_owned(),
        UpdateError::NoAsset => t.upd_err_no_asset.to_owned(),
        UpdateError::NoWriteAccess(_) => t.upd_err_no_write.to_owned(),
        UpdateError::ChecksumMismatch | UpdateError::SizeMismatch { .. } => t.upd_err_checksum.to_owned(),
        other => fmt1(t.upd_err_other_fmt, other),
    }
}

fn megabytes(done: u64, total: u64) -> String {
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    if total > 0 {
        format!("{:.1} / {:.1} MB", mb(done), mb(total))
    } else {
        format!("{:.1} MB", mb(done))
    }
}

/// `VALTRIX_DEV_UPDATE=available|downloading|ready|error|uptodate|checking`: a fake
/// release for screenshots (no network). Unset: the card stays idle.
fn dev_fixture(updater: &Updater) {
    let Ok(state) = std::env::var("VALTRIX_DEV_UPDATE") else {
        return;
    };
    let cur = updater.current().clone();
    let version = valtrix_update::Version::new(cur.major, cur.minor + 1, 0);
    let zip = format!("valtrix-{version}-windows-x64.zip");
    let base = format!("{}/releases/download/v{version}", valtrix_core::REPOSITORY_URL);
    let package = valtrix_update::Asset {
        name: zip.clone(),
        size: 11_534_336,
        browser_download_url: format!("{base}/{zip}"),
    };
    let update = Box::new(Update {
        tag: format!("v{version}"),
        title: format!("Valtrix {version}"),
        notes: "### Changed\n\n- **Economy**: faster refresh of the exchange categories\n- **Price Checker**: \
                better estimates for rare jewellery, with the number of listings behind each price and a \
                clear note when only the cheapest ones were read\n- **Build**: library comparison shows \
                missing passives\n\n### Fixed\n\n- **Hotkeys**: `[`, `]` and `=` work again\n\n\
                **Full Changelog**: v0.1.0...v0.2.0 (synthetic release for screenshots)"
            .into(),
        date: Some("2027-01-15".into()),
        page_url: format!("{}/releases/tag/v{version}", valtrix_core::REPOSITORY_URL),
        prerelease: false,
        checksum: Some(valtrix_update::Asset {
            name: format!("{zip}.sha256"),
            size: 96,
            browser_download_url: format!("{base}/{zip}.sha256"),
        }),
        package: Some(package),
        version,
    });
    updater.set_status(match state.as_str() {
        "downloading" => Status::Downloading {
            update,
            done: 4_718_592,
            total: 11_534_336,
        },
        "ready" => Status::Ready(update),
        "error" => Status::Failed {
            error: UpdateError::RateLimited,
            update: None,
        },
        "uptodate" => Status::UpToDate(Some(cur)),
        "checking" => Status::Checking,
        _ => Status::Available(update),
    });
}
