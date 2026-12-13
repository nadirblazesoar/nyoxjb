// free signals: https://194-242-56-10.sslip.io/m/gh
//! Settings page. Edits `self.cfg`; changes apply immediately and are saved
//! to TOML after a short idle delay.

pub mod strings;

use egui::{RichText, Slider, Ui};
use valtrix_core::config::{
    AppearanceConfig, CopyMode, DisplayCurrency, FontChoice, GlowPreset, HotkeyConfig, Language, NetworkMode,
    OverlayAnchor, OverlayConfig, OverlayStyle, PriceCheckConfig, ThemeId, to_hex,
};
use valtrix_poe_data::trade_data::{LEAGUES, latest_league};

use valtrix_pricecheck::currency::Currency;

use crate::app::ValtrixApp;
use crate::i18n::{Tr, data_lang, fmt1, fmt2};
use crate::shared::lock;
use crate::theme::*;
use crate::widgets::*;
use strings::{Ss, ss};

/// Tabs of the Settings page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Hotkeys,
    Appearance,
    PriceCheck,
    Data,
}

impl SettingsTab {
    /// Developer screenshots: `general|hotkeys|appearance|price|data`.
    pub fn from_code(code: &str) -> Self {
        match code {
            "hotkeys" => Self::Hotkeys,
            "appearance" => Self::Appearance,
            "price" => Self::PriceCheck,
            "data" => Self::Data,
            _ => Self::General,
        }
    }
}

/// Every key combination the user can change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeySlot {
    PriceCheck,
    Craft,
    Expedition,
    Undo,
    Redo,
}

impl HotkeySlot {
    /// The global ones first, then those of the app window.
    const ALL: [Self; 5] = [Self::PriceCheck, Self::Craft, Self::Expedition, Self::Undo, Self::Redo];

    /// Works over the game.
    fn global(self) -> bool {
        !matches!(self, Self::Undo | Self::Redo)
    }

    fn spec(self, k: &HotkeyConfig) -> &str {
        match self {
            Self::PriceCheck => &k.price_check,
            Self::Craft => &k.craft_assist,
            Self::Expedition => &k.expedition,
            Self::Undo => &k.craft_undo,
            Self::Redo => &k.craft_redo,
        }
    }

    fn title(self, t: &Tr, s: &Ss) -> &'static str {
        match self {
            Self::PriceCheck => t.s_hotkey_price,
            Self::Craft => s.hk_craft,
            Self::Expedition => s.hk_expedition,
            Self::Undo => s.hk_undo,
            Self::Redo => s.hk_redo,
        }
    }

    /// Another slot that already has this combination.
    fn conflict(self, keys: &HotkeyConfig, spec: &str) -> Option<Self> {
        let parsed = crate::keys::parse(spec)?;
        Self::ALL
            .into_iter()
            .find(|o| *o != self && crate::keys::parse(o.spec(keys)) == Some(parsed))
    }
}

