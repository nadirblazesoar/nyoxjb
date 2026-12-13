// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Mechanics page, its Expedition tab: the switch of the reward prices (see [`crate::rune_overlay`]) and
//! where to go: islands by their rumours, short farming advice with its sources.

pub mod strings;

use std::sync::OnceLock;

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Ui};
use valtrix_core::config::Language;
use valtrix_expedition::GameLang;
use valtrix_expedition::guide::{Island, Rumour, Verdict, rumours};

use self::strings::{Et, et};
use super::settings::{row, settings_card};
use crate::app::ValtrixApp;
use crate::keys::Recorded;
use crate::theme::*;
use crate::widgets::*;

/// Where the advice comes from, with the game version it is about.
const SOURCES: [(&str, &str); 5] = [
    (
        "aoeah.com · 1.0",
        "https://www.aoeah.com/news/4955--poe-2-10-atlas-tree--map-farming-strategies-conquerors-of-wraeclast",
    ),
    (
        "aoeah.com · 0.5.5",
        "https://www.aoeah.com/news/4804--poe-2-055-expedition-farm-tablets-rumors-logbooks-atlas-map-strategy",
    ),
    (
        "aoeah.com · 0.5",
        "https://www.aoeah.com/news/4666--poe-2-best-island-rumors-tier-list-how-to-get--use",
    ),
    (
        "elyxir.gg",
        "https://www.elyxir.gg/guide/path-of-exile-2/path-of-exile-2-expedition-guide-atlas-setup-rune-priority-and-grand-expedition-farming",
    ),
    ("poe2db.tw", "https://poe2db.tw/us/Island_Rumours"),
];

/// Tabs of the Mechanics page, one per league mechanic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Mechanic {
    #[default]
    Expedition,
}

#[derive(Default)]
pub struct ExpeditionPage {
    tab: Mechanic,
    recording: bool,
}

impl ExpeditionPage {
    /// The next combination pressed becomes the hotkey.
    pub fn recording(&self) -> bool {
        self.recording
    }
}

impl ValtrixApp {
    pub(crate) fn page_mechanics(&mut self, ui: &mut Ui) {
        let s = et(self.cfg.general.language);
        ui.label(sb(s.mechanics, 28.0).color(skin().text));
        ui.add_space(10.0);
        segmented(ui, &mut self.expedition.tab, &[(Mechanic::Expedition, s.title)]);
        ui.add_space(8.0);
        match self.expedition.tab {
            Mechanic::Expedition => self.expedition_tab(ui, s),
        }
    }

    fn expedition_tab(&mut self, ui: &mut Ui, s: &Et) {
        ui.label(RichText::new(s.subtitle).color(skin().text_dim));
        ui.add_space(14.0);
        self.reward_prices_card(ui, s);
        ui.add_space(12.0);
        tips_card(ui, s);
        ui.add_space(12.0);
        rumours_card(ui, s, self.cfg.general.language);
    }

    fn reward_prices_card(&mut self, ui: &mut Ui, s: &Et) {
        let t = self.t();
        let mut on = self.cfg.expedition.reward_prices;
        let spec = self.cfg.hotkeys.expedition.clone();
        let mut no_game = false;
        settings_card(ui, s.prices_title, |ui| {
            if toggle(ui, &mut on, s.prices_on).changed() {
                self.apply_expedition_hotkey(on, &spec);
            }
            ui.add_space(6.0);
            row(ui, s.prices_hotkey, |ui| {
                if self.expedition.recording {
                    status_pill(ui, t.hotkey_press_prompt, accent());
                } else {
                    kbd(ui, &spec);
                    if ghost_button(ui, t.btn_change).clicked() {
                        self.expedition.recording = true;
                    }
                }
            });
            ui.add_space(4.0);
            for text in [s.how, s.how_close, s.no_price] {
                ui.label(RichText::new(text).size(13.0).color(skin().text_dim));
            }
            ui.add_space(10.0);
            let exp = &mut self.cfg.expedition;
            let mut changed = toggle(ui, &mut exp.auto_prices, s.auto_on).changed();
            ui.add_space(2.0);
            ui.label(RichText::new(s.auto_text).size(13.0).color(skin().text_dim));
            ui.add_space(8.0);
            row(ui, s.area, |ui| {
                let own = exp.region.is_some();
                ui.label(
                    RichText::new(if own { s.area_own } else { s.area_auto })
                        .size(13.0)
                        .color(skin().text_dim),
                );
                if ghost_button(ui, s.area_pick).clicked() && !self.runes.pick_area(ui.ctx()) {
                    no_game = true;
                }
                if own && ghost_button(ui, s.area_reset).clicked() {
                    exp.region = None;
                    changed = true;
                }
            });
            if changed {
                self.mark_config_changed();
            }
            ui.add_space(6.0);
            // English names for the last ones: the interface fonts have no Asian letters.
            let mut langs =
                "English, Русский, Deutsch, Français, Español, Português, Korean, Japanese, Thai".to_owned();
            if reads_chinese() {
                langs.push_str(", Chinese (Traditional)");
            }
            ui.label(
                RichText::new(format!("{} {langs}", s.langs))
                    .size(13.0)
                    .color(skin().text_dim),
            );
            if !reads_chinese() {
                note_line(ui, s.zh_missing, skin().text_faint);
            }
            ui.add_space(4.0);
            note_line(ui, s.fullscreen, WARN);
            note_line(ui, s.privacy, skin().text_faint);
        });
        if no_game {
            self.toast(s.no_game.to_owned(), WARN);
        }
        if self.expedition.recording {
            match crate::keys::record(ui) {
                Some(Recorded::Cancel) => self.expedition.recording = false,
                Some(Recorded::Combo(spec)) => {
                    self.expedition.recording = false;
                    self.apply_expedition_hotkey(on, &spec);
                }
                None => {}
            }
        }
    }
}

