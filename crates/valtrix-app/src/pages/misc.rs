// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Logs, About and planned-module pages.

use egui::{RichText, ScrollArea, Ui};
use valtrix_core::feature::FeatureId;

use crate::app::ValtrixApp;
use crate::theme::*;
use crate::widgets::*;

/// Shown on the About page.
const DEVELOPER: &str = "Artem Stasiuk";

impl ValtrixApp {
    pub(crate) fn reload_logs(&mut self) {
        self.logs_text =
            Some(valtrix_core::logging::read_latest_tail(&self.paths.log_dir, 400).unwrap_or_else(|e| e.to_string()));
    }

    pub(crate) fn page_logs(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.label(RichText::new(t.logs_title).size(26.0).strong());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(self.paths.log_dir.display().to_string())
                    .monospace()
                    .size(12.0)
                    .color(skin().text_faint),
            );
            if ghost_button(ui, t.btn_refresh).clicked() {
                self.reload_logs();
            }
            if ghost_button(ui, t.btn_open_folder).clicked() {
                let _ = std::fs::create_dir_all(&self.paths.log_dir);
                let _ = open::that(&self.paths.log_dir);
            }
        });
        ui.add_space(8.0);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let text = self.logs_text.as_deref().unwrap_or_default();
            if text.is_empty() {
                ui.label(RichText::new(t.logs_empty).color(skin().text_faint));
            } else {
                ScrollArea::both()
                    .max_height(520.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).monospace().size(12.0).color(skin().text_dim));
                    });
            }
        });
    }

    pub(crate) fn page_about(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.label(RichText::new(t.about_title).size(26.0).strong());
        ui.add_space(12.0);
        ui.set_max_width(720.0);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("VALTRIX")
                        .size(22.0)
                        .strong()
                        .color(accent_hi())
                        .extra_letter_spacing(3.0),
                );
                chip(
                    ui,
                    &format!("v{}", valtrix_core::APP_VERSION),
                    skin().text_dim,
                    skin().bg3,
                );
            });
            self.updates_about(ui);
            ui.add_space(6.0);
            ui.label(RichText::new(t.about_text).color(skin().text_dim));
            ui.add_space(10.0);
            ui.label(RichText::new(t.about_disclaimer).strong().color(skin().text));
            ui.label(RichText::new(t.about_data).size(12.5).color(skin().text_dim));
            ui.label(RichText::new(t.about_licenses).size(12.5).color(skin().text_dim));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.about_developer).color(skin().text_dim));
                ui.label(RichText::new(DEVELOPER).strong().color(skin().text));
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new(t.about_repo).color(skin().text_dim));
                ui.hyperlink(valtrix_core::REPOSITORY_URL);
            });
        });
    }

    pub(crate) fn page_planned(&mut self, ui: &mut Ui, id: FeatureId) {
        let t = self.t();
        let (icon, name, desc) = match id {
            FeatureId::BuildTracker => (Icon::Shield, t.feat_build_tracker, t.feat_build_tracker_desc),
            FeatureId::Crafting => (Icon::Hammer, t.feat_crafting, t.feat_crafting_desc),
            FeatureId::PriceCheck => (Icon::Coin, t.feat_price_check, ""),
            FeatureId::Economy => (Icon::Chart, t.feat_economy, ""),
            FeatureId::Mechanics => (Icon::Compass, "", ""),
            FeatureId::Dashboard => (Icon::Grid, "", ""),
        };
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(56.0, 56.0), egui::Sense::hover());
            paint_icon(ui.painter(), r, icon, accent());
            ui.add_space(6.0);
            ui.label(RichText::new(name).size(26.0).strong());
            status_pill(ui, t.planned_badge, NEUTRAL);
            ui.add_space(10.0);
            ui.set_max_width(460.0);
            ui.label(RichText::new(desc).size(15.0).color(skin().text_dim));
            ui.add_space(6.0);
            ui.label(RichText::new(t.planned_text).size(12.5).color(skin().text_faint));
        });
    }
}
