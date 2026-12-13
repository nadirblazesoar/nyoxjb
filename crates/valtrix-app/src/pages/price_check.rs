// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! Price Checker home page in the hub window.

use egui::{Align, Align2, CornerRadius, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::app::ValtrixApp;
use crate::card::{confidence_text, forced_currency, format};
use crate::i18n::{currency_name, fmt1, fmt2};
use crate::shared::lock;
use crate::theme::*;
use crate::widgets::*;

impl ValtrixApp {
    pub(crate) fn page_price_check(&mut self, ui: &mut Ui) {
        let t = self.t();
        let ctx = ui.ctx().clone();
        let hotkey = self.cfg.hotkeys.price_check.clone();

        ui.label(sb(t.pc_title, 28.0).color(skin().text));
        ui.horizontal(|ui| {
            let parts: Vec<&str> = t.pc_subtitle_fmt.split("{}").collect();
            ui.label(RichText::new(parts[0]).color(skin().text_dim));
            kbd(ui, &hotkey);
            if let Some(rest) = parts.get(1) {
                ui.label(RichText::new(*rest).color(skin().text_dim));
            }
        });
        ui.add_space(12.0);
        segmented(
            ui,
            &mut self.pc_settings,
            &[(false, t.pc_tab_overview), (true, t.pc_tab_settings)],
        );
        ui.add_space(14.0);
        if self.pc_settings {
            self.price_check_settings(ui);
            return;
        }
        self.capturing_hotkey = false;

        if !self.cfg.price_check.enabled {
            let lang = self.cfg.general.language;
            let title = crate::pages::dashboard::strings::dt(lang).hotkey_disabled;
            banner(
                ui,
                NEUTRAL,
                title,
                crate::pages::settings::strings::ss(lang).pc_off_hint,
            );
            ui.add_space(14.0);
        }
        if self.cfg.price_check.demo_mode {
            banner(ui, WARN, t.demo_banner_title, t.demo_banner_text);
            ui.add_space(14.0);
        }

        // How it works.
        ui.columns(3, |cols| {
            let steps = [
                ("1", t.step1_title, t.step1_text, None),
                ("2", t.step2_title, t.step2_text, Some(hotkey.as_str())),
                ("3", t.step3_title, t.step3_text, None),
            ];
            for (col, (n, title, text, key)) in cols.iter_mut().zip(steps) {
                card(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        step_badge(ui, n);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(sb(title, 14.0));
                                if let Some(k) = key {
                                    kbd(ui, k);
                                }
                            });
                            ui.label(RichText::new(text).size(12.5).color(skin().text_dim));
                        });
                    });
                });
            }
        });
        ui.add_space(14.0);

        ui.horizontal(|ui| {
            if primary_button(ui, t.btn_check_clipboard).clicked() {
                match valtrix_platform::capture::capture_item_text(
                    valtrix_platform::capture::CopyKeys::None,
                    std::time::Duration::from_millis(100),
                    false,
                ) {
                    Ok(out) => self.check_text(&ctx, &out.text, None),
                    Err(_) => self.toast(t.toast_clipboard_empty, WARN),
                }
            }
            let has_item = lock(&self.shared).session.item.is_some();
            ui.add_enabled_ui(has_item, |ui| {
                if ghost_button(ui, t.btn_show_overlay).clicked() {
                    let mut sh = lock(&self.shared);
                    sh.overlay.open = true;
                    ctx.request_repaint();
                }
            });
        });
        ui.add_space(20.0);

        self.limits_card(ui);
        ui.add_space(20.0);
        self.history_column(ui);
    }

    /// "Trade limits": how full each search / fetch window is right now, like the
    /// rate-limit panel of Exiled Exchange 2.
    fn limits_card(&mut self, ui: &mut Ui) {
        use valtrix_pricecheck::ratelimit::Endpoint;
        let t = self.t();
        let states = lock(&self.shared).trade_limits();
        let paused = states.iter().map(|s| s.blocked_for).max().unwrap_or_default();
        let checks = valtrix_pricecheck::ratelimit::checks_available(&states);
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        card(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(sb(t.limits_title, 14.0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if paused.is_zero() {
                        status_pill(ui, t.limits_ok, OK);
                    } else {
                        status_pill(ui, &fmt1(t.limits_paused_fmt, paused.as_secs() + 1), WARN);
                    }
                });
            });
            // The answer the windows below add up to.
            ui.label(sb(fmt1(t.checks_now_fmt, checks), 13.0).color(if checks == 0 { WARN } else { skin().text }))
                .on_hover_text(t.checks_tip);
            ui.label(RichText::new(t.limits_hint).size(12.0).color(skin().text_dim));
            ui.add_space(8.0);
            ui.columns(2, |cols| {
                for (ui, s) in cols.iter_mut().zip(&states) {
                    caption(
                        ui,
                        match s.endpoint {
                            Endpoint::Search => t.limits_search,
                            Endpoint::Fetch => t.limits_fetch,
                        },
                    );
                    ui.add_space(2.0);
                    for w in &s.windows {
                        limit_row(ui, t, w);
                    }
                    if !s.from_server {
                        ui.label(
                            RichText::new(t.limits_default_rules)
                                .size(11.0)
                                .color(skin().text_faint),
                        );
                    }
                }
            });
        });
    }

    fn history_column(&mut self, ui: &mut Ui) {
        let t = self.t();
        let ctx = ui.ctx().clone();
        column_header(ui, t.history_title, t.history_hint);
        let history = lock(&self.shared).history.clone();
        if history.is_empty() {
            card(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(t.history_empty).color(skin().text_faint));
            });
            return;
        }
        let forced = forced_currency(self.cfg.price_check.display_currency);
        let rates = lock(&self.shared)
            .session
            .result
            .as_ref()
            .map(|r| r.rates)
            .unwrap_or(valtrix_pricecheck::currency::Rates::DEMO);
        let mut recheck = None;
        for (i, h) in history.iter().enumerate() {
            let mut sub = format::clock(h.time);
            if let Some(b) = &h.base {
                sub = format!("{} · {sub}", crate::game_text::name(b));
            }
            let name = &crate::game_text::item_line(&h.name);
            let resp = list_row(ui, rarity_color(h.rarity.as_ref()), name, &sub, |ui| {
                if let Some(c) = h.confidence {
                    status_pill(ui, confidence_text(t, c), confidence_color(c));
                }
                if let Some(ex) = h.estimate_ex {
                    let (a, cur) = price_parts(&rates, ex, forced);
                    money(ui, &a, cur, 15.0, skin().text, None).on_hover_text(currency_name(t, cur));
                }
            });
            if resp.clicked() {
                recheck = Some(i);
            }
        }
        if let Some(i) = recheck {
            let text = history[i].text.clone();
            self.check_text(&ctx, &text, None);
        }
    }
}