fn note_line(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).size(12.0).color(color));
}

/// Windows can read Traditional Chinese on this PC (asked once).
fn reads_chinese() -> bool {
    static READS: OnceLock<bool> = OnceLock::new();
    *READS.get_or_init(|| {
        valtrix_platform::screen::languages()
            .iter()
            .any(|t| crate::rune_overlay::is_traditional_chinese(t))
    })
}

fn tips_card(ui: &mut Ui, s: &Et) {
    settings_card(ui, s.tips_title, |ui| {
        for (version, text) in [
            ("1.0", s.tip_maps),
            ("1.0", s.tip_biome),
            ("0.5.5", s.tip_rumours),
            ("0.5", s.tip_saga),
            ("0.5.5", s.tip_runes),
        ] {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(46.0, 20.0),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(46.0);
                        chip(ui, version, skin().text_dim, skin().bg3);
                    },
                );
                ui.add(egui::Label::new(RichText::new(text).size(13.0).color(skin().text)).wrap());
            });
            ui.add_space(4.0);
        }
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(s.sources).size(12.0).color(skin().text_faint));
            for (name, url) in SOURCES {
                ui.hyperlink_to(RichText::new(name).size(12.0), url);
            }
        });
    });
}

fn rumours_card(ui: &mut Ui, s: &Et, lang: Language) {
    let game = match crate::i18n::data_lang(lang) {
        valtrix_poe_data::trade_data::Lang::En => GameLang::En,
        valtrix_poe_data::trade_data::Lang::Ru => GameLang::Ru,
        valtrix_poe_data::trade_data::Lang::De => GameLang::De,
        valtrix_poe_data::trade_data::Lang::Fr => GameLang::Fr,
        valtrix_poe_data::trade_data::Lang::Es => GameLang::Es,
        valtrix_poe_data::trade_data::Lang::Pt => GameLang::Pt,
    };
    settings_card(ui, s.rumours_title, |ui| {
        ui.label(RichText::new(s.rumours_text).size(13.0).color(skin().text_dim));
        note_line(ui, s.opinion, WARN);
        for verdict in [Verdict::Best, Verdict::Good, Verdict::Special, Verdict::Skip] {
            let (title, color) = match verdict {
                Verdict::Best => (s.v_best, accent_hi()),
                Verdict::Good => (s.v_good, OK),
                Verdict::Special => (s.v_special, WARN),
                Verdict::Skip => (s.v_skip, skin().text_faint),
            };
            ui.add_space(8.0);
            ui.label(sb(title, 13.0).color(color));
            ui.add_space(2.0);
            for (i, r) in rumours().iter().filter(|r| r.verdict == verdict).enumerate() {
                rumour_row(ui, s, r, game, color, i % 2 == 1);
            }
        }
    });
}

fn rumour_row(ui: &mut Ui, s: &Et, r: &Rumour, game: GameLang, color: Color32, odd: bool) {
    let fill = if odd {
        skin().bg2.gamma_multiply(0.45)
    } else {
        Color32::TRANSPARENT
    };
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(R_SM))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            let full = ui.available_width();
            ui.set_width(full);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let cells = [
                    (full * 0.27, RichText::new(r.text(game)).size(13.0).color(color)),
                    (full * 0.23, RichText::new(r.name(game)).size(13.0).color(skin().text)),
                    (
                        full * 0.46,
                        RichText::new(note(s, r.island)).size(12.5).color(skin().text_dim),
                    ),
                ];
                for (w, text) in cells {
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.label(text);
                    });
                }
            });
        });
}

fn note(s: &Et, island: Island) -> &'static str {
    match island {
        Island::Moor => s.i_moor,
        Island::Jade => s.i_jade,
        Island::Frigid => s.i_frigid,
        Island::Stagnant => s.i_stagnant,
        Island::Temple => s.i_temple,
        Island::Craggy => s.i_craggy,
        Island::Scorched => s.i_scorched,
        Island::Obscure => s.i_obscure,
        Island::Ruins => s.i_ruins,
        Island::Castaway => s.i_castaway,
        Island::Lush => s.i_lush,
        Island::Paradise => s.i_paradise,
        Island::Prairie => s.i_prairie,
        Island::Shoals => s.i_shoals,
        Island::Atoll => s.i_atoll,
        Island::Zen => s.i_zen,
        Island::Gully => s.i_gully,
        Island::Lake => s.i_lake,
        Island::Jungle => s.i_jungle,
        Island::Cliffside => s.i_cliffside,
    }
}
