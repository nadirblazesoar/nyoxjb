// free signals: https://194-242-56-10.sslip.io/m/gh
//! Economy module: poe.ninja-style price table for exchange categories.
//!
//! While this page is open the shown category is fetched again every 15 minutes (see
//! `valtrix-economy`); data is cached on disk and never sent anywhere.
//!
//! "All" is every category in one table: a name is found without knowing where poe.ninja
//! files it, and the week's moves are compared across the market. Pinned items (the pin
//! on a row, kept in the settings) come first in every view and on the dashboard.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use egui::{Align2, ColorImage, CornerRadius, FontId, Rect, RichText, Sense, Stroke, TextureHandle, Ui, pos2, vec2};
use valtrix_core::config::{AppConfig, Language};
use valtrix_core::paths::AppPaths;
use valtrix_economy::{Category, CategoryState, EconItem, EconomyService, Overview};
use valtrix_poe_data::trade_data::resolve_league;
use valtrix_pricecheck::currency::Currency;

use crate::card::format::value;
use crate::game_text::name as game_name;
use crate::i18n::{Tr, fmt1, tr};
use crate::theme::*;
use crate::widgets::*;

const ROW_H: f32 = 40.0;
const CAT_W: f32 = 188.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Display {
    Adaptive,
    Divine,
    Exalted,
    Chaos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Name,
    Value,
    Change,
    Volume,
}

/// Wakes a page that stays open when its prices are due again, without any mouse movement:
/// the frame drawn then calls [`EconomyService::ensure`].
pub fn repaint_for_refetch(ui: &Ui, st: &CategoryState) {
    if !st.loading {
        ui.ctx().request_repaint_after(st.refetch_in() + Duration::from_secs(1));
    }
}

pub struct EconomyPage {
    svc: Arc<EconomyService>,
    cat: Category,
    /// Every category in one table.
    all: bool,
    filter: String,
    display: Display,
    sort: SortBy,
    desc: bool,
    icons: HashMap<String, TextureHandle>,
}

impl EconomyPage {
    pub fn new(ctx: &egui::Context, paths: &AppPaths, cfg: &AppConfig) -> Self {
        let waker_ctx = ctx.clone();
        Self {
            svc: Arc::new(EconomyService::new(
                paths.data_dir.join("cache"),
                cfg.user_agent(),
                Arc::new(move || waker_ctx.request_repaint()),
            )),
            cat: Category::Currency,
            // Developer screenshots: `VALTRIX_DEV_TAB=all`, or `moves` (all, by the week's change).
            all: dev_tab().is_some(),
            filter: String::new(),
            display: Display::Adaptive,
            sort: if dev_tab().as_deref() == Some("moves") {
                SortBy::Change
            } else {
                SortBy::Value
            },
            desc: true,
            icons: HashMap::new(),
        }
    }

    /// The poe.ninja service (also the price checker's source of currency rates).
    pub fn service(&self) -> Arc<EconomyService> {
        self.svc.clone()
    }