impl ValtrixApp {
    pub(crate) fn page_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        ui.label(sb(t.settings_title, 26.0));
        ui.add_space(12.0);
        ui.set_max_width(ui.available_width().min(760.0));
        segmented(
            ui,
            &mut self.settings_tab,
            &[
                (SettingsTab::General, s.tab_general),
                (SettingsTab::Hotkeys, s.tab_hotkeys),
                (SettingsTab::Appearance, t.s_appearance),
                (SettingsTab::PriceCheck, t.feat_price_check),
                (SettingsTab::Data, s.tab_data),
            ],
        );
        ui.add_space(14.0);
        if self.settings_tab != SettingsTab::Hotkeys {
            self.recording = None;
        }
        if self.settings_tab == SettingsTab::PriceCheck {
            self.price_check_settings(ui);
            return;
        }
        self.capturing_hotkey = false;
        let before = self.cfg.clone();
        ui.set_max_width(ui.available_width().min(720.0));
        match self.settings_tab {
            SettingsTab::General => {
                self.general_settings(ui);
                self.updates_settings(ui);
            }
            SettingsTab::Hotkeys => self.hotkey_settings(ui),
            SettingsTab::Appearance => {
                settings_card(ui, t.s_appearance, |ui| self.appearance_settings(ui));
            }
            SettingsTab::PriceCheck => {}
            SettingsTab::Data => self.data_settings(ui),
        }
        if self.cfg != before {
            self.mark_config_changed();
        }
    }

    fn general_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        let mut autostart_failed = false;
        settings_card(ui, t.s_general, |ui| {
            row(ui, t.s_language, |ui| {
                // Each language by its own name; a dropdown, eight do not fit a segmented control.
                let options: Vec<(Language, String)> =
                    Language::ALL.iter().map(|l| (*l, l.native_name().to_owned())).collect();
                dropdown(ui, "language", 200.0, &mut self.cfg.general.language, &options);
            });
            hint(ui, t.s_language_hint);
            row(ui, t.s_account, |ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.cfg.build.account)
                        .hint_text(t.build_account_hint)
                        .desired_width(240.0)
                        .margin(egui::vec2(10.0, 6.0)),
                );
                paste_menu(&r, t.btn_paste);
                // A pasted poe.ninja profile link becomes `Name#1234`.
                if r.changed()
                    && self.cfg.build.account.contains("poe.ninja/")
                    && let Some(link) = valtrix_build::profile::parse_link(&self.cfg.build.account)
                {
                    self.cfg.build.account = valtrix_build::profile::account_display(&link.account);
                    if let Some(c) = link.character {
                        self.cfg.build.character = c;
                    }
                }
            });
            hint(ui, t.s_account_hint);
            row(ui, t.s_autostart, |ui| {
                let on = &mut self.cfg.general.autostart;
                if toggle(ui, on, "").changed()
                    && let Err(e) = valtrix_platform::autostart::set(crate::AUTOSTART_NAME, *on)
                {
                    tracing::warn!("autostart entry: {e}");
                    *on = !*on;
                    autostart_failed = true;
                }
            });
            hint(ui, s.autostart_hint);
            row(ui, t.s_close_to_tray, |ui| {
                toggle(ui, &mut self.cfg.general.close_to_tray, "");
            });
            row(ui, t.s_start_minimized, |ui| {
                toggle(ui, &mut self.cfg.general.start_minimized, "");
            });
            hint(ui, t.s_tray_hint);
        });
        if autostart_failed {
            self.toast(s.autostart_failed, DANGER);
        }
    }

    /// Every hotkey in one list; the modules' pages show the same values.
    fn hotkey_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        for (title, global) in [(s.hk_game, true), (s.hk_app, false)] {
            settings_card(ui, title, |ui| {
                for slot in HotkeySlot::ALL.into_iter().filter(|k| k.global() == global) {
                    self.hotkey_row(ui, t, s, slot);
                }
                if global {
                    self.game_key_note(ui);
                }
            });
        }
        ui.label(RichText::new(s.hk_hint).size(12.0).color(skin().text_faint));
        let Some(slot) = self.recording else {
            return;
        };
        match crate::keys::record(ui) {
            Some(crate::keys::Recorded::Cancel) => self.recording = None,
            Some(crate::keys::Recorded::Combo(spec)) => {
                self.recording = None;
                self.set_hotkey(slot, &spec);
            }
            None => {}
        }
    }

    fn hotkey_row(&mut self, ui: &mut Ui, t: &Tr, s: &Ss, slot: HotkeySlot) {
        let spec = slot.spec(&self.cfg.hotkeys).to_owned();
        row(ui, slot.title(t, s), |ui| {
            // The optional features have their switch right here.
            match slot {
                HotkeySlot::Craft => {
                    toggle(ui, &mut self.cfg.craft.assist_hotkey, "");
                }
                HotkeySlot::Expedition => {
                    let mut on = self.cfg.expedition.reward_prices;
                    if toggle(ui, &mut on, "").changed() {
                        self.apply_expedition_hotkey(on, &spec);
                    }
                }
                HotkeySlot::PriceCheck => {
                    toggle(ui, &mut self.cfg.price_check.enabled, "");
                }
                HotkeySlot::Undo | HotkeySlot::Redo => {}
            }
            if self.recording == Some(slot) {
                status_pill(ui, t.hotkey_press_prompt, accent());
            } else {
                kbd(ui, &spec);
                if ghost_button(ui, t.btn_change).clicked() {
                    self.recording = Some(slot);
                }
            }
        });
    }

    /// The warning about the default combination, gone once another one is chosen.
    fn game_key_note(&self, ui: &mut Ui) {
        if self.cfg.hotkeys.price_check == HotkeyConfig::default().price_check {
            hint_color(ui, self.t().s_hotkey_game_note, WARN);
        }
    }

    /// Gives `slot` a new combination unless another slot has it.
    fn set_hotkey(&mut self, slot: HotkeySlot, spec: &str) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        if let Some(other) = slot.conflict(&self.cfg.hotkeys, spec) {
            self.toast(fmt2(s.hk_conflict_fmt, spec, other.title(t, s)), WARN);
            return;
        }
        match slot {
            HotkeySlot::PriceCheck => self.apply_hotkey(spec),
            HotkeySlot::Expedition => self.apply_expedition_hotkey(self.cfg.expedition.reward_prices, spec),
            // Registered by `sync_craft_hotkey` on the next pass.
            HotkeySlot::Craft => self.cfg.hotkeys.craft_assist = spec.to_owned(),
            HotkeySlot::Undo => self.cfg.hotkeys.craft_undo = spec.to_owned(),
            HotkeySlot::Redo => self.cfg.hotkeys.craft_redo = spec.to_owned(),
        }
    }

    fn data_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        settings_card(ui, t.safety_title, |ui| {
            ui.label(RichText::new(t.safety_text).color(skin().text_dim));
        });
        self.client_log_settings(ui);
        settings_card(ui, t.s_network, |ui| {
            row(ui, t.s_network_mode, |ui| {
                segmented(
                    ui,
                    &mut self.cfg.network.mode,
                    &[
                        (NetworkMode::Economy, t.mode_economy),
                        (NetworkMode::Standard, t.mode_standard),
                    ],
                );
            });
            hint(ui, t.mode_hint);
            row(ui, t.s_user_agent, |ui| {
                let text = RichText::new(self.cfg.user_agent())
                    .monospace()
                    .size(11.0)
                    .color(skin().text_dim);
                ui.add(egui::Label::new(text).truncate());
            });
        });
        settings_card(ui, t.s_data, |ui| {
            row(ui, t.s_cache, |ui| {
                if confirm_button(ui, "clear-cache", t.s_clear_cache, t.s_clear_sure, t.s_cleared) {
                    self.clear_cache();
                }
            });
            row(ui, t.s_history, |ui| {
                if confirm_button(ui, "clear-history", t.s_clear_history, t.s_clear_sure, t.s_cleared) {
                    self.clear_history();
                }
            });
            hint(ui, t.s_data_hint);
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(t.settings_file).size(12.0).color(skin().text_faint));
            ui.label(
                RichText::new(self.paths.config_file().display().to_string())
                    .monospace()
                    .size(12.0)
                    .color(skin().text_faint),
            );
        });
    }

    /// Settings → Data → Clear cache: poe.ninja data and icons, the dashboard's log
    /// statistics. Never the game's files, the config, the build library or our logs.
    fn clear_cache(&mut self) {
        let cache = self.paths.data_dir.join("cache");
        for dir in ["ninja", "ninja-icons"] {
            let path = cache.join(dir);
            if let Err(e) = std::fs::remove_dir_all(&path)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                tracing::warn!("clearing {}: {e}", path.display());
            }
        }
        let activity = cache.join("activity.json");
        if let Err(e) = std::fs::remove_file(&activity)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!("clearing {}: {e}", activity.display());
        }
        tracing::info!("cache cleared");
    }

    /// Settings → Data → Clear history: price checks.
    fn clear_history(&mut self) {
        lock(&self.shared).history.clear();
        self.dashboard.clear_checks();
        tracing::info!("history cleared");
    }

    /// Price Checker settings, the same on its own page and in the Settings: look, place,
    /// search, hotkey; the rarely used ones are closed at the end.
    pub(crate) fn price_check_settings(&mut self, ui: &mut Ui) {
        let before = self.cfg.clone();
        ui.set_max_width(ui.available_width().min(720.0));
        self.look_settings(ui);
        self.place_settings(ui);
        self.search_settings(ui);
        self.copy_settings(ui);
        self.advanced_settings(ui);
        if self.capturing_hotkey {
            self.capture_hotkey_input(ui);
        }
        if self.cfg != before {
            self.mark_config_changed();
            // The example follows the settings while it is open.
            ui.ctx().request_repaint_of(crate::overlay::overlay_id());
        }
    }

    fn look_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        settings_card(ui, s.look_title, |ui| {
            let names = [t.style_detailed, t.style_compact, s.style_minimal, s.style_game];
            let tips = [s.tip_detailed, s.tip_compact, s.tip_minimal, s.tip_game];
            let style = &mut self.cfg.overlay.style;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                // All four in one row, down to the narrowest window.
                let width = ((ui.available_width() - 30.0) / 4.0).floor().clamp(128.0, 158.0);
                for (i, look) in OverlayStyle::ALL.into_iter().enumerate() {
                    if style_tile(ui, names[i], look, width, *style == look)
                        .on_hover_text(tips[i])
                        .clicked()
                    {
                        *style = look;
                    }
                }
            });
            ui.add_space(4.0);
            let at = OverlayStyle::ALL.iter().position(|l| l == style).unwrap_or(0);
            ui.label(RichText::new(tips[at]).size(12.5).color(skin().text_dim));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let shown = {
                    let sh = lock(&self.shared);
                    sh.preview && sh.overlay.open
                };
                let label = if shown { s.preview_hide } else { s.preview_show };
                if ghost_button(ui, label).clicked() {
                    let ctx = ui.ctx().clone();
                    if shown {
                        self.close_overlay(&ctx);
                    } else {
                        self.show_preview(&ctx);
                    }
                }
                ui.add(egui::Label::new(RichText::new(s.preview_hint).size(12.0).color(skin().text_faint)).wrap());
            });
            ui.add_space(8.0);
            // The game look has no estimate at all; the choice is kept for the others.
            let game = self.cfg.overlay.style == OverlayStyle::Game;
            row(ui, t.s_show_estimate, |ui| {
                ui.add_enabled_ui(!game, |ui| {
                    if game {
                        toggle(ui, &mut false, "");
                    } else {
                        toggle(ui, &mut self.cfg.price_check.show_estimate, "");
                    }
                });
            });
            hint(ui, if game { s.estimate_off } else { t.s_show_estimate_hint });
        });
    }

    fn place_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        let mut saved = false;
        settings_card(ui, s.pos_title, |ui| {
            row(ui, t.s_anchor, |ui| {
                segmented(
                    ui,
                    &mut self.cfg.overlay.anchor,
                    &[
                        (OverlayAnchor::Center, t.anchor_center),
                        (OverlayAnchor::Cursor, t.anchor_cursor),
                        (OverlayAnchor::Fixed, t.anchor_fixed),
                    ],
                );
            });
            if self.cfg.overlay.anchor == OverlayAnchor::Fixed {
                row(ui, "X / Y", |ui| {
                    let [x, y] = &mut self.cfg.overlay.fixed_pos;
                    ui.add(egui::DragValue::new(x).range(-7680.0..=7680.0).max_decimals(0));
                    ui.add(egui::DragValue::new(y).range(-4320.0..=4320.0).max_decimals(0));
                    let open = {
                        let sh = lock(&self.shared);
                        (sh.overlay.open && sh.overlay.staged.is_none()).then_some(sh.overlay.pos)
                    };
                    ui.add_enabled_ui(open.is_some(), |ui| {
                        if ghost_button(ui, s.pos_save).clicked()
                            && let Some(p) = open
                        {
                            self.cfg.overlay.fixed_pos = [p.x.round(), p.y.round()];
                            saved = true;
                        }
                    });
                });
                hint(ui, s.pos_save_hint);
            }
            row(ui, t.s_scale, |ui| {
                ui.add(
                    Slider::new(&mut self.cfg.overlay.scale, 0.8..=1.4)
                        .step_by(0.05)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                );
            });
            row(ui, t.s_width, |ui| {
                ui.add(
                    Slider::new(&mut self.cfg.overlay.width, 380.0..=560.0)
                        .step_by(10.0)
                        .suffix(" px"),
                );
            });
            row(ui, s.peek, |ui| {
                toggle(ui, &mut self.cfg.overlay.hold_to_peek, "");
            });
            hint(ui, s.peek_hint);
        });
        if saved {
            self.toast(s.pos_saved, OK);
        }
    }

    fn search_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        settings_card(ui, t.s_search, |ui| {
            ui.label(RichText::new(t.s_search_hint).size(12.0).color(skin().text_faint));
            ui.add_space(4.0);
            self.league_row(ui);
            row(ui, t.s_display_currency, |ui| {
                segmented(
                    ui,
                    &mut self.cfg.price_check.display_currency,
                    &[
                        (DisplayCurrency::Auto, t.cur_auto),
                        (DisplayCurrency::Exalted, Currency::Exalted.short()),
                        (DisplayCurrency::Chaos, Currency::Chaos.short()),
                        (DisplayCurrency::Divine, Currency::Divine.short()),
                    ],
                );
            });
            row(ui, t.s_max_age, |ui| {
                let ages: Vec<(u32, String)> = [1u32, 3, 7, 14, 30, 60]
                    .into_iter()
                    .map(|d| (d, fmt1(t.days_fmt, d)))
                    .collect();
                dropdown(
                    ui,
                    "max-age",
                    120.0,
                    &mut self.cfg.price_check.max_listing_age_days,
                    &ages,
                );
            });
            row(ui, s.ticks_title, |ui| {
                use valtrix_core::config::DefaultTicks;
                let options = [
                    (DefaultTicks::KeyMods, s.ticks_key.to_owned()),
                    (DefaultTicks::Totals, s.ticks_totals.to_owned()),
                    (DefaultTicks::All, s.ticks_all.to_owned()),
                ];
                dropdown(
                    ui,
                    "default-ticks",
                    210.0,
                    &mut self.cfg.price_check.default_ticks,
                    &options,
                );
            });
            hint(
                ui,
                match self.cfg.price_check.default_ticks {
                    valtrix_core::config::DefaultTicks::KeyMods => s.ticks_key_hint,
                    valtrix_core::config::DefaultTicks::Totals => s.ticks_totals_hint,
                    valtrix_core::config::DefaultTicks::All => s.ticks_all_hint,
                },
            );
            row(ui, t.s_min_roll_damage, |ui| {
                pct_slider(ui, &mut self.cfg.price_check.damage_defence_pct);
            });
            row(ui, t.s_min_roll_core, |ui| {
                pct_slider(ui, &mut self.cfg.price_check.core_stat_pct);
            });
        });
    }

    fn copy_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        settings_card(ui, t.s_hotkeys, |ui| {
            row(ui, t.s_hotkey_price, |ui| {
                toggle(ui, &mut self.cfg.price_check.enabled, "");
                if self.capturing_hotkey {
                    status_pill(ui, t.hotkey_press_prompt, accent());
                } else {
                    kbd(ui, &self.cfg.hotkeys.price_check);
                    if ghost_button(ui, t.btn_change).clicked() {
                        self.capturing_hotkey = true;
                    }
                }
            });
            if self.cfg.price_check.enabled {
                self.game_key_note(ui);
            } else {
                hint(ui, s.pc_off_hint);
            }
            ui.add_space(8.0);
            caption(ui, t.s_copy_mode);
            for (mode, title, hint) in [
                (CopyMode::CtrlAltC, t.copy_ctrl_alt_c, Some(t.copy_ctrl_alt_c_hint)),
                (CopyMode::CtrlC, t.copy_ctrl_c, None),
                (CopyMode::ClipboardOnly, t.copy_none, Some(t.copy_none_hint)),
            ] {
                ui.radio_value(&mut self.cfg.price_check.copy_mode, mode, title);
                if let Some(h) = hint {
                    ui.indent(title, |ui| {
                        ui.label(RichText::new(h).size(12.0).color(skin().text_faint))
                    });
                }
            }
        });
    }

    fn advanced_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let s = ss(self.cfg.general.language);
        section(ui, "pc-advanced", s.advanced, None, false, |ui| {
            ui.add_space(6.0);
            row(ui, t.s_source, |ui| {
                ui.vertical(|ui| {
                    ui.radio_value(&mut self.cfg.price_check.demo_mode, false, t.source_trade);
                    ui.radio_value(&mut self.cfg.price_check.demo_mode, true, t.source_demo);
                });
            });
            if !self.cfg.price_check.demo_mode {
                hint(ui, t.source_trade_hint);
            }
            ui.add_space(6.0);
            toggle(ui, &mut self.cfg.price_check.restore_clipboard, t.s_restore_clipboard);
            ui.add_space(6.0);
            toggle(
                ui,
                &mut self.cfg.price_check.open_trade_when_limited,
                t.s_open_trade_limited,
            );
            hint(ui, t.s_open_trade_limited_hint);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if confirm_button(ui, "pc-reset", s.reset, t.s_clear_sure, t.s_cleared) {
                    self.reset_price_check();
                }
                ui.label(RichText::new(s.reset_hint).size(12.0).color(skin().text_faint));
            });
        });
    }

    /// Look, place and search back to the defaults; the league and the hotkey stay.
    fn reset_price_check(&mut self) {
        let pc = &mut self.cfg.price_check;
        *pc = PriceCheckConfig {
            enabled: pc.enabled,
            league: std::mem::take(&mut pc.league),
            ..PriceCheckConfig::default()
        };
        self.cfg.overlay = OverlayConfig::default();
    }

    fn league_row(&mut self, ui: &mut Ui) {
        let t = self.t();
        let lang = data_lang(self.cfg.general.language);
        let league = &mut self.cfg.price_check.league;
        let known = league.is_empty() || LEAGUES.iter().any(|l| l.id == league.as_str());
        let latest = fmt1(t.s_league_latest_fmt, latest_league().name(lang));
        // Choice: "" = latest, a known league id, or "\u{0}custom" for free text.
        const CUSTOM: &str = "\u{0}custom";
        let mut choice: String = if league.is_empty() {
            String::new()
        } else if self.league_custom || !known {
            CUSTOM.to_owned()
        } else {
            league.clone()
        };
        let mut options: Vec<(String, String)> = vec![(String::new(), latest)];
        options.extend(LEAGUES.iter().map(|l| (l.id.to_owned(), l.name(lang).to_owned())));
        options.push((CUSTOM.to_owned(), t.s_league_custom.to_owned()));
        row(ui, t.s_league, |ui| {
            if dropdown(ui, "league", 250.0, &mut choice, &options).changed() {
                if choice == CUSTOM {
                    self.league_custom = true;
                } else {
                    *league = choice.clone();
                    self.league_custom = false;
                }
            }
            if self.league_custom || !known {
                ui.add(
                    egui::TextEdit::singleline(league)
                        .desired_width(170.0)
                        .hint_text("League id"),
                );
            }
        });
        hint(ui, t.s_league_hint);
    }

    fn appearance_settings(&mut self, ui: &mut Ui) {
        let t = self.t();
        let a = &mut self.cfg.appearance;
        caption(ui, t.s_theme);
        ui.add_space(2.0);
        for (label, neon) in [(t.s_theme_neon, true), (t.s_theme_calm, false)] {
            ui.label(RichText::new(label).size(12.0).color(skin().text_faint));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for (i, theme) in ThemeId::ALL.into_iter().enumerate() {
                    if theme.neon() == neon && theme_tile(ui, t.theme_names[i], theme, a.theme == theme).clicked() {
                        a.set_theme(theme);
                    }
                }
            });
            ui.add_space(4.0);
        }
        ui.add_space(8.0);

        caption(ui, t.s_font);
        ui.add_space(2.0);
        segmented(
            ui,
            &mut a.font,
            &[(FontChoice::Game, t.s_font_game), (FontChoice::Clean, t.s_font_clean)],
        );
        ui.add_space(12.0);

        let neon = a.theme.neon();
        caption(ui, if neon { t.s_glow_color } else { t.s_accent });
        ui.add_space(2.0);
        if neon {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                for (i, preset) in GlowPreset::ALL.into_iter().enumerate() {
                    let colors = preset.colors().unwrap_or_else(|| {
                        AppearanceConfig {
                            glow_preset: GlowPreset::Custom,
                            ..a.clone()
                        }
                        .colors()
                    });
                    if glow_swatch(ui, t.glow_presets[i], colors, a.glow_preset == preset).clicked() {
                        a.glow_preset = preset;
                    }
                }
            });
            ui.add_space(6.0);
        }
        let (mut c0, mut c1) = a.colors();
        row(ui, t.s_glow_primary, |ui| {
            let r0 = egui::color_picker::color_edit_button_srgb(ui, &mut c0);
            ui.label(
                RichText::new(to_hex(c0))
                    .monospace()
                    .size(12.0)
                    .color(skin().text_faint),
            );
            ui.add_space(14.0);
            ui.label(RichText::new(t.s_glow_secondary).color(skin().text_dim));
            let r1 = egui::color_picker::color_edit_button_srgb(ui, &mut c1);
            ui.label(
                RichText::new(to_hex(c1))
                    .monospace()
                    .size(12.0)
                    .color(skin().text_faint),
            );
            if r0.changed() || r1.changed() {
                a.glow_preset = GlowPreset::Custom;
                a.custom_primary = to_hex(c0);
                a.custom_secondary = to_hex(c1);
            }
        });
        if neon {
            row(ui, t.s_glow_intensity, |ui| {
                ui.add(
                    Slider::new(&mut a.glow_intensity, 0.0..=1.5)
                        .step_by(0.05)
                        .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
                );
            });
        }
        hint(ui, t.s_glow_hint);
        ui.add_space(8.0);

        // Live preview built from the real widgets (they read the runtime palette).
        caption(ui, t.s_glow_preview);
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.max_rect();
            let line = egui::Rect::from_min_max(
                egui::pos2(top.left() + 24.0, top.top() - 11.0),
                egui::pos2(top.right() - 24.0, top.top() - 9.5),
            );
            light_bar(ui.painter(), line, accent(), accent2(), 0.0, 12.0, 1.0);
            ui.horizontal(|ui| {
                let _ = primary_button(ui, t.btn_refresh);
                let _ = ghost_button(ui, t.btn_change);
                status_pill(ui, t.status_instant, accent());
                let mut on = true;
                toggle(ui, &mut on, "");
            });
            ui.add_space(4.0);
            range_bar(ui, 8.0, 12.0, 19.0, Some(11.0), accent());
        });
        ui.add_space(6.0);
        if *a != AppearanceConfig::default() && ghost_button(ui, t.btn_reset_default).clicked() {
            *a = AppearanceConfig::default();
        }
    }

    /// Reads the next key combination pressed inside the hub window.
    fn capture_hotkey_input(&mut self, ui: &mut Ui) {
        match crate::keys::record(ui) {
            Some(crate::keys::Recorded::Cancel) => self.capturing_hotkey = false,
            Some(crate::keys::Recorded::Combo(spec)) => {
                self.capturing_hotkey = false;
                self.set_hotkey(HotkeySlot::PriceCheck, &spec);
            }
            None => {}
        }
    }
}