/// Column title with a single-line hint (truncated, full text on hover).
fn column_header(ui: &mut Ui, title: &str, hint: &str) {
    ui.label(sb(title, 16.0));
    ui.add(egui::Label::new(RichText::new(hint).size(12.0).color(skin().text_faint)).truncate())
        .on_hover_text(hint);
    ui.add_space(6.0);
}

/// Numbered step marker: neon ring with the step number.
fn step_badge(ui: &mut Ui, n: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    let p = ui.painter();
    glow(p, rect.shrink(4.0), 10, accent(), 0.4);
    p.circle(
        rect.center(),
        13.0,
        skin().bg1,
        Stroke::new(1.5, accent().gamma_multiply(0.8)),
    );
    p.text(rect.center(), Align2::CENTER_CENTER, n, semibold(13.0), accent_hi());
}

/// Clickable list row: rarity dot, title, subtitle, optional right-side content.
/// Hover lifts the row and lights its border.
fn list_row(ui: &mut Ui, color: egui::Color32, title: &str, sub: &str, right: impl FnOnce(&mut Ui)) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 48.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.14);
    let p = ui.painter();
    if h > 0.0 {
        glow(p, rect, R_MD, accent(), 0.25 * h);
    }
    p.rect(
        rect,
        CornerRadius::same(R_MD),
        lerp_color(skin().bg2, skin().bg3, h),
        Stroke::new(1.0, lerp_color(skin().border_soft, accent().gamma_multiply(0.45), h)),
        StrokeKind::Inside,
    );
    let dot = pos2(rect.left() + 16.0, rect.center().y);
    p.circle_filled(dot, 6.0, color.gamma_multiply(0.15));
    p.circle_filled(dot, 3.0, color);
    p.text(
        pos2(rect.left() + 30.0, rect.top() + 16.0),
        Align2::LEFT_CENTER,
        title,
        semibold(13.5),
        color,
    );
    p.text(
        pos2(rect.left() + 30.0, rect.top() + 33.0),
        Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(12.0),
        skin().text_faint,
    );
    let inner = Rect::from_min_max(
        pos2(rect.center().x, rect.top()),
        pos2(rect.right() - 12.0, rect.bottom()),
    );
    // A child that does not advance the parent's cursor (the row is already allocated).
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right(&mut child);
    ui.add_space(2.0);
    resp
}

/// One window: its length, a fill bar and "used / allowed".
fn limit_row(ui: &mut Ui, t: &crate::i18n::Tr, w: &valtrix_pricecheck::ratelimit::WindowState) {
    let secs = w.window.as_secs();
    let span = if secs < 60 {
        fmt1(t.limits_secs_fmt, secs)
    } else if secs < 3600 {
        fmt1(t.econ_minutes_fmt, secs / 60)
    } else {
        fmt1(t.econ_hours_fmt, secs / 3600)
    };
    let share = w.used as f32 / w.allowed.max(1) as f32;
    let color = if w.used >= w.allowed {
        DANGER
    } else if share >= 0.5 {
        WARN
    } else {
        accent()
    };
    let resp = ui
        .horizontal(|ui| {
            ui.add_sized(
                [54.0, 18.0],
                egui::Label::new(RichText::new(span).size(12.0).color(skin().text_dim)),
            );
            let (rect, _) = ui.allocate_exact_size(vec2((ui.available_width() - 64.0).max(40.0), 6.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 3.0, skin().bg3);
            let mut fill = rect;
            fill.set_width(rect.width() * share.clamp(0.0, 1.0));
            if share > 0.0 {
                p.rect_filled(fill, 3.0, color);
            }
            ui.label(
                RichText::new(format!("{} / {}", w.used, w.allowed))
                    .size(12.0)
                    .monospace()
                    .color(if w.used >= w.allowed { DANGER } else { skin().text }),
            );
        })
        .response;
    let mut tip = fmt2(t.limits_row_tip_fmt, w.max, w.allowed);
    if w.foreign > 0 {
        tip = format!("{tip}\n{}", fmt1(t.limits_foreign_fmt, w.foreign));
    }
    resp.on_hover_text(tip);
}