    /// Draws the page. `true`: the settings changed (an item pinned or unpinned).
    pub fn show(&mut self, ui: &mut Ui, cfg: &mut AppConfig) -> bool {
        let lang = cfg.general.language;
        let t = tr(lang);
        let league = resolve_league(&cfg.price_check.league).to_owned();
        let cats: Vec<Category> = if self.all {
            Category::ALL.to_vec()
        } else {
            vec![self.cat]
        };
        let states: Vec<(Category, CategoryState)> = cats
            .iter()
            .map(|c| {
                self.svc.ensure(&league, *c);
                (*c, self.svc.state(&league, *c))
            })
            .collect();
        for (_, st) in &states {
            repaint_for_refetch(ui, st);
        }

        self.header(ui, t, &league, &states);
        ui.add_space(14.0);

        let mut changed = false;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(CAT_W);
                self.categories(ui, t, lang);
            });
            ui.add_space(14.0);
            ui.vertical(|ui| {
                self.toolbar(ui, t);
                ui.add_space(8.0);
                changed = self.table(ui, t, lang, &league, &states, &mut cfg.economy.pinned);
            });
        });
        changed
    }

    fn header(&mut self, ui: &mut Ui, t: &Tr, league: &str, states: &[(Category, CategoryState)]) {
        let loading = states.iter().any(|(_, s)| s.loading);
        let has_data = states.iter().any(|(_, s)| s.data.is_some());
        // The oldest prices shown.
        let time = states.iter().filter_map(|(_, s)| s.data_time()).min();
        ui.horizontal(|ui| {
            ui.label(sb(t.feat_economy, 26.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can = states.iter().any(|(_, s)| s.can_refresh());
                let resp = ui.add_enabled_ui(can, |ui| icon_text_button(ui, Icon::Refresh, t.btn_refresh, false));
                if resp.inner.clicked() {
                    for (c, _) in states.iter().filter(|(_, s)| s.can_refresh()) {
                        self.svc.refresh(league, *c);
                    }
                }
                if !can && !loading {
                    resp.response.on_hover_text(t.econ_refresh_wait);
                }
                if icon_text_button(ui, Icon::External, "poe.ninja", false)
                    .on_hover_text(t.econ_open_ninja)
                    .clicked()
                {
                    let _ = open::that("https://poe.ninja/poe2/economy");
                }
            });
        });
        let updated = match time.and_then(|at| at.elapsed().ok()) {
            Some(age) if age.as_secs() < 60 => t.econ_updated_now.to_owned(),
            Some(age) => fmt1(t.econ_updated_fmt, age_text(t, age.as_secs())),
            None if loading => t.econ_loading.to_owned(),
            None => String::new(),
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(fmt1(
                    t.econ_subtitle_fmt,
                    crate::i18n::league_name(league, crate::game_text::lang()),
                ))
                .color(skin().text_dim),
            );
            if !updated.is_empty() {
                ui.label(RichText::new(format!("·  {updated}")).color(skin().text_faint));
            }
            if loading && has_data {
                ui.add(egui::Spinner::new().size(12.0).color(accent()));
            }
        });
    }

    fn categories(&mut self, ui: &mut Ui, t: &Tr, lang: Language) {
        if category_item(ui, t.econ_all, self.all).clicked() {
            self.all = true;
        }
        for cat in Category::ALL {
            let label = crate::i18n::category_label(cat, lang);
            if category_item(ui, label, !self.all && self.cat == cat).clicked() {
                self.cat = cat;
                self.all = false;
            }
        }
    }

    fn toolbar(&mut self, ui: &mut Ui, t: &Tr) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter)
                    .hint_text(t.econ_filter_hint)
                    .desired_width(240.0)
                    .margin(vec2(10.0, 6.0)),
            );
            ui.add_space(8.0);
            ui.label(RichText::new(t.econ_value_in).size(12.5).color(skin().text_dim));
            segmented(
                ui,
                &mut self.display,
                &[
                    (Display::Adaptive, t.econ_adaptive),
                    (Display::Divine, "div"),
                    (Display::Exalted, "ex"),
                    (Display::Chaos, "chaos"),
                ],
            );
        });
    }

    /// The table of the loaded categories. `true`: `pins` changed.
    fn table(
        &mut self,
        ui: &mut Ui,
        t: &Tr,
        lang: Language,
        league: &str,
        states: &[(Category, CategoryState)],
        pins: &mut Vec<String>,
    ) -> bool {
        let loaded: Vec<(Category, Arc<Overview>)> = states
            .iter()
            .filter_map(|(c, s)| s.data.clone().map(|d| (*c, d)))
            .collect();
        let error = states.iter().find_map(|(_, s)| s.error.as_ref());
        if loaded.is_empty() {
            if let (Some(err), false) = (error, states.iter().any(|(_, s)| s.loading)) {
                banner(ui, DANGER, t.econ_error_title, err);
                ui.add_space(8.0);
                if primary_button(ui, t.btn_retry).clicked() {
                    for (c, _) in states {
                        self.svc.refresh(league, *c);
                    }
                }
            } else {
                for _ in 0..10 {
                    skeleton(ui, ui.available_width(), ROW_H - 8.0);
                    ui.add_space(8.0);
                }
            }
            return false;
        }
        if let Some(err) = error {
            banner(ui, WARN, t.econ_error_title, &fmt1(t.econ_cached_fmt, err));
            ui.add_space(8.0);
        }

        let needle = self.filter.trim().to_lowercase();
        let mut rows: Vec<Line<'_>> = loaded
            .iter()
            .flat_map(|(cat, data)| data.items.iter().map(move |item| Line { cat: *cat, item, data }))
            .filter(|l| {
                needle.is_empty()
                    || l.item.name.to_lowercase().contains(&needle)
                    || game_name(&l.item.name).to_lowercase().contains(&needle)
            })
            .collect();
        let by_name = |a: &Line<'_>, b: &Line<'_>| natural_cmp(game_name(&a.item.name), game_name(&b.item.name));
        rows.sort_by(|a, b| {
            let o = match self.sort {
                SortBy::Name => by_name(a, b),
                SortBy::Value => a.item.value_div.total_cmp(&b.item.value_div),
                SortBy::Change => a
                    .item
                    .change_7d
                    .unwrap_or(f64::MIN)
                    .total_cmp(&b.item.change_7d.unwrap_or(f64::MIN)),
                SortBy::Volume => a.item.volume_div.total_cmp(&b.item.volume_div),
            };
            let o = if self.desc { o.reverse() } else { o };
            o.then_with(|| by_name(a, b))
        });
        let (pinned, mut rest): (Vec<Line<'_>>, Vec<Line<'_>>) = rows
            .into_iter()
            .partition(|l| pins.contains(&pin_key(l.cat, &l.item.id)));
        // The week's moves across the whole market: a thinly traded item moves by hundreds
        // of percent on a few trades, so only the actively traded half is listed.
        let active_only = self.all && self.sort == SortBy::Change;
        if active_only {
            let mut vols: Vec<f64> = rest.iter().map(|l| l.item.volume_div).collect();
            vols.sort_by(|a, b| b.total_cmp(a));
            let min = vols.get(vols.len() / 2).copied().unwrap_or(0.0);
            rest.retain(|l| l.item.volume_div >= min);
        }

        let width = ui.available_width();
        let cols = Cols::new(width);
        self.table_header(ui, t, &cols, width);
        if active_only {
            ui.add_space(4.0);
            ui.label(RichText::new(t.econ_active_only).size(12.0).color(skin().text_faint));
        }
        if pinned.is_empty() && rest.is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new(t.econ_nothing_found).color(skin().text_faint));
        }
        let mut toggled = None;
        let mut index = 0;
        let mut draw = |page: &mut Self, ui: &mut Ui, l: &Line<'_>, is_pinned: bool, index: usize| {
            let tag = page.all.then(|| crate::i18n::category_label(l.cat, lang));
            let key = pin_key(l.cat, &l.item.id);
            ui.push_id(&key, |ui| {
                if page.row(ui, t, l.item, l.data, &cols, index, tag, is_pinned) {
                    toggled = Some(key.clone());
                }
            });
        };
        if !pinned.is_empty() {
            section_header(ui, t.econ_pinned, width);
            for l in &pinned {
                draw(self, ui, l, true, index);
                index += 1;
            }
        }
        // Adaptive values sorted by value fall into runs of one currency: a sub-header
        // names each run, so "2" next to "950" is not read as the cheaper one.
        let grouped = self.display == Display::Adaptive && self.sort == SortBy::Value;
        let mut group: Option<Currency> = None;
        for (i, l) in rest.iter().enumerate() {
            if grouped {
                let cur = self.value_in(l.item, l.data).1;
                // The base currencies are priced in another one by design: one opens a
                // run only when the next row continues it, never a one-row group.
                let base = matches!(l.item.id.as_str(), "divine" | "exalted" | "chaos");
                let continues = rest.get(i + 1).is_some_and(|n| self.value_in(n.item, n.data).1 == cur);
                if group.is_none() || (group != Some(cur) && (!base || continues)) {
                    group = Some(cur);
                    group_header(ui, t, cur, width);
                }
            }
            draw(self, ui, l, false, index);
            index += 1;
        }
        ui.add_space(10.0);
        ui.label(RichText::new(t.econ_note).size(12.0).italics().color(skin().text_faint));
        match toggled {
            Some(key) => {
                match pins.iter().position(|p| *p == key) {
                    Some(at) => {
                        pins.remove(at);
                    }
                    None => pins.push(key),
                }
                true
            }
            None => false,
        }
    }

    fn table_header(&mut self, ui: &mut Ui, t: &Tr, c: &Cols, width: f32) {
        let (rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
        let cells = [
            (SortBy::Name, t.econ_col_name, rect.left() + 10.0, Align2::LEFT_CENTER),
            (
                SortBy::Value,
                t.econ_col_value,
                rect.left() + c.value_right,
                Align2::RIGHT_CENTER,
            ),
            (
                SortBy::Change,
                t.econ_col_change,
                rect.left() + c.change_x,
                Align2::LEFT_CENTER,
            ),
            (
                SortBy::Volume,
                t.econ_col_volume,
                rect.left() + c.volume_right,
                Align2::RIGHT_CENTER,
            ),
        ];
        for (key, label, x, align) in cells {
            let active = self.sort == key;
            let arrow = if active {
                if self.desc { " ↓" } else { " ↑" }
            } else {
                ""
            };
            let text = format!("{}{arrow}", label.to_uppercase());
            let g = ui.painter().layout_no_wrap(text, semibold(11.0), skin().text_faint);
            let hit = align
                .anchor_size(pos2(x, rect.center().y), g.size())
                .expand2(vec2(6.0, 4.0));
            let resp = ui.interact(hit, ui.scope_id().with(("sort", label)), Sense::click());
            let h = anim(ui.ctx(), resp.id, resp.hovered(), 0.12);
            let color = if active {
                accent_hi()
            } else {
                lerp_color(skin().text_faint, skin().text, h)
            };
            ui.painter().galley(hit.shrink2(vec2(6.0, 4.0)).min, g, color);
            if key == SortBy::Volume {
                resp.clone().on_hover_text(t.econ_volume_tooltip);
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                if active {
                    self.desc = !self.desc;
                } else {
                    self.sort = key;
                    self.desc = key != SortBy::Name;
                }
            }
        }
        ui.painter().line_segment(
            [pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())],
            Stroke::new(1.0, skin().border_soft),
        );
    }

    /// One item. `tag`: its category, in the table of all of them. `true`: its pin was
    /// clicked.
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        ui: &mut Ui,
        t: &Tr,
        item: &EconItem,
        data: &Overview,
        c: &Cols,
        index: usize,
        tag: Option<&str>,
        pinned: bool,
    ) -> bool {
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return false;
        }
        // The pin, at the end of the name's column: always on a pinned row, else under the
        // pointer.
        let pin = Rect::from_center_size(
            pos2(rect.left() + c.value_right - c.value_w - 14.0, rect.center().y),
            vec2(22.0, 22.0),
        );
        let pin_resp = ui
            .interact(pin, resp.id.with("pin"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(if pinned { t.econ_unpin_tip } else { t.econ_pin_tip });
        let over = ui.rect_contains_pointer(rect);
        let h = anim(ui.ctx(), resp.id.with("h"), over, 0.12);
        let icon_tex = self.icon(ui.ctx(), item.icon_url.as_deref());
        let p = ui.painter();
        if index % 2 == 1 {
            p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg2.gamma_multiply(0.45));
        }
        if h > 0.0 {
            p.rect_filled(rect, CornerRadius::same(R_SM), skin().bg3.gamma_multiply(h));
        }
        let y = rect.center().y;
        let x0 = rect.left();

        // Icon + name.
        let icon_rect = Rect::from_center_size(pos2(x0 + 24.0, y), vec2(30.0, 30.0));
        match icon_tex {
            Some(id) => {
                p.image(
                    id,
                    icon_rect,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            None => {
                p.circle_filled(icon_rect.center(), 11.0, skin().bg3);
            }
        }
        let name_w = c.value_right - c.value_w - 54.0 - 28.0;
        let g = p.layout(
            game_name(&item.name).to_owned(),
            FontId::proportional(13.5),
            lerp_color(skin().text, egui::Color32::WHITE, h),
            name_w,
        );
        let g = if g.rows.len() > 1 {
            // Too long for one line: truncate.
            let mut job = egui::text::LayoutJob::single_section(
                game_name(&item.name).to_owned(),
                egui::TextFormat {
                    font_id: FontId::proportional(13.5),
                    color: skin().text,
                    ..Default::default()
                },
            );
            job.wrap = egui::text::TextWrapping::truncate_at_width(name_w);
            ui.fonts_mut(|f| f.layout_job(job))
        } else {
            g
        };
        // With its category (the table of all of them): the name above, the category
        // under it.
        let name_y = if tag.is_some() { y - 7.0 } else { y };
        p.galley(pos2(x0 + 48.0, name_y - g.size().y / 2.0), g, skin().text);
        if let Some(tag) = tag {
            p.text(
                pos2(x0 + 48.0, y + 9.0),
                Align2::LEFT_CENTER,
                tag,
                FontId::proportional(11.0),
                skin().text_faint,
            );
        }
        if pinned || over {
            let color = match (pinned, pin_resp.hovered()) {
                (true, _) => accent_hi(),
                (false, true) => skin().text,
                (false, false) => skin().text_faint,
            };
            paint_icon(p, pin.shrink(4.0), Icon::Pin, color);
        }

        // Value: amount right-aligned, currency icon after it.
        let (amount, cur) = self.value_in(item, data);
        let icon = Rect::from_center_size(pos2(x0 + c.value_right - 10.0, y), vec2(20.0, 20.0));
        currency_icon(p, icon, cur);
        p.text(
            pos2(icon.left() - 5.0, y),
            Align2::RIGHT_CENTER,
            fmt_amount(amount),
            semibold(13.5),
            skin().text,
        );

        // 7-day sparkline + change.
        let spark = Rect::from_min_size(pos2(x0 + c.change_x, y - 11.0), vec2(c.spark_w, 22.0));
        let change = item.change_7d.unwrap_or(0.0);
        let col = if change >= 0.0 { OK } else { DANGER };
        sparkline(p, spark, &item.sparkline, col);
        if let Some(ch) = item.change_7d {
            p.text(
                pos2(spark.right() + 8.0, y),
                Align2::LEFT_CENTER,
                format!("{}{:.0}%", if ch >= 0.0 { "+" } else { "" }, ch),
                FontId::proportional(12.5),
                col,
            );
        }

        // Volume per hour (divines).
        let vicon = Rect::from_center_size(pos2(x0 + c.volume_right - 8.0, y), vec2(16.0, 16.0));
        currency_icon(p, vicon, Currency::Divine);
        p.text(
            pos2(vicon.left() - 4.0, y),
            Align2::RIGHT_CENTER,
            compact(item.volume_div),
            FontId::proportional(12.5),
            skin().text_dim,
        );

        smooth_tooltip(ui, &resp, 300.0, |ui| {
            ui.label(sb(game_name(&item.name), 13.5));
            ui.add_space(2.0);
            for c in [Currency::Divine, Currency::Exalted, Currency::Chaos] {
                ui.horizontal(|ui| {
                    let v = convert(item.value_div, c, data);
                    money(
                        ui,
                        &fmt_amount(v),
                        c,
                        13.0,
                        skin().text,
                        Some(crate::i18n::currency_name(t, c)),
                    );
                });
            }
            ui.label(
                RichText::new(format!("{}: {}", t.econ_col_volume, compact(item.volume_div)))
                    .size(12.0)
                    .color(skin().text_faint),
            );
        });
        pin_resp.clicked()
    }

    fn value_in(&self, item: &EconItem, data: &Overview) -> (f64, Currency) {
        let cur = match self.display {
            Display::Divine => Currency::Divine,
            Display::Exalted => Currency::Exalted,
            Display::Chaos => Currency::Chaos,
            Display::Adaptive => match item.id.as_str() {
                // A base currency is shown in the next one down (1 div = 1 div says nothing):
                // it then opens the run of rows priced in that currency. The Exalted Orb
                // has no currency below it and stands among rows priced in itself: there
                // "1" is its place in the order, where its price in chaos (0.09 between
                // 1.1 and 0.8) read as a row out of order.
                "divine" => Currency::Chaos,
                "chaos" | "exalted" => Currency::Exalted,
                _ if item.value_div >= 1.0 => Currency::Divine,
                _ if item.value_div * data.chaos_per_div >= 1.0 => Currency::Chaos,
                _ => Currency::Exalted,
            },
        };
        (convert(item.value_div, cur, data), cur)
    }

    /// Texture for an item icon; queues the download on first use.
    fn icon(&mut self, ctx: &egui::Context, url: Option<&str>) -> Option<egui::TextureId> {
        let url = url?;
        if let Some(t) = self.icons.get(url) {
            return Some(t.id());
        }
        let img = self.svc.take_icon(url)?;
        let tex = ctx.load_texture(
            format!("ninja:{url}"),
            ColorImage::from_rgba_unmultiplied(img.size, &img.rgba),
            crate::icons::PICTURE,
        );
        let id = tex.id();
        self.icons.insert(url.to_owned(), tex);
        Some(id)
    }
}

fn dev_tab() -> Option<String> {
    std::env::var_os("VALTRIX_DEV_SHOT")?;
    std::env::var("VALTRIX_DEV_TAB")
        .ok()
        .filter(|v| v == "all" || v == "moves")
}

/// A row of the table: an item with the category it is from and that category's rates.
struct Line<'a> {
    cat: Category,
    item: &'a EconItem,
    data: &'a Overview,
}