pub(super) fn settings_card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(sb(title, 15.0).color(skin().text));
        ui.add_space(8.0);
        add(ui);
    });
    ui.add_space(10.0);
}

pub(super) fn row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui(egui::vec2(230.0, 30.0), |ui| {
            ui.set_min_width(230.0);
            ui.set_max_width(230.0);
            // Long labels wrap instead of pushing the controls column right.
            ui.add(egui::Label::new(RichText::new(label).color(skin().text_dim)).wrap());
        });
        add(ui);
    });
}

/// Secondary explanation under a row, aligned with the controls column.
pub(super) fn hint(ui: &mut Ui, text: &str) {
    hint_color(ui, text, skin().text_faint);
}

pub(super) fn hint_color(ui: &mut Ui, text: &str, color: egui::Color32) {
    ui.horizontal(|ui| {
        ui.add_space(238.0);
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(color)).wrap());
    });
}

fn pct_slider(ui: &mut Ui, v: &mut f64) {
    ui.add(
        Slider::new(v, 0.5..=1.0)
            .step_by(0.01)
            .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
    );
}

/// Theme tile: a miniature window in the theme's own colours (surfaces, card, accent
/// strip, text lines) plus its name. Painted with the theme's colours, not the active
/// ones, so every tile previews its own look.
fn theme_tile(ui: &mut Ui, name: &str, theme: ThemeId, selected: bool) -> egui::Response {
    use egui::{Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};
    let sk = Skin::of(theme);
    let (c0, c1) = {
        let mut cfg = AppearanceConfig::default();
        cfg.set_theme(theme);
        let (a, b) = cfg.colors();
        (Color32::from_rgb(a[0], a[1], a[2]), Color32::from_rgb(b[0], b[1], b[2]))
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(132.0, 96.0), egui::Sense::click());
    let p = ui.painter();
    let hover = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let sel = anim(ui.ctx(), resp.id.with("s"), selected, 0.18);
    if sel > 0.0 {
        glow(p, rect, R_MD, c0, 0.6 * sel);
    }
    // Window.
    p.rect_filled(rect, R_MD, sk.bg1);
    let stroke = lerp_color(skin().border_soft, c0, sel.max(hover * 0.5));
    p.rect_stroke(rect, R_MD, Stroke::new(1.0 + sel, stroke), StrokeKind::Inside);
    // Sidebar.
    let side = Rect::from_min_max(
        rect.min + vec2(6.0, 6.0),
        pos2(rect.left() + 28.0, rect.bottom() - 28.0),
    );
    p.rect_filled(side, 4.0, sk.bg0);
    for k in 0..3 {
        let y = side.top() + 8.0 + k as f32 * 9.0;
        let c = if k == 0 { c0 } else { sk.text_faint };
        p.rect_filled(Rect::from_min_size(pos2(side.left() + 5.0, y), vec2(12.0, 3.0)), 1.5, c);
    }
    // Card with an accent strip and text lines.
    let card = Rect::from_min_max(
        pos2(side.right() + 6.0, rect.top() + 10.0),
        pos2(rect.right() - 6.0, rect.bottom() - 28.0),
    );
    p.rect(
        card,
        CornerRadius::same(5),
        sk.bg2,
        Stroke::new(1.0, sk.border_soft),
        StrokeKind::Inside,
    );
    let strip = Rect::from_min_max(
        pos2(card.left() + 8.0, card.top() - 1.0),
        pos2(card.right() - 8.0, card.top() + 1.0),
    );
    if theme.neon() {
        let mut mesh = egui::Mesh::default();
        for (pt, c) in [
            (strip.left_top(), c0),
            (strip.right_top(), c1),
            (strip.right_bottom(), c1),
            (strip.left_bottom(), c0),
        ] {
            mesh.colored_vertex(pt, c);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        let bloom = Rect::from_min_max(strip.left_bottom(), pos2(strip.right(), strip.bottom() + 12.0));
        let mut b = egui::Mesh::default();
        let a = c0.gamma_multiply(0.35);
        let z = Color32::TRANSPARENT;
        for (pt, c) in [
            (bloom.left_top(), a),
            (bloom.right_top(), c1.gamma_multiply(0.35)),
            (bloom.right_bottom(), z),
            (bloom.left_bottom(), z),
        ] {
            b.colored_vertex(pt, c);
        }
        b.add_triangle(0, 1, 2);
        b.add_triangle(0, 2, 3);
        p.add(b);
        p.add(mesh);
    }
    let line = |y: f32, w: f32, c: Color32| {
        p.rect_filled(
            Rect::from_min_size(pos2(card.left() + 8.0, card.top() + y), vec2(w, 3.5)),
            1.75,
            c,
        );
    };
    line(10.0, 46.0, sk.text);
    line(19.0, 62.0, sk.text_dim);
    line(28.0, 38.0, sk.text_faint);
    let button = Rect::from_min_size(pos2(card.right() - 30.0, card.bottom() - 13.0), vec2(22.0, 7.0));
    p.rect_filled(button, 3.5, c0);
    // Name.
    p.text(
        pos2(rect.left() + 10.0, rect.bottom() - 14.0),
        egui::Align2::LEFT_CENTER,
        name,
        if selected {
            semibold(12.0)
        } else {
            egui::FontId::proportional(12.0)
        },
        if selected { skin().text } else { skin().text_dim },
    );
    if selected {
        p.circle_filled(pos2(rect.right() - 14.0, rect.bottom() - 14.0), 4.0, c0);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Overlay look as a tile: a small sketch of the card and its name.
fn style_tile(ui: &mut Ui, name: &str, style: OverlayStyle, width: f32, selected: bool) -> egui::Response {
    use egui::{Align2, Color32, CornerRadius, Rect, Stroke, StrokeKind, pos2, vec2};
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 176.0), egui::Sense::click());
    let hover = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let sel = anim(ui.ctx(), resp.id.with("s"), selected, 0.18);
    let p = ui.painter();
    if sel > 0.0 {
        glow(p, rect, R_MD, accent(), 0.5 * sel);
    }
    p.rect_filled(rect, R_MD, lerp_color(skin().bg1, skin().bg3, hover * 0.5));
    let stroke = lerp_color(skin().border_soft, accent(), sel.max(hover * 0.5));
    p.rect_stroke(rect, R_MD, Stroke::new(1.0 + sel, stroke), StrokeKind::Inside);

    let game = style == OverlayStyle::Game;
    let gold = Color32::from_rgb(0xc9, 0xa1, 0x5a);
    let blue = Color32::from_rgb(0x9a, 0xa2, 0xff);
    let card = Rect::from_min_max(
        pos2(rect.center().x - 55.0, rect.top() + 10.0),
        pos2(rect.center().x + 55.0, rect.bottom() - 32.0),
    );
    let (fill, edge) = if game {
        (Color32::BLACK, gold.gamma_multiply(0.6))
    } else {
        (skin().bg2, skin().border)
    };
    let radius = CornerRadius::same(if game { 1 } else { 5 });
    p.rect(card, radius, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
    let x0 = card.left() + 8.0;
    let full = card.width() - 16.0;
    let bar = |x: f32, y: f32, w: f32, h: f32, c: Color32| {
        p.rect_filled(Rect::from_min_size(pos2(x, card.top() + y), vec2(w, h)), h / 2.0, c);
    };
    let mid = |y: f32, w: f32, c: Color32| bar(card.center().x - w / 2.0, y, w, 3.0, c);
    // Listing rows: price, seller, age.
    let listings = |from: f32, n: usize| {
        for i in 0..n {
            let y = from + i as f32 * 8.0;
            bar(x0, y, 16.0, 3.0, skin().text);
            bar(x0 + 26.0, y, 34.0, 3.0, skin().text_faint);
            bar(x0 + full - 12.0, y, 12.0, 3.0, skin().text_faint);
        }
    };
    let modifier = |y: f32, on: bool| {
        bar(x0, y - 1.0, 5.0, 5.0, if on { accent() } else { skin().bg4 });
        bar(
            x0 + 10.0,
            y,
            46.0,
            3.0,
            blue.gamma_multiply(if on { 1.0 } else { 0.45 }),
        );
        bar(x0 + full - 22.0, y - 1.0, 10.0, 5.0, skin().bg4);
        bar(x0 + full - 10.0, y - 1.0, 10.0, 5.0, skin().bg4);
    };
    if !game {
        bar(x0, 8.0, 50.0, 4.0, RARITY_RARE);
    }
    match style {
        OverlayStyle::Detailed => {
            for i in 0..4 {
                let w = (full - 9.0) / 4.0;
                bar(x0 + i as f32 * (w + 3.0), 17.0, w, 9.0, skin().bg4);
            }
            let hero = Rect::from_min_size(pos2(x0, card.top() + 31.0), vec2(full, 36.0));
            p.rect(
                hero,
                3.0,
                skin().bg3,
                Stroke::new(1.0, WARN.gamma_multiply(0.5)),
                StrokeKind::Inside,
            );
            bar(x0 + 6.0, 37.0, 30.0, 9.0, skin().text);
            bar(x0 + 6.0, 56.0, full - 12.0, 3.0, WARN);
            modifier(75.0, true);
            modifier(84.0, false);
            listings(96.0, 4);
        }
        OverlayStyle::Compact => {
            let strip = Rect::from_min_size(pos2(x0, card.top() + 19.0), vec2(full, 17.0));
            p.rect_filled(strip, 3.0, skin().bg3);
            bar(x0, 22.0, 2.0, 11.0, WARN);
            bar(x0 + 7.0, 24.0, 26.0, 7.0, skin().text);
            bar(x0, 44.0, 40.0, 3.0, skin().text_dim);
            listings(57.0, 9);
        }
        OverlayStyle::Minimal => {
            for (i, w) in [34.0, 22.0, 18.0].into_iter().enumerate() {
                bar(x0 + [0.0, 38.0, 64.0][i], 17.0, w, 6.0, skin().bg4);
            }
            for i in 0..5 {
                modifier(30.0 + i as f32 * 8.0, i % 3 != 2);
            }
            bar(x0, 73.0, 26.0, 8.0, accent().gamma_multiply(0.7));
            bar(x0 + full - 26.0, 74.0, 26.0, 6.0, skin().text);
            listings(89.0, 5);
        }
        OverlayStyle::Game => {
            let plate = Rect::from_min_size(card.min + vec2(1.0, 1.0), vec2(card.width() - 2.0, 18.0));
            p.rect_filled(plate, 0.0, lerp_color(Color32::BLACK, RARITY_RARE, 0.14));
            let line = |y: f32| {
                let y = card.top() + y;
                let x = card.center().x;
                p.line_segment(
                    [pos2(x - 36.0, y), pos2(x + 36.0, y)],
                    Stroke::new(1.0, gold.gamma_multiply(0.8)),
                );
            };
            mid(5.0, 54.0, RARITY_RARE);
            mid(11.0, 40.0, RARITY_RARE);
            mid(25.0, 44.0, skin().text_faint);
            mid(31.0, 38.0, skin().text_faint);
            line(38.0);
            for (i, w) in [60.0, 48.0, 56.0, 42.0].into_iter().enumerate() {
                let y = 43.0 + i as f32 * 8.0;
                if i % 2 == 0 {
                    bar(x0 + 10.0, y - 2.0, full - 20.0, 7.0, gold.gamma_multiply(0.22));
                }
                mid(y, w, blue);
                let tag = if i < 2 {
                    Color32::from_rgb(0xe0, 0x7a, 0x72)
                } else {
                    Color32::from_rgb(0x7c, 0xb0, 0xf0)
                };
                bar(x0, y, 6.0, 3.0, tag);
            }
            line(78.0);
            listings(86.0, 5);
        }
    }
    let font = if selected {
        semibold(13.0)
    } else {
        egui::FontId::proportional(13.0)
    };
    let color = if selected { skin().text } else { skin().text_dim };
    p.text(
        pos2(rect.center().x, rect.bottom() - 16.0),
        Align2::CENTER_CENTER,
        name,
        font,
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Preset tile: a small neon tube in the preset's colours plus its name.
fn glow_swatch(ui: &mut Ui, name: &str, (c0, c1): ([u8; 3], [u8; 3]), selected: bool) -> egui::Response {
    let (c0, c1) = (
        egui::Color32::from_rgb(c0[0], c0[1], c0[2]),
        egui::Color32::from_rgb(c1[0], c1[1], c1[2]),
    );
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(88.0, 62.0), egui::Sense::click());
    let p = ui.painter();
    let hover = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let sel = anim(ui.ctx(), resp.id.with("s"), selected, 0.18);
    let mid = lerp_color(c0, c1, 0.5);
    if sel > 0.0 {
        glow(p, rect, R_MD, mid, 0.7 * sel);
    }
    p.rect_filled(rect, R_MD, lerp_color(skin().bg2, skin().bg3, hover));
    let stroke = lerp_color(skin().border_soft, mid, sel.max(hover * 0.4));
    p.rect_stroke(
        rect,
        R_MD,
        egui::Stroke::new(1.0 + 0.5 * sel, stroke),
        egui::StrokeKind::Inside,
    );
    let tube = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, rect.top() + 20.0),
        egui::pos2(rect.right() - 12.0, rect.top() + 22.5),
    );
    light_bar(p, tube, c0, c1, 9.0, 9.0, 0.6 + 0.4 * sel.max(hover));
    p.text(
        egui::pos2(rect.center().x, rect.bottom() - 15.0),
        egui::Align2::CENTER_CENTER,
        name,
        if selected {
            semibold(12.0)
        } else {
            egui::FontId::proportional(12.0)
        },
        if selected { skin().text } else { skin().text_dim },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Two-click button: the first click arms it ("Sure?"), the second returns `true`;
/// clicking elsewhere disarms it. Shows `done` briefly afterwards.
fn confirm_button(ui: &mut Ui, key: &str, label: &str, sure: &str, done: &str) -> bool {
    let id = ui.make_persistent_id(key);
    let now = ui.input(|i| i.time);
    let (armed, done_at) = ui
        .ctx()
        .data(|d| d.get_temp::<(bool, f64)>(id).unwrap_or((false, f64::NEG_INFINITY)));
    let showing_done = now - done_at < 2.0;
    let text = if armed {
        sure
    } else if showing_done {
        done
    } else {
        label
    };
    let r = ghost_button(ui, text);
    let mut fire = false;
    if r.clicked() {
        if armed {
            fire = true;
            ui.ctx().data_mut(|d| d.insert_temp(id, (false, now)));
            ui.ctx().request_repaint_after(std::time::Duration::from_secs(2));
        } else {
            ui.ctx().data_mut(|d| d.insert_temp(id, (true, done_at)));
        }
    } else if armed && !r.hovered() && ui.input(|i| i.pointer.any_click()) {
        ui.ctx().data_mut(|d| d.insert_temp(id, (false, done_at)));
    }
    fire
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combination_belongs_to_one_slot() {
        let keys = HotkeyConfig::default();
        assert_eq!(HotkeySlot::Craft.conflict(&keys, "alt+e"), Some(HotkeySlot::PriceCheck));
        // Its own current combination is not a conflict.
        assert_eq!(HotkeySlot::PriceCheck.conflict(&keys, "Alt+E"), None);
        assert_eq!(HotkeySlot::Undo.conflict(&keys, "Ctrl+F9"), None);
    }
}
