// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Settings card for the opt-in game log reading (`config.general.client_log`), used
//! by the dashboard's play statistics.

mod strings;

use egui::Ui;
use valtrix_activity::Status;

use crate::app::ValtrixApp;
use crate::i18n::fmt1;
use crate::pages::settings::{hint, hint_color, row, settings_card};
use crate::theme::*;
use crate::widgets::*;
use strings::st;

impl ValtrixApp {
    /// "Game log (Client.txt)" card on the Settings page. Edits `self.cfg`; the caller
    /// saves changes.
    pub(crate) fn client_log_settings(&mut self, ui: &mut Ui) {
        let s = st(self.cfg.general.language);
        let snapshot = self.dashboard.log_snapshot();
        let btn_paste = self.t().btn_paste;
        settings_card(ui, s.s_title, |ui| {
            let log = &mut self.cfg.general.client_log;
            row(ui, s.s_enable, |ui| {
                toggle(ui, &mut log.enabled, "");
            });
            hint(ui, s.s_enable_hint);
            ui.add_space(4.0);
            row(ui, s.s_path, |ui| {
                ui.add_enabled_ui(log.enabled, |ui| {
                    // Leave room for the buttons: the card never grows wider.
                    let reserve = if log.path.is_empty() { 120.0 } else { 190.0 };
                    let w = (ui.available_width() - reserve).clamp(140.0, 300.0);
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut log.path)
                            .hint_text(s.s_path_auto)
                            .desired_width(w)
                            .margin(egui::vec2(10.0, 6.0)),
                    );
                    paste_menu(&r, btn_paste);
                    // Explorer copies a path in quotes.
                    if r.changed() && log.path.contains('"') {
                        log.path.retain(|c| c != '"');
                    }
                    if ghost_button(ui, s.s_detect).clicked()
                        && let Some(p) = valtrix_clientlog::detect()
                    {
                        log.path = p.display().to_string();
                    }
                    if !log.path.is_empty() && ghost_button(ui, s.s_auto).clicked() {
                        log.path.clear();
                    }
                });
            });
            if log.enabled {
                match (&snapshot.status, &snapshot.path) {
                    (Status::Reading(_) | Status::Live, Some(p)) => {
                        hint_color(ui, &fmt1(s.s_found_fmt, p.display()), OK);
                    }
                    (Status::NotFound | Status::Error(_), _) if !log.path.trim().is_empty() => {
                        hint_color(ui, &fmt1(s.s_missing_fmt, log.path.trim()), WARN);
                    }
                    (Status::NotFound | Status::Error(_), _) => hint_color(ui, s.s_detected_none, WARN),
                    _ => {}
                }
            }
        });
    }
}