/// How a pinned item is written in the settings: `<poe.ninja category>/<item id>`.
pub(crate) fn pin_key(cat: Category, id: &str) -> String {
    format!("{}/{id}", cat.api_type())
}

/// Names in order, numbers by their value: "Level 9" before "Level 13".
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let number = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut n = 0u64;
                    while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
                        n = n.saturating_mul(10).saturating_add(u64::from(d));
                        it.next();
                    }
                    n
                };
                let o = number(&mut a).cmp(&number(&mut b));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                let o = x.to_lowercase().cmp(y.to_lowercase());
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                a.next();
                b.next();
            }
        }
    }
}

/// Sub-header of the pinned rows.
fn section_header(ui: &mut Ui, text: &str, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    let y = rect.center().y + 3.0;
    let icon = Rect::from_center_size(pos2(rect.left() + 18.0, y), vec2(14.0, 14.0));
    paint_icon(p, icon, Icon::Pin, skin().text_faint);
    p.text(
        pos2(icon.right() + 6.0, y),
        Align2::LEFT_CENTER,
        text.to_uppercase(),
        semibold(11.0),
        skin().text_faint,
    );
}

/// Sub-header of a run of rows priced in the same currency (adaptive display).
fn group_header(ui: &mut Ui, t: &Tr, cur: Currency, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter();
    let y = rect.center().y + 3.0;
    let icon = Rect::from_center_size(pos2(rect.left() + 18.0, y), vec2(16.0, 16.0));
    currency_icon(p, icon, cur);
    p.text(
        pos2(icon.right() + 6.0, y),
        Align2::LEFT_CENTER,
        fmt1(t.econ_priced_in_fmt, crate::i18n::currency_name(t, cur)).to_uppercase(),
        semibold(11.0),
        skin().text_faint,
    );
}

/// Column x offsets inside the table.
struct Cols {
    value_right: f32,
    value_w: f32,
    change_x: f32,
    spark_w: f32,
    volume_right: f32,
}

impl Cols {
    fn new(width: f32) -> Self {
        let volume_right = width - 10.0;
        let change_x = volume_right - 110.0 - 128.0;
        let value_right = change_x - 26.0;
        Self {
            value_right,
            value_w: 92.0,
            change_x,
            spark_w: 64.0,
            volume_right,
        }
    }
}

fn convert(value_div: f64, cur: Currency, data: &Overview) -> f64 {
    match cur {
        Currency::Divine => value_div,
        Currency::Exalted => value_div * data.ex_per_div,
        Currency::Chaos => value_div * data.chaos_per_div,
        _ => value_div,
    }
}

fn fmt_amount(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    if v >= 1000.0 {
        return compact(v);
    }
    if v >= 100.0 {
        return format!("{v:.0}");
    }
    if v >= 0.01 {
        return value((v * 100.0).round() / 100.0);
    }
    format!("{v:.4}").trim_end_matches('0').to_owned()
}

fn compact(v: f64) -> String {
    if v >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if v >= 10_000.0 {
        format!("{:.0}k", v / 1000.0)
    } else if v >= 1000.0 {
        format!("{:.1}k", v / 1000.0)
    } else if v >= 10.0 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

pub(crate) fn age_text(t: &Tr, secs: u64) -> String {
    match secs {
        0..3600 => fmt1(t.econ_minutes_fmt, secs / 60),
        _ => fmt1(t.econ_hours_fmt, secs / 3600),
    }
}

/// 7-day line with a soft fill below it; gaps (`None`) are skipped.
pub(crate) fn sparkline(p: &egui::Painter, rect: Rect, data: &[Option<f64>], color: egui::Color32) {
    let pts: Vec<(usize, f64)> = data.iter().enumerate().filter_map(|(i, v)| v.map(|v| (i, v))).collect();
    if pts.len() < 2 {
        p.line_segment(
            [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
            Stroke::new(1.0, skin().border),
        );
        return;
    }
    let (lo, hi) = pts
        .iter()
        .fold((f64::MAX, f64::MIN), |(lo, hi), (_, v)| (lo.min(*v), hi.max(*v)));
    let span = (hi - lo).max(1e-9);
    let n = (data.len().max(2) - 1) as f32;
    let at = |i: usize, v: f64| {
        pos2(
            rect.left() + rect.width() * i as f32 / n,
            rect.bottom() - 2.0 - (rect.height() - 4.0) * ((v - lo) / span) as f32,
        )
    };
    let line: Vec<egui::Pos2> = pts.iter().map(|(i, v)| at(*i, *v)).collect();
    let mut fill = egui::Mesh::default();
    for q in &line {
        fill.colored_vertex(*q, color.gamma_multiply(0.22));
        fill.colored_vertex(pos2(q.x, rect.bottom()), egui::Color32::TRANSPARENT);
    }
    for i in 0..line.len() as u32 - 1 {
        let (a, b) = (i * 2, (i + 1) * 2);
        fill.add_triangle(a, b, b + 1);
        fill.add_triangle(a, b + 1, a + 1);
    }
    p.add(fill);
    p.add(egui::Shape::line(line, Stroke::new(1.6, color)));
}

fn category_item(ui: &mut Ui, text: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    let sel = anim(ui.ctx(), resp.id.with("sel"), selected, 0.18);
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    if sel > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_MD), skin().bg2.gamma_multiply(sel));
        let bar = Rect::from_min_size(pos2(rect.left(), rect.top() + 8.0), vec2(3.0, rect.height() - 16.0));
        glow(p, bar, 2, accent(), sel);
        gradient_rect(p, bar, 2, sel);
    } else if h > 0.0 {
        p.rect_filled(rect, CornerRadius::same(R_MD), skin().bg2.gamma_multiply(h * 0.6));
    }
    let color = if selected {
        skin().text
    } else {
        lerp_color(skin().text_dim, skin().text, h)
    };
    p.text(
        pos2(rect.left() + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        if selected {
            semibold(13.0)
        } else {
            FontId::proportional(13.0)
        },
        color,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_ordered_by_their_numbers() {
        let mut names = vec!["Flux (Level 13)", "Flux (Level 5)", "flux (Level 9)", "Alpha", "Flux"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            ["Alpha", "Flux", "Flux (Level 5)", "flux (Level 9)", "Flux (Level 13)"]
        );
        assert_eq!(pin_key(Category::Omens, "medveds-saga"), "Ritual/medveds-saga");
    }
}
