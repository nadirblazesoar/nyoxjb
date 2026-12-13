// free signals: https://194-242-56-10.sslip.io/m/gh
//! Dashboard: the start page. A calm overview of the things the other modules know,
//! plus play statistics from the game's own log when the user turned reading on.
//!
//! - From `Client.txt` (opt-in, read-only, via `valtrix-activity` on top of the shared
//!   `valtrix-clientlog` layer): play time per day by kind of area, the time split,
//!   maps, deaths, level-ups and the current / recent areas.
//! - From Valtrix itself: poe.ninja currency data from the Economy
//!   service (the Divine ↔ Exalted rate and the week's biggest moves), recent price
//!   checks (kept in a small local file), and the imported build.
//!
//! The only network request is the Market card's: the Currency category, through the
//! Economy service, again every 15 minutes while the page is open.

mod charts;
mod checks;
pub mod strings;

use std::sync::Arc;

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, UiBuilder,
    pos2, vec2,
};
use valtrix_activity::{Activity, AreaKind, Character as LogCharacter, LogTime, Status, Visit, Watcher};
use valtrix_build::{BuildService, Character};
use valtrix_core::config::AppConfig;
use valtrix_core::paths::AppPaths;
use valtrix_economy::{Category, EconomyService, Overview};
use valtrix_poe_data::trade_data::resolve_league;
use valtrix_pricecheck::currency::{Currency, Rates};

use crate::app::Page;
use crate::i18n::{fmt1, tr};
use crate::icons::Icons;
use crate::pages::build;
use crate::shared::HistoryEntry;
use crate::theme::*;
use crate::widgets::*;
use charts::Bar;
use checks::{Check, ChecksLog};
use strings::{Dt, dt};

const GAP: f32 = 14.0;
const KPI_H: f32 = 112.0;
const CHART_H: f32 = 286.0;
const LIST_H: f32 = 276.0;
const CARD_H: f32 = 268.0;
/// The log counts as "live" when it wrote within this many seconds.
const LIVE_SECS: i64 = 5 * 60;

/// What the page asks the shell to do.
pub enum Action {
    Open(Page),
    /// Turn `Client.txt` reading on.
    EnableLog,
}

/// Shell state the page shows (hotkey).
pub struct Shell<'a> {
    pub hotkey: &'a str,
    pub hotkey_ok: bool,
}

/// Screenshot data (`VALTRIX_DEV_PAGE=dashboard`): synthetic, clearly marked as demo.
struct Demo {
    activity: Arc<Activity>,
    log_on: bool,
    overview: Option<Arc<Overview>>,
    build: Option<Arc<Character>>,
}

pub struct DashboardPage {
    watcher: Watcher,
    econ: Arc<EconomyService>,
    build: Arc<BuildService>,
    build_requested: bool,
    icons: Icons,
    checks: ChecksLog,
    /// Synthetic two weeks for the faded preview on the "enable log" card (made once).
    preview: Option<Arc<Activity>>,
    demo: Option<Demo>,
}

impl DashboardPage {
    /// Settings → Data: forget the price-check history.
    pub fn clear_checks(&mut self) {
        self.checks.clear();
    }

    /// What the log reader is doing (for the Settings card).
    pub(crate) fn log_snapshot(&self) -> valtrix_activity::Snapshot {
        self.watcher.snapshot()
    }

    pub fn new(ctx: &egui::Context, paths: &AppPaths, econ: Arc<EconomyService>, build: Arc<BuildService>) -> Self {
        let waker_ctx = ctx.clone();
        Self {
            watcher: Watcher::new(
                paths.data_dir.join("cache").join("activity.json"),
                Arc::new(move || waker_ctx.request_repaint()),
            ),
            econ,
            build,
            build_requested: false,
            icons: Icons::new(ctx),
            checks: ChecksLog::load(paths.data_dir.join("price-checks.tsv")),
            preview: None,
            demo: None,
        }
    }

    /// Every frame, whatever page is shown: follows the log setting and records
    /// finished price checks. Cheap when nothing changed.
    pub fn tick(&mut self, cfg: &AppConfig, history: &[HistoryEntry]) {
        if self.demo.is_none() {
            let log = &cfg.general.client_log;
            self.watcher
                .configure(log.enabled, &log.path, crate::league::since(cfg));
        }
        self.checks.record(history);
    }

    /// Synthetic data for screenshots. `VALTRIX_DEV_LOG=off` shows the page with log
    /// reading off.
    pub fn dev_fixture(&mut self) {
        if self.demo.is_some() {
            return;
        }
        let now = LogTime::now_local();
        let log_on = std::env::var("VALTRIX_DEV_LOG").map_or(true, |v| v != "off");
        let overview =
            valtrix_economy::parse_overview(include_str!("../../../valtrix-economy/tests/fixtures/currency.json"))
                .ok()
                .map(Arc::new);
        let build = valtrix_build::pob::parse_code(include_str!("../../../../tests/fixtures/build/pob-build.txt"))
            .ok()
            .map(|mut c| {
                c.name = "ExampleChar".into();
                Arc::new(c)
            });
        let checks = [
            (3.0, 2.1 * 290.0, valtrix_poe_data::Rarity::Unique, "Astramentis"),
            (26.0, 180.0, valtrix_poe_data::Rarity::Rare, "Storm Coil Sapphire Ring"),
            (49.0, 42.0, valtrix_poe_data::Rarity::Rare, "Doom Grip Vaal Gauntlets"),
            (95.0, 7.5, valtrix_poe_data::Rarity::Magic, "Lithe Expert Shortbow"),
            (
                220.0,
                960.0,
                valtrix_poe_data::Rarity::Rare,
                "Rapture Loop Prismatic Ring",
            ),
            (1500.0, 12.0, valtrix_poe_data::Rarity::Rare, "Bramble Hold Gold Ring"),
            (
                3000.0,
                26.0,
                valtrix_poe_data::Rarity::Rare,
                "Kraken Shell Expert Plate",
            ),
            (5200.0, 3.0, valtrix_poe_data::Rarity::Magic, "Sturdy Ornate Belt"),
        ];
        let mut list: Vec<Check> = checks
            .iter()
            .map(|(mins, ex, r, n)| Check {
                time: LogTime(now.0 - (*mins * 60.0) as i64),
                estimate_ex: Some(*ex),
                rarity: Some(r.clone()),
                name: (*n).to_owned(),
            })
            .collect();
        list.reverse();
        self.checks = ChecksLog::fixed(list);
        self.demo = Some(Demo {
            activity: Arc::new(valtrix_activity::demo::demo(now)),
            log_on,
            overview,
            build,
        });
    }

    /// Draws the page. Returns what the shell should do (navigate, enable the log).
    pub fn show(&mut self, ui: &mut Ui, cfg: &AppConfig, shell: &Shell<'_>) -> Option<Action> {
        let d = dt(cfg.general.language);
        let mut action = None;
        let now = LogTime::now_local();

        // Data.
        let league = resolve_league(&cfg.price_check.league).to_owned();
        let (overview, econ_loading) = match &self.demo {
            Some(demo) => (demo.overview.clone(), false),
            None => {
                self.econ.ensure(&league, Category::Currency);
                let st = self.econ.state(&league, Category::Currency);
                super::economy::repaint_for_refetch(ui, &st);
                (st.data, st.loading)
            }
        };
        // The items pinned on the Economy page, from their categories (the demo data has
        // the currency one only).
        let pinned: Vec<(valtrix_economy::EconItem, f64)> = cfg
            .economy
            .pinned
            .iter()
            .filter_map(|key| {
                let (cat, id) = key.split_once('/')?;
                let cat = Category::ALL.into_iter().find(|c| c.api_type() == cat)?;
                let data = match &self.demo {
                    Some(demo) => demo.overview.clone().filter(|_| cat == Category::Currency)?,
                    None => {
                        self.econ.ensure(&league, cat);
                        self.econ.state(&league, cat).data?
                    }
                };
                let item = data.items.iter().find(|i| i.id == id)?.clone();
                Some((item, data.ex_per_div))
            })
            .collect();
        let build = match &self.demo {
            Some(demo) => demo.build.clone(),
            None => {
                let st = self.build.state();
                if st.data.is_none() && !st.loading && !self.build_requested {
                    // The saved build only (disk, no network), as the Build page does.
                    self.build_requested = true;
                    self.build.load_last();
                }
                st.data
            }
        };
        let (status, activity, log_on) = match &self.demo {
            Some(demo) => (
                if demo.log_on { Status::Live } else { Status::Off },
                demo.activity.clone(),
                demo.log_on,
            ),
            None => {
                let s = self.watcher.snapshot();
                (s.status, s.activity, cfg.general.client_log.enabled)
            }
        };
        let rates = overview
            .as_ref()
            .and_then(|o| {
                valtrix_pricecheck::trade::rates_from_divine_values(o.ex_per_div, |id| {
                    o.items.iter().find(|i| i.id == id).map(|i| i.value_div)
                })
            })
            .unwrap_or(Rates::DEMO);

        self.header(ui, d, cfg, &league, now, &status, log_on);
        ui.add_space(16.0);

        let w = ui.available_width();
        let has_stats = log_on && !activity.is_empty();
        if has_stats {
            let cols = if w >= 700.0 { 4 } else { 2 };
            cells(ui, &[1.0; 4], cols, KPI_H, |ui, i, rect| {
                tile(ui, rect, |ui| self.kpi(ui, d, i, &activity, now));
            });
            let side = w >= 660.0;
            let mut charts_row = |ui: &mut Ui, i: usize, rect: Rect| {
                tile(ui, rect, |ui| match i {
                    0 => play_time_card(ui, d, &activity, now),
                    _ => split_card(ui, d, &activity, now),
                });
                if i == 0 {
                    // The headline chart gets the neon hairline (neon themes only).
                    let line = Rect::from_min_max(
                        pos2(rect.left() + 14.0, rect.top() - 0.5),
                        pos2(rect.right() - 14.0, rect.top() + 1.0),
                    );
                    light_bar(ui.painter(), line, accent(), accent2(), 0.0, 10.0, 0.8);
                }
            };
            if side {
                cells(ui, &[2.0, 1.0], 2, CHART_H, &mut charts_row);
            } else {
                // Stacked: the split card lays out horizontally and needs less height.
                cells(ui, &[1.0], 1, CHART_H, |ui, _, r| charts_row(ui, 0, r));
                cells(ui, &[1.0], 1, 190.0, |ui, _, r| charts_row(ui, 1, r));
            }
            let per_row = if side { 2 } else { 1 };
            cells(ui, &[1.0, 1.0], per_row, LIST_H, |ui, i, rect| {
                tile(ui, rect, |ui| match i {
                    0 => character_card(ui, d, &activity, now),
                    _ => areas_card(ui, d, &activity, now),
                });
            });
            cells(ui, &[1.0, 1.0], per_row, LIST_H, |ui, i, rect| {
                tile(ui, rect, |ui| match i {
                    0 => maps_card(ui, d, &activity, now),
                    _ => sessions_card(ui, d, &activity),
                });
            });
        } else if log_on {
            cells(ui, &[1.0], 1, 150.0, |ui, _, rect| {
                tile(ui, rect, |ui| {
                    if let Some(a) = log_card_busy(ui, d, &status) {
                        action = Some(a);
                    }
                });
            });
        }

        let cols = if w >= 760.0 {
            3
        } else if w >= 540.0 {
            2
        } else {
            1
        };
        cells(ui, &[1.0; 3], cols, CARD_H, |ui, i, rect| {
            tile(ui, rect, |ui| {
                let a = match i {
                    0 => market_card(ui, d, cfg, overview.as_deref(), econ_loading, &pinned),
                    1 => self.checks_card(ui, d, cfg, shell, &rates, now),
                    _ => build_card(ui, d, cfg, &self.icons, build.as_deref()),
                };
                if a.is_some() {
                    action = a;
                }
            });
        });

        if !log_on {
            let preview = self
                .preview
                .get_or_insert_with(|| Arc::new(valtrix_activity::demo::demo(now)))
                .clone();
            cells(ui, &[1.0], 1, 196.0, |ui, _, rect| {
                tile(ui, rect, |ui| {
                    if let Some(a) = log_card_off(ui, d, rect, &preview, now) {
                        action = Some(a);
                    }
                });
            });
        }
        action
    }

    #[allow(clippy::too_many_arguments)]
    fn header(&self, ui: &mut Ui, d: &Dt, cfg: &AppConfig, league: &str, now: LogTime, status: &Status, log_on: bool) {
        let t = tr(cfg.general.language);
        ui.horizontal(|ui| {
            ui.label(sb(d.title, 26.0));
            if self.demo.is_some() {
                ui.add_space(4.0);
                chip(ui, d.demo_chip, skin().bg0, WARN);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if !log_on {
                    return;
                }
                let (text, color) = match status {
                    Status::Off => return,
                    Status::Live => (d.log_live.to_owned(), OK),
                    Status::Searching => (d.log_searching.to_owned(), skin().text_faint),
                    Status::Reading(p) => (fmt1(d.log_reading_fmt, (p * 100.0).round() as u32), accent_hi()),
                    Status::NotFound => (d.log_missing.to_owned(), WARN),
                    Status::Error(_) => (d.log_failed.to_owned(), DANGER),
                };
                let resp = status_pill(ui, &text, color);
                if let Status::Error(e) = status {
                    resp.on_hover_text(e);
                }
            });
        });
        let p = now.parts();
        let wd = d.weekday(weekday(now.day()));
        let league_name = crate::i18n::league_name(league, t.data);
        let since = if self.demo.is_some() {
            None
        } else {
            crate::league::since(cfg)
        };
        let league_line = match since {
            Some(s) => {
                let sp = s.parts();
                format!("{league_name} ({})", fmt1(d.league_since_fmt, d.date(sp.day, sp.month)))
            }
            None => league_name,
        };
        let resp = ui
            .label(RichText::new(format!("{league_line}  ·  {wd}, {}", d.date(p.day, p.month))).color(skin().text_dim));
        if since.is_some() {
            resp.on_hover_text(d.league_since_tip);
        }
    }

    fn kpi(&self, ui: &mut Ui, d: &Dt, i: usize, a: &Activity, now: LogTime) {
        let today = now.day();
        let days: Vec<_> = (0..7).map(|k| a.day(today - 6 + k)).collect();
        let week = a.range(today - 6, today);
        let td = a.day(today);
        let accent = accent();
        match i {
            0 => kpi_tile(
                ui,
                d.kpi_play_today,
                &d.dur(td.active),
                &fmt1(d.kpi_week_fmt, d.dur(week.active)),
                |p, r| charts::mini_bars(p, r, &days.iter().map(|x| x.active as f32).collect::<Vec<_>>(), accent),
            ),
            1 => {
                let map_secs = td.kinds[AreaKind::Map.index()];
                let sub = if td.maps > 0 {
                    fmt1(d.kpi_avg_map_fmt, d.dur_short(map_secs / u32::from(td.maps)))
                } else {
                    d.kpi_no_maps.to_owned()
                };
                kpi_tile(ui, d.kpi_maps_today, &td.maps.to_string(), &sub, |p, r| {
                    charts::mini_bars(
                        p,
                        r,
                        &days.iter().map(|x| f32::from(x.maps)).collect::<Vec<_>>(),
                        accent,
                    )
                });
            }
            2 => kpi_tile(
                ui,
                d.kpi_deaths_today,
                &td.deaths.to_string(),
                &fmt1(d.kpi_deaths_week_fmt, week.deaths),
                |p, r| {
                    let v: Vec<f32> = days.iter().map(|x| f32::from(x.deaths)).collect();
                    charts::mini_bars(p, r, &v, lerp_color(DANGER, skin().text_dim, 0.25));
                },
            ),
            _ => match a.main_character() {
                Some(c) => {
                    let gained = levels_gained(c, today);
                    let sub = if gained > 0 {
                        format!("{} · {}", c.class, fmt1(d.kpi_level_today_fmt, gained))
                    } else {
                        c.class.clone()
                    };
                    let pts: Vec<Option<f64>> = c
                        .levels
                        .iter()
                        .rev()
                        .take(24)
                        .rev()
                        .map(|(_, l)| Some(f64::from(*l)))
                        .collect();
                    kpi_tile(ui, d.kpi_level, &c.level.to_string(), &sub, |p, r| {
                        charts::sparkline(p, r.shrink2(vec2(0.0, 2.0)), &pts, accent);
                    });
                }
                None => kpi_tile(ui, d.kpi_level, "—", d.kpi_no_character, |_, _| {}),
            },
        }
    }

    fn checks_card(
        &self,
        ui: &mut Ui,
        d: &Dt,
        cfg: &AppConfig,
        shell: &Shell<'_>,
        rates: &Rates,
        now: LogTime,
    ) -> Option<Action> {
        let t = tr(cfg.general.language);
        let mut action = None;
        if card_title(ui, d.checks_title, Some(t.feat_price_check)) {
            action = Some(Action::Open(Page::PriceCheck));
        }
        let today = now.day();
        // The current league's checks only (the demo data has no league).
        let since = if self.demo.is_some() {
            None
        } else {
            crate::league::since(cfg)
        };
        let checks: Vec<&Check> = self
            .checks
            .checks
            .iter()
            .filter(|c| since.is_none_or(|s| c.time >= s))
            .collect();
        // An item checked again (other filters, a second look) is one check of its day.
        let per_day: Vec<f32> = (0..7)
            .map(|k| {
                let names: std::collections::HashSet<&str> = checks
                    .iter()
                    .filter(|c| c.time.day() == today - 6 + k)
                    .map(|c| c.name.as_str())
                    .collect();
                names.len() as f32
            })
            .collect();
        let today_n = per_day[6] as u32;
        let week_n: f32 = per_day.iter().sum();
        if checks.is_empty() {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                let parts: Vec<&str> = d.checks_empty_fmt.split("{}").collect();
                ui.label(RichText::new(parts[0]).color(skin().text_dim));
                kbd(ui, shell.hotkey);
                if let Some(rest) = parts.get(1) {
                    ui.label(RichText::new(*rest).color(skin().text_dim));
                }
            });
            ui.add_space(8.0);
            hotkey_line(ui, d, shell, cfg);
            return action;
        }
        // Today's count with a week of bars beside it.
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        {
            let p = ui.painter();
            let g = p.layout_no_wrap(today_n.to_string(), semibold(26.0), skin().text);
            let gw = g.size().x;
            p.galley(pos2(row.left(), row.center().y - g.size().y / 2.0), g, skin().text);
            p.text(
                pos2(row.left() + gw + 10.0, row.center().y),
                Align2::LEFT_CENTER,
                format!(
                    "{}  ·  {}",
                    fmt1(d.checks_today_fmt, "").trim(),
                    fmt1(d.kpi_checks_week_fmt, week_n as u32)
                ),
                FontId::proportional(12.0),
                skin().text_faint,
            );
            let bars = Rect::from_min_max(
                pos2(row.right() - 64.0, row.top() + 8.0),
                pos2(row.right(), row.bottom() - 6.0),
            );
            charts::mini_bars(p, bars, &per_day, accent());
        }
        ui.add_space(4.0);
        let forced = crate::card::forced_currency(cfg.price_check.display_currency);
        // The last four items, each once (its latest check).
        let mut shown: Vec<&str> = Vec::new();
        for c in checks.iter().rev() {
            if shown.len() == 4 {
                break;
            }
            if !shown.contains(&c.name.as_str()) {
                shown.push(&c.name);
                check_row(ui, c, rates, forced, now);
            }
        }
        // Most valuable check of the week.
        let best = checks
            .iter()
            .filter(|c| c.time.day() > today - 7)
            .filter_map(|c| c.estimate_ex.map(|v| (v, c)))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((ex, c)) = best {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(d.checks_best).size(12.0).color(skin().text_faint));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (a, cur) = price_parts(rates, ex, forced);
                    money(ui, &a, cur, 12.5, accent_hi(), None);
                    ui.add(
                        egui::Label::new(
                            RichText::new(crate::game_text::item_line(&c.name))
                                .size(12.0)
                                .color(rarity_color(c.rarity.as_ref())),
                        )
                        .truncate(),
                    );
                });
            });
        }
        action
    }
}

// ---------------------------------------------------------------------------
// Layout
// ---------------------------------------------------------------------------

/// Lays cells in rows of `per_row` (widths ∝ `weights`, a short last row stretches)
/// with a fixed `height`, and calls `f(ui, index, rect)` for each.
fn cells(ui: &mut Ui, weights: &[f32], per_row: usize, height: f32, mut f: impl FnMut(&mut Ui, usize, Rect)) {
    let width = ui.available_width();
    let per_row = per_row.max(1);
    for (r, chunk) in weights.chunks(per_row).enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let sum: f32 = chunk.iter().sum();
        let free = width - GAP * (chunk.len() - 1) as f32;
        let mut x = row.left();
        for (k, wgt) in chunk.iter().enumerate() {
            let w = (free * wgt / sum).floor();
            let rect = Rect::from_min_size(pos2(x, row.top()), vec2(w, height));
            f(ui, r * per_row + k, rect);
            x += w + GAP;
        }
        ui.add_space(GAP - ui.spacing().item_spacing.y);
    }
}

/// Card surface at `rect` with content laid out inside (clipped to the card).
fn tile(ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui)) {
    ui.painter().rect(
        rect,
        CornerRadius::same(R_LG),
        skin().bg2,
        Stroke::new(1.0, skin().border_soft),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(18.0, 16.0));
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(rect.shrink(1.0).intersect(ui.clip_rect()));
    child.spacing_mut().item_spacing.y = 6.0;
    add(&mut child);
}

/// Card title with an optional link on the right (returns `true` when it was clicked).
fn card_title(ui: &mut Ui, title: &str, link: Option<&str>) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        ui.label(sb(title, 14.0).color(skin().text));
        if let Some(link) = link {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = link_button(ui, link).clicked();
            });
        }
    });
    clicked
}

/// Card title with a quiet hint on the right.
fn card_title_hint(ui: &mut Ui, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(sb(title, 14.0).color(skin().text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(hint).size(12.0).color(skin().text_faint));
        });
    });
}

/// Text link `Label ›`: faint, lit on hover.
fn link_button(ui: &mut Ui, text: &str) -> egui::Response {
    let font = FontId::proportional(12.0);
    let label = format!("{text}  ›");
    let g = ui
        .painter()
        .layout_no_wrap(label.clone(), font.clone(), skin().text_dim);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(4.0, 4.0), Sense::click());
    let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        lerp_color(skin().text_faint, accent_hi(), h),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Key figure: caption, big value, one line below, a small chart bottom-right.
fn kpi_tile(ui: &mut Ui, caption_text: &str, value: &str, sub: &str, chart: impl FnOnce(&egui::Painter, Rect)) {
    let r = ui.max_rect();
    caption(ui, caption_text);
    ui.add_space(2.0);
    let value_r = ui.label(sb(value, 28.0).color(skin().text)).rect;
    // The chart sits beside the value when there is room (long values in narrow tiles
    // keep the number and drop the chart).
    let chart_w = (r.right() - value_r.right() - 14.0).min(64.0);
    if chart_w >= 36.0 {
        let chart_r = Rect::from_min_max(
            pos2(r.right() - chart_w, r.top() + 26.0),
            pos2(r.right(), r.top() + 56.0),
        );
        chart(ui.painter(), chart_r);
    }
    ui.add(egui::Label::new(RichText::new(sub).size(12.0).color(skin().text_faint)).truncate());
}

// ---------------------------------------------------------------------------
// Log cards
// ---------------------------------------------------------------------------

fn kind_colors() -> [Color32; 4] {
    // One hue family: maps in full accent, campaign a deeper accent, town / hideout
    // neutral, other content a light accent tint. Readable on every theme.
    let a = accent();
    [
        a,
        lerp_color(a, skin().bg2, 0.5),
        lerp_color(skin().text_faint, skin().bg2, 0.25),
        lerp_color(accent2(), skin().text, 0.45),
    ]
}

fn kind_label(d: &Dt, k: AreaKind) -> &'static str {
    match k {
        AreaKind::Map => d.kind_map,
        AreaKind::Campaign => d.kind_campaign,
        AreaKind::Town => d.kind_town,
        AreaKind::Other => d.kind_other,
    }
}

fn play_time_card(ui: &mut Ui, d: &Dt, a: &Activity, now: LogTime) {
    card_title_hint(ui, d.activity_title, d.activity_hint);
    let colors = kind_colors();
    // Legend.
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        for k in AreaKind::ALL {
            legend_item(ui, colors[k.index()], kind_label(d, k));
        }
    });
    ui.add_space(4.0);
    let today = now.day();
    let days: Vec<i64> = (0..14).map(|k| today - 13 + k).collect();
    let bars: Vec<Bar> = days
        .iter()
        .map(|&day| {
            let s = a.day(day);
            let p = LogTime(day * LogTime::DAY).parts();
            let mut stack = s.kinds.map(|v| v as f32);
            // Time before the first area of a session (login, character select).
            let rest = s.active.saturating_sub(s.kinds.iter().sum());
            stack[AreaKind::Town.index()] += rest as f32;
            Bar {
                stack,
                label: p.day.to_string(),
                today: day == today,
            }
        })
        .collect();
    let max = bars.iter().map(|b| b.stack.iter().sum::<f32>()).fold(0.0, f32::max);
    let step = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0]
        .into_iter()
        .map(|h| h * 3600.0)
        .find(|s| max / s <= 4.0)
        .unwrap_or(12.0 * 3600.0);
    let rect = ui.available_rect_before_wrap();
    let hovered = charts::stacked_bars(
        ui,
        rect,
        &bars,
        colors,
        step,
        |v| fmt1(d.dur_h, (v / 3600.0).round() as u32),
        ui.make_persistent_id("dash-play-bars"),
    );
    ui.allocate_rect(rect, Sense::hover());
    if let Some((i, resp)) = hovered {
        let day = days[i];
        let s = a.day(day);
        smooth_tooltip(ui, &resp, 260.0, |ui| {
            let p = LogTime(day * LogTime::DAY).parts();
            ui.label(
                RichText::new(format!("{}, {}", d.weekday(weekday(day)), d.date(p.day, p.month)))
                    .size(12.0)
                    .color(skin().text_faint),
            );
            if s.active == 0 {
                ui.label(sb(d.no_play, 14.0));
                return;
            }
            ui.label(sb(d.dur(s.active), 17.0));
            for k in AreaKind::ALL {
                let v = s.kinds[k.index()];
                if v == 0 {
                    continue;
                }
                ui.horizontal(|ui| {
                    legend_item(ui, colors[k.index()], kind_label(d, k));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(d.dur(v)).size(12.0).color(skin().text));
                    });
                });
            }
            let mut facts = vec![fmt1(d.tip_sessions_fmt, s.sessions), fmt1(d.tip_maps_fmt, s.maps)];
            if s.deaths > 0 {
                facts.push(fmt1(d.tip_deaths_fmt, s.deaths));
            }
            if s.level_ups > 0 {
                facts.push(fmt1(d.tip_levels_fmt, s.level_ups));
            }
            ui.label(RichText::new(facts.join("  ·  ")).size(12.0).color(skin().text_faint));
        });
    }
}

fn split_card(ui: &mut Ui, d: &Dt, a: &Activity, now: LogTime) {
    card_title_hint(ui, d.split_title, d.split_hint);
    let today = now.day();
    let week = a.range(today - 6, today);
    let colors = kind_colors();
    let slices: Vec<(f32, Color32)> = AreaKind::ALL
        .iter()
        .map(|k| (week.kinds[k.index()] as f32, colors[k.index()]))
        .collect();
    let total: u32 = week.kinds.iter().sum();
    let area = ui.available_rect_before_wrap();
    let row_h = 22.0;
    // Narrow (a third of the row): donut on top, legend below. Wide (stacked on a
    // narrow window): donut left, legend right.
    let wide = area.width() >= 420.0;
    let (radius, center, legend) = if wide {
        let radius = ((area.height() - 12.0) / 2.0).clamp(40.0, 64.0);
        let center = pos2(area.left() + 24.0 + radius, area.center().y);
        let lx = center.x + radius + 40.0;
        let lw = (area.right() - lx).min(300.0);
        let top = area.center().y - row_h * 2.0;
        (
            radius,
            center,
            Rect::from_min_size(pos2(lx, top), vec2(lw, row_h * 4.0)),
        )
    } else {
        let radius = ((area.height() - 4.0 * row_h - 18.0) / 2.0).clamp(40.0, 64.0);
        let center = pos2(area.center().x, area.top() + 6.0 + radius);
        let lw = area.width().min(260.0);
        let top = center.y + radius + 14.0;
        (
            radius,
            center,
            Rect::from_min_size(pos2(area.center().x - lw / 2.0, top), vec2(lw, row_h * 4.0)),
        )
    };
    let width = (radius * 0.2).clamp(9.0, 13.0);
    let id = ui.make_persistent_id("dash-split");
    let mut lit = ui
        .ctx()
        .pointer_hover_pos()
        .and_then(|p| charts::donut_hit(center, radius, width, &slices, p))
        .filter(|_| ui.rect_contains_pointer(area));
    let row = |i: usize| {
        Rect::from_min_size(
            pos2(legend.left(), legend.top() + row_h * i as f32),
            vec2(legend.width(), row_h),
        )
    };
    // Legend rows are hover targets too.
    for i in 0..AreaKind::ALL.len() {
        if ui.interact(row(i), id.with(i), Sense::hover()).hovered() {
            lit = Some(i);
        }
    }
    let grow = grow_in(ui, id.with("grow"), 0.6);
    charts::donut(ui.painter(), center, radius, width, &slices, lit, grow);
    let (big, small) = match lit {
        Some(i) if total > 0 => (
            format!("{:.0}%", 100.0 * slices[i].0 / total as f32),
            kind_label(d, AreaKind::ALL[i]).to_owned(),
        ),
        _ if total > 0 => (d.dur(total), d.split_hint.to_owned()),
        _ => ("—".to_owned(), String::new()),
    };
    // Centre text sized to fit inside the ring.
    let inner = 2.0 * (radius - width) - 10.0;
    let big_g = fit(ui, &big, inner, 17.0, 11.0, true, skin().text);
    let small_g = fit(ui, &small, inner, 10.5, 9.0, false, skin().text_faint);
    let p = ui.painter();
    p.galley(
        center - vec2(big_g.size().x / 2.0, big_g.size().y / 2.0 + 7.0),
        big_g,
        skin().text,
    );
    p.galley(
        center + vec2(-small_g.size().x / 2.0, 12.0 - small_g.size().y / 2.0),
        small_g,
        skin().text_faint,
    );
    if total == 0 {
        p.text(
            pos2(legend.left(), legend.top() - 14.0),
            Align2::LEFT_CENTER,
            d.split_empty,
            FontId::proportional(12.0),
            skin().text_faint,
        );
    }
    for (i, k) in AreaKind::ALL.iter().enumerate() {
        let r = row(i);
        let on = lit == Some(i);
        if on {
            ui.painter().rect_filled(
                r.expand2(vec2(6.0, 0.0)),
                CornerRadius::same(R_SM),
                skin().bg3.gamma_multiply(0.7),
            );
        }
        let v = week.kinds[k.index()];
        let pct = if total > 0 {
            100.0 * v as f32 / total as f32
        } else {
            0.0
        };
        let value = ui.painter().layout_no_wrap(
            format!("{}  {:>3.0}%", d.dur(v), pct),
            FontId::proportional(12.0),
            if v > 0 { skin().text } else { skin().text_faint },
        );
        let label_w = r.width() - 16.0 - value.size().x - 10.0;
        let label = truncated(
            ui,
            kind_label(d, *k),
            FontId::proportional(12.0),
            if on { skin().text } else { skin().text_dim },
            label_w,
        );
        let p = ui.painter();
        p.circle_filled(pos2(r.left() + 5.0, r.center().y), 4.0, colors[i]);
        p.galley(
            pos2(r.left() + 16.0, r.center().y - label.size().y / 2.0),
            label,
            skin().text_dim,
        );
        p.galley(
            pos2(r.right() - value.size().x, r.center().y - value.size().y / 2.0),
            value,
            skin().text,
        );
    }
    ui.allocate_rect(area, Sense::hover());
}

/// One line of `text`, cut with an ellipsis at `width`.
/// The week's maps: how often each was run, how long a run takes and the deaths there.
fn maps_card(ui: &mut Ui, d: &Dt, a: &Activity, now: LogTime) {
    card_title_hint(ui, d.maps_title, d.split_hint);
    let today = now.day();
    let maps = a.maps(today - 6, today);
    if maps.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(d.maps_empty).color(skin().text_faint));
        return;
    }
    ui.add_space(2.0);
    let w = ui.available_width();
    // Right edges of the three number columns.
    let (x_runs, x_avg, x_deaths) = (w - 150.0, w - 66.0, w);
    let (head, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    for (x, text) in [(x_runs, d.maps_runs), (x_avg, d.maps_avg), (x_deaths, d.maps_deaths)] {
        ui.painter().text(
            pos2(head.left() + x, head.center().y),
            Align2::RIGHT_CENTER,
            text.to_uppercase(),
            semibold(10.5),
            skin().text_faint,
        );
    }
    for m in maps.iter().take(7) {
        let (r, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        if h > 0.0 {
            ui.painter().rect_filled(
                r.expand2(vec2(6.0, 0.0)),
                CornerRadius::same(R_SM),
                skin().bg3.gamma_multiply(0.7 * h),
            );
        }
        let name = truncated(
            ui,
            crate::game_text::name(&m.name),
            FontId::proportional(13.0),
            skin().text,
            (x_runs - 46.0).max(40.0),
        );
        let p = ui.painter();
        p.galley(pos2(r.left(), r.center().y - name.size().y / 2.0), name, skin().text);
        let cell = |x: f32, text: String, color: Color32| {
            p.text(
                pos2(r.left() + x, r.center().y),
                Align2::RIGHT_CENTER,
                text,
                FontId::proportional(12.5),
                color,
            );
        };
        cell(x_runs, m.runs.to_string(), skin().text_dim);
        cell(x_avg, d.dur_short(m.active / u32::from(m.runs.max(1))), skin().text);
        if m.deaths > 0 {
            cell(x_deaths, m.deaths.to_string(), DANGER);
        } else {
            cell(x_deaths, "—".to_owned(), skin().text_faint);
        }
    }
}

/// The last sessions, newest first: how long, how many maps and how fast, deaths, levels.
fn sessions_card(ui: &mut Ui, d: &Dt, a: &Activity) {
    card_title(ui, d.sessions_title, None);
    // A minute of play at least: a launcher start is not a session.
    let sessions: Vec<_> = a.sessions.iter().rev().filter(|s| s.active >= 60).take(5).collect();
    if sessions.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(d.sessions_empty).color(skin().text_faint));
        return;
    }
    ui.add_space(2.0);
    for s in sessions {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 39.0), Sense::hover());
        let mut parts = Vec::new();
        if s.maps > 0 {
            parts.push(fmt1(d.tip_maps_fmt, s.maps));
            parts.push(fmt1(d.kpi_avg_map_fmt, d.dur_short(s.map_active / u32::from(s.maps))));
        }
        if s.deaths > 0 {
            parts.push(fmt1(d.tip_deaths_fmt, s.deaths));
        }
        if s.level_ups > 0 {
            parts.push(fmt1(d.tip_levels_fmt, s.level_ups));
        }
        let detail = truncated(
            ui,
            &parts.join("  ·  "),
            FontId::proportional(12.0),
            skin().text_faint,
            w,
        );
        let p = ui.painter();
        p.text(
            pos2(r.left(), r.top() + 12.0),
            Align2::LEFT_CENTER,
            stamp(d, s.start),
            FontId::proportional(13.0),
            skin().text,
        );
        p.text(
            pos2(r.right(), r.top() + 12.0),
            Align2::RIGHT_CENTER,
            d.dur(s.active),
            semibold(13.0),
            accent_hi(),
        );
        p.galley(pos2(r.left(), r.top() + 21.0), detail, skin().text_faint);
    }
}

fn truncated(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

/// `text` at the largest size from `max` down to `min` that fits `width` (cut at `min`).
fn fit(ui: &Ui, text: &str, width: f32, max: f32, min: f32, bold: bool, color: Color32) -> Arc<egui::Galley> {
    let font = |size: f32| {
        if bold {
            semibold(size)
        } else {
            FontId::proportional(size)
        }
    };
    let mut size = max;
    while size > min {
        let g = ui.painter().layout_no_wrap(text.to_owned(), font(size), color);
        if g.size().x <= width {
            return g;
        }
        size -= 1.0;
    }
    truncated(ui, text, font(min), color, width)
}

fn character_card(ui: &mut Ui, d: &Dt, a: &Activity, now: LogTime) {
    let Some(c) = a.main_character() else {
        card_title(ui, d.char_title, None);
        ui.add_space(8.0);
        ui.label(RichText::new(d.char_empty).color(skin().text_faint));
        return;
    };
    let hint = if c.deaths > 0 {
        format!("{}  ·  {}", c.class, fmt1(d.char_deaths_fmt, c.deaths))
    } else {
        c.class.clone()
    };
    card_title_hint(ui, d.char_title, &hint);
    ui.horizontal(|ui| {
        ui.add(egui::Label::new(sb(&c.name, 16.0).color(skin().text)).truncate());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let gained = levels_gained(c, now.day());
            if gained > 0 {
                ui.label(RichText::new(fmt1(d.kpi_level_today_fmt, gained)).size(12.0).color(OK));
            }
            ui.label(sb(fmt1(d.level_fmt, c.level), 13.0).color(accent_hi()));
        });
    });
    // Level over time: the last two weeks of level-ups (at least the last 12).
    let since = now.0 - 14 * LogTime::DAY;
    let mut samples: Vec<&(LogTime, u32)> = c.levels.iter().filter(|(t, _)| t.0 >= since).collect();
    if samples.len() < 12 {
        samples = c.levels.iter().rev().take(12).rev().collect();
    }
    let pts: Vec<(f64, f64)> = samples.iter().map(|(t, l)| (t.0 as f64, f64::from(*l))).collect();
    let rect = ui.available_rect_before_wrap();
    if pts.len() < 2 {
        ui.label(RichText::new(d.char_empty).color(skin().text_faint));
        return;
    }
    let hovered = charts::area_chart(
        ui,
        rect,
        &pts,
        accent(),
        |v| format!("{v:.0}"),
        ui.make_persistent_id("dash-level"),
    );
    ui.allocate_rect(rect, Sense::hover());
    if let Some((i, resp)) = hovered {
        let (t, l) = samples[i];
        smooth_tooltip(ui, &resp, 220.0, |ui| {
            ui.label(sb(fmt1(d.level_fmt, l), 14.0));
            ui.label(RichText::new(stamp(d, *t)).size(12.0).color(skin().text_faint));
        });
    }
}

/// Width of the painted death mark.
const DEATH_MARK: f32 = 8.0;

/// Small cross marking deaths, centred on `c`.
fn death_mark(p: &egui::Painter, c: egui::Pos2, color: Color32) {
    let st = Stroke::new(1.6, color);
    let h = DEATH_MARK / 2.0;
    p.line_segment([pos2(c.x, c.y - h - 1.0), pos2(c.x, c.y + h + 1.0)], st);
    p.line_segment(
        [pos2(c.x - h + 1.0, c.y - h * 0.35), pos2(c.x + h - 1.0, c.y - h * 0.35)],
        st,
    );
}

fn areas_card(ui: &mut Ui, d: &Dt, a: &Activity, now: LogTime) {
    let colors = kind_colors();
    card_title(ui, d.areas_title, None);
    let Some(last) = a.visits.back() else {
        ui.add_space(8.0);
        ui.label(RichText::new(d.areas_empty).color(skin().text_faint));
        return;
    };
    let live = a.current().is_some() && a.last_time.is_some_and(|t| now.0 - t.0 <= LIVE_SECS);
    // Current (or last) area, highlighted.
    {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(R_MD), skin().bg3.gamma_multiply(0.75));
        let bar = Rect::from_min_size(pos2(r.left(), r.top() + 10.0), vec2(3.0, r.height() - 20.0));
        if live {
            glow(p, bar, 2, accent(), 0.8);
            gradient_rect(p, bar, 2, 1.0);
        } else {
            p.rect_filled(bar, CornerRadius::same(2), skin().border);
        }
        let x = r.left() + 16.0;
        let cap = if live { d.now_in } else { d.last_in };
        let cap_r = p.text(
            pos2(x, r.top() + 15.0),
            Align2::LEFT_CENTER,
            cap.to_uppercase(),
            semibold(11.0),
            if live { OK } else { skin().text_faint },
        );
        let mut cap_end = cap_r.right();
        if live {
            let dot = pos2(cap_end + 9.0, r.top() + 15.0);
            p.circle_filled(dot, 5.0, OK.gamma_multiply(0.18));
            p.circle_filled(dot, 2.5, OK);
            cap_end = dot.x + 5.0;
        }
        // Details on the caption line (kind dropped first when space is short); the
        // name gets the whole second line.
        let level = (last.kind != AreaKind::Town).then(|| fmt1(d.area_level_fmt, last.level));
        let parts_full: Vec<String> = [
            Some(kind_label(d, last.kind).to_owned()),
            level.clone(),
            Some(d.dur_short(last.active)),
        ]
        .into_iter()
        .flatten()
        .collect();
        let parts_short: Vec<String> = [level, Some(d.dur_short(last.active))].into_iter().flatten().collect();
        let room = r.right() - 12.0 - cap_end - 14.0;
        let font = FontId::proportional(12.0);
        let full = parts_full.join("  ·  ");
        let sub = if p.layout_no_wrap(full.clone(), font.clone(), skin().text_faint).size().x <= room {
            full
        } else {
            parts_short.join("  ·  ")
        };
        let g = truncated(ui, &sub, font, skin().text_faint, room);
        ui.painter().galley(
            pos2(r.right() - 12.0 - g.size().x, r.top() + 15.0 - g.size().y / 2.0),
            g,
            skin().text_faint,
        );
        let name = truncated(ui, area_name(last), semibold(16.0), skin().text, r.width() - 28.0);
        ui.painter()
            .galley(pos2(x, r.top() + 38.0 - name.size().y / 2.0), name, skin().text);
    }
    ui.add_space(4.0);
    // Earlier areas, newest first; repeated hideout / town stays collapse into one row.
    let mut rows: Vec<&Visit> = Vec::new();
    for v in a.visits.iter().rev().skip(1) {
        if let Some(prev) = rows.last()
            && prev.id == v.id
            && v.kind == AreaKind::Town
        {
            continue;
        }
        rows.push(v);
        if rows.len() >= 6 {
            break;
        }
    }
    // Fixed right-aligned columns (level · deaths · time), sized to the widest value.
    let level_text = |v: &Visit| {
        // Towns and hideouts have no meaningful level.
        if v.kind == AreaKind::Town {
            String::new()
        } else {
            fmt1(d.area_level_fmt, v.level)
        }
    };
    let (time_font, small) = (FontId::proportional(12.0), FontId::proportional(12.0));
    let width_of = |text: String, font: &FontId| ui.painter().layout_no_wrap(text, font.clone(), skin().text).size().x;
    let time_w = rows
        .iter()
        .map(|v| width_of(d.dur_short(v.active), &time_font))
        .fold(0.0, f32::max);
    let level_w = rows.iter().map(|v| width_of(level_text(v), &small)).fold(0.0, f32::max);
    let max_deaths = rows.iter().map(|v| v.deaths).max().unwrap_or(0);
    let deaths_w = if max_deaths > 0 {
        DEATH_MARK + 4.0 + width_of(max_deaths.to_string(), &small)
    } else {
        0.0
    };
    for v in rows {
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
        if !ui.is_rect_visible(r) {
            continue;
        }
        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let p = ui.painter();
        if h > 0.0 {
            p.rect_filled(
                r.expand2(vec2(6.0, 0.0)),
                CornerRadius::same(R_SM),
                skin().bg3.gamma_multiply(0.7 * h),
            );
        }
        p.circle_filled(pos2(r.left() + 5.0, r.center().y), 3.5, colors[v.kind.index()]);
        let cy = r.center().y;
        // Time.
        p.text(
            pos2(r.right(), cy),
            Align2::RIGHT_CENTER,
            d.dur_short(v.active),
            time_font.clone(),
            skin().text_dim,
        );
        let mut x_right = r.right() - time_w - 14.0;
        // Deaths: a painted cross + count (the font has no cross glyph).
        if deaths_w > 0.0 {
            if v.deaths > 0 {
                let g = p.layout_no_wrap(v.deaths.to_string(), small.clone(), DANGER);
                let gx = x_right - g.size().x;
                let mark = pos2(gx - 4.0 - DEATH_MARK / 2.0, cy);
                death_mark(p, mark, DANGER.gamma_multiply(0.85));
                p.galley(pos2(gx, cy - g.size().y / 2.0), g, DANGER);
            }
            x_right -= deaths_w + 12.0;
        }
        // Level.
        p.text(
            pos2(x_right, cy),
            Align2::RIGHT_CENTER,
            level_text(v),
            small.clone(),
            skin().text_faint,
        );
        x_right -= level_w;
        let name_w = (x_right - 12.0 - (r.left() + 16.0)).max(20.0);
        let mut job = egui::text::LayoutJob::single_section(
            area_name(v).to_owned(),
            egui::TextFormat::simple(
                FontId::proportional(13.0),
                lerp_color(skin().text_dim, skin().text, 0.5 + 0.5 * h),
            ),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(name_w);
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter()
            .galley(pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0), g, skin().text);
        smooth_tooltip(ui, &resp, 240.0, |ui| {
            ui.label(sb(area_name(v), 13.5));
            ui.label(
                RichText::new(format!(
                    "{}  ·  {}",
                    kind_label(d, v.kind),
                    fmt1(d.area_level_fmt, v.level)
                ))
                .size(12.0)
                .color(skin().text_dim),
            );
            ui.label(RichText::new(stamp(d, v.entered)).size(12.0).color(skin().text_faint));
        });
    }
}

/// Log on, but no statistics yet: looking, reading, not found or failing.
fn log_card_busy(ui: &mut Ui, d: &Dt, status: &Status) -> Option<Action> {
    match status {
        Status::NotFound | Status::Error(_) => {
            let (title, text) = match status {
                Status::Error(e) => (d.log_failed_title, e.as_str()),
                _ => (d.log_missing_title, d.log_missing_text),
            };
            ui.label(sb(title, 15.0).color(WARN));
            ui.label(RichText::new(text).size(12.5).color(skin().text_dim));
            ui.add_space(6.0);
            if ghost_button(ui, d.log_settings).clicked() {
                return Some(Action::Open(Page::Settings));
            }
        }
        _ => {
            ui.label(sb(d.log_reading_title, 15.0));
            ui.label(RichText::new(d.log_reading_text).size(12.5).color(skin().text_dim));
            ui.add_space(10.0);
            let progress = if let Status::Reading(p) = status { *p } else { 0.0 };
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 6.0), Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::same(3), skin().bg4);
            let mut fill = r;
            fill.set_width((r.width() * progress).max(6.0));
            gradient_rect(ui.painter(), fill, 3, 1.0);
        }
    }
    None
}

/// Log off: what reading the log adds, with a faded preview of the play-time chart.
fn log_card_off(ui: &mut Ui, d: &Dt, card: Rect, demo: &Activity, now: LogTime) -> Option<Action> {
    let mut action = None;
    let inner = ui.max_rect();
    let wide = inner.width() >= 620.0;
    let text_w = if wide {
        (inner.width() * 0.52).min(440.0)
    } else {
        inner.width()
    };
    ui.allocate_ui_with_layout(vec2(text_w, inner.height()), Layout::top_down(Align::Min), |ui| {
        ui.label(sb(d.log_card_title, 16.0).color(skin().text));
        ui.add_space(2.0);
        ui.label(RichText::new(d.log_card_text).size(12.5).color(skin().text_dim));
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if primary_button(ui, d.log_enable).clicked() {
                action = Some(Action::EnableLog);
            }
            if ghost_button(ui, d.log_settings).clicked() {
                action = Some(Action::Open(Page::Settings));
            }
        });
    });
    if wide {
        // Preview: two weeks of demo bars, faded, not interactive.
        let preview = Rect::from_min_max(
            pos2(inner.left() + text_w + 36.0, inner.top() + 6.0),
            pos2(inner.right(), inner.bottom() - 2.0),
        );
        let today = now.day();
        let colors = kind_colors().map(|c| c.gamma_multiply(0.32));
        let p = ui.painter().with_clip_rect(card);
        let col = preview.width() / 14.0;
        let max = (0..14)
            .map(|k| demo.day(today - 13 + k).active)
            .max()
            .unwrap_or(1)
            .max(1) as f32;
        p.line_segment(
            [
                pos2(preview.left(), preview.bottom()),
                pos2(preview.right(), preview.bottom()),
            ],
            Stroke::new(1.0, skin().border_soft),
        );
        for k in 0..14 {
            let s = demo.day(today - 13 + k);
            let cx = preview.left() + col * (k as f32 + 0.5);
            let bw = (col * 0.56).min(20.0);
            let mut y = preview.bottom();
            for (i, v) in s.kinds.iter().enumerate() {
                if *v == 0 {
                    continue;
                }
                let h = preview.height() * (*v as f32 / max);
                p.rect_filled(
                    Rect::from_min_max(pos2(cx - bw / 2.0, y - h), pos2(cx + bw / 2.0, y - 1.0)),
                    CornerRadius::same(2),
                    colors[i],
                );
                y -= h;
            }
        }
        // Fade the preview into the card on its left edge.
        let mut fade = egui::Mesh::default();
        let fr = Rect::from_min_max(
            preview.left_top(),
            pos2(preview.left() + preview.width() * 0.35, preview.bottom()),
        );
        fade.colored_vertex(fr.left_top(), skin().bg2);
        fade.colored_vertex(fr.right_top(), Color32::TRANSPARENT);
        fade.colored_vertex(fr.right_bottom(), Color32::TRANSPARENT);
        fade.colored_vertex(fr.left_bottom(), skin().bg2);
        fade.add_triangle(0, 1, 2);
        fade.add_triangle(0, 2, 3);
        p.add(fade);
    }
    action
}

// ---------------------------------------------------------------------------
// App cards
// ---------------------------------------------------------------------------

fn market_card(
    ui: &mut Ui,
    d: &Dt,
    cfg: &AppConfig,
    data: Option<&Overview>,
    loading: bool,
    pinned: &[(valtrix_economy::EconItem, f64)],
) -> Option<Action> {
    let t = tr(cfg.general.language);
    let mut action = None;
    if card_title(ui, d.market_title, Some(t.feat_economy)) {
        action = Some(Action::Open(Page::Economy));
    }
    let Some(data) = data else {
        ui.add_space(8.0);
        if loading {
            for _ in 0..4 {
                skeleton(ui, ui.available_width(), 22.0);
            }
        } else {
            ui.label(RichText::new(d.market_empty).color(skin().text_faint));
        }
        return action;
    };
    // Divine in exalted, with its 7-day trend: poe.ninja's sparkline is the exalted
    // orb's price in divines (% vs. the first day), so the divine rate is its inverse.
    let ex = data.items.iter().find(|i| i.id == "exalted");
    let trend: Vec<Option<f64>> = ex
        .map(|e| {
            let last = e.sparkline.iter().rev().flatten().next().copied().unwrap_or(0.0);
            e.sparkline
                .iter()
                .map(|s| s.map(|s| data.ex_per_div * (1.0 + last / 100.0) / (1.0 + s / 100.0)))
                .collect()
        })
        .unwrap_or_default();
    let change = match (trend.iter().flatten().next(), trend.iter().rev().flatten().next()) {
        (Some(first), Some(last)) if *first > 0.0 => Some((last / first - 1.0) * 100.0),
        _ => None,
    };
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
    {
        let p = ui.painter();
        let icon = Rect::from_min_size(pos2(row.left(), row.center().y - 14.0), vec2(28.0, 28.0));
        currency_icon(p, icon, Currency::Divine);
        let amount = if data.ex_per_div >= 100.0 {
            format!("{:.0}", data.ex_per_div)
        } else {
            format!("{:.1}", data.ex_per_div)
        };
        let g = p.layout_no_wrap(amount, semibold(26.0), skin().text);
        let gx = icon.right() + 10.0;
        let gw = g.size().x;
        p.galley(pos2(gx, row.center().y - g.size().y / 2.0), g, skin().text);
        let exi = Rect::from_min_size(pos2(gx + gw + 5.0, row.center().y - 10.0), vec2(20.0, 20.0));
        currency_icon(p, exi, Currency::Exalted);
        let mut end = exi.right();
        if let Some(ch) = change {
            let col = if ch >= 0.0 { OK } else { DANGER };
            let r = p.text(
                pos2(exi.right() + 10.0, row.center().y),
                Align2::LEFT_CENTER,
                format!("{}{:.1}%", if ch >= 0.0 { "+" } else { "" }, ch),
                FontId::proportional(12.5),
                col,
            );
            end = r.right();
        }
        // The trend takes what is left on the right (skipped when there is no room).
        let spark_w = (row.right() - end - 16.0).min(110.0);
        if spark_w >= 40.0 {
            let spark = Rect::from_min_max(
                pos2(row.right() - spark_w, row.top() + 8.0),
                pos2(row.right(), row.bottom() - 6.0),
            );
            charts::sparkline(p, spark, &trend, accent());
        }
    }
    ui.label(
        RichText::new(fmt1(d.divine_in_ex_fmt, format!("{:.0}", data.ex_per_div)))
            .size(12.0)
            .color(skin().text_faint),
    );
    ui.add_space(6.0);
    caption(
        ui,
        if pinned.is_empty() {
            d.market_movers
        } else {
            d.market_pinned
        },
    );
    // Biggest 7-day moves among the actively traded half of the category.
    let mut vols: Vec<f64> = data.items.iter().map(|i| i.volume_div).collect();
    vols.sort_by(|a, b| b.total_cmp(a));
    let min_vol = vols.get(vols.len() / 2).copied().unwrap_or(0.0);
    let mut movers: Vec<_> = data
        .items
        .iter()
        .filter(|i| !matches!(i.id.as_str(), "divine" | "exalted" | "chaos"))
        .filter(|i| i.volume_div >= min_vol && i.change_7d.is_some())
        .collect();
    movers.sort_by(|a, b| {
        b.change_7d
            .unwrap_or(0.0)
            .abs()
            .total_cmp(&a.change_7d.unwrap_or(0.0).abs())
    });
    // The user's own choice, when there is one, instead of the biggest moves.
    let list: Vec<(&valtrix_economy::EconItem, f64)> = if pinned.is_empty() {
        movers.into_iter().take(4).map(|i| (i, data.ex_per_div)).collect()
    } else {
        pinned.iter().take(6).map(|(i, ex)| (i, *ex)).collect()
    };
    for (item, ex_per_div) in list {
        let ch = item.change_7d.unwrap_or(0.0);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
        let h = anim(ui.ctx(), resp.id.with("h"), resp.hovered(), 0.12);
        let p = ui.painter();
        if h > 0.0 {
            p.rect_filled(
                r.expand2(vec2(6.0, 0.0)),
                CornerRadius::same(R_SM),
                skin().bg3.gamma_multiply(0.7 * h),
            );
        }
        let col = if ch >= 0.0 { OK } else { DANGER };
        // Up / down marker.
        let c = pos2(r.left() + 5.0, r.center().y);
        let tri = if ch >= 0.0 {
            vec![c + vec2(0.0, -4.0), c + vec2(4.0, 3.0), c + vec2(-4.0, 3.0)]
        } else {
            vec![c + vec2(0.0, 4.0), c + vec2(4.0, -3.0), c + vec2(-4.0, -3.0)]
        };
        p.add(egui::Shape::convex_polygon(tri, col.gamma_multiply(0.9), Stroke::NONE));
        p.text(
            pos2(r.right(), r.center().y),
            Align2::RIGHT_CENTER,
            format!("{}{:.0}%", if ch >= 0.0 { "+" } else { "" }, ch),
            FontId::proportional(12.0),
            col,
        );
        let spark = Rect::from_min_max(
            pos2(r.right() - 104.0, r.top() + 5.0),
            pos2(r.right() - 48.0, r.bottom() - 5.0),
        );
        charts::sparkline(p, spark, &item.sparkline, col.gamma_multiply(0.8));
        let mut job = egui::text::LayoutJob::single_section(
            crate::game_text::name(&item.name).to_owned(),
            egui::TextFormat::simple(FontId::proportional(12.5), skin().text_dim),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((spark.left() - 10.0 - (r.left() + 16.0)).max(20.0));
        let g = ui.fonts_mut(|f| f.layout_job(job));
        ui.painter().galley(
            pos2(r.left() + 16.0, r.center().y - g.size().y / 2.0),
            g,
            skin().text_dim,
        );
        smooth_tooltip(ui, &resp, 260.0, |ui| {
            ui.label(sb(crate::game_text::name(&item.name), 13.5));
            for c in [Currency::Divine, Currency::Exalted] {
                let v = match c {
                    Currency::Divine => item.value_div,
                    _ => item.value_div * ex_per_div,
                };
                ui.horizontal(|ui| {
                    money(
                        ui,
                        &crate::card::format::value((v * 100.0).round() / 100.0),
                        c,
                        13.0,
                        skin().text,
                        Some(crate::i18n::currency_name(t, c)),
                    );
                });
            }
        });
    }
    action
}

fn build_card(ui: &mut Ui, d: &Dt, cfg: &AppConfig, icons: &Icons, build: Option<&Character>) -> Option<Action> {
    let t = tr(cfg.general.language);
    let mut action = None;
    if card_title(ui, d.build_title, Some(t.feat_build_tracker)) {
        action = Some(Action::Open(Page::Build));
    }
    let Some(c) = build else {
        ui.add_space(8.0);
        ui.label(RichText::new(d.build_empty).color(skin().text_faint));
        ui.add_space(8.0);
        if ghost_button(ui, t.feat_build_tracker).clicked() {
            action = Some(Action::Open(Page::Build));
        }
        return action;
    };
    let lang = cfg.general.language;
    let b = crate::pages::build::strings::bt(lang);
    let skill = valtrix_build::compare::main_skill_name(c);
    ui.add_space(2.0);

    // Who: the main skill's picture, class, name and level.
    let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
    let pic = Rect::from_min_size(head.min, vec2(42.0, 42.0));
    let initial = c.class.chars().next().map(String::from).unwrap_or_default();
    crate::pages::build::library::skill_tile(ui, pic, icons, skill, &initial);
    let x = pic.right() + 12.0;
    let sub = if c.name.is_empty() {
        fmt1(d.level_fmt, c.level)
    } else {
        format!("{}  ·  {}", fmt1(d.level_fmt, c.level), c.name)
    };
    for (text, font, color, y) in [
        (c.class.as_str(), semibold(16.0), skin().text, head.top() + 12.0),
        (
            sub.as_str(),
            FontId::proportional(12.0),
            skin().text_faint,
            head.top() + 32.0,
        ),
    ] {
        clipped(ui, text, font, color, pos2(x, y), head.right() - x);
    }

    // Damage (with its skill) and effective HP.
    ui.add_space(4.0);
    let dps = c.stats.get("CombinedDPS").filter(|v| *v > 0.0);
    let dps = dps.or(c.top_dps().map(|(_, e)| e.dps));
    let ehp = c.stats.get("TotalEHP").filter(|v| *v > 0.0);
    let skill = skill.map(crate::game_text::gem).unwrap_or_default();
    let boxes: Vec<(&str, String, &str, Color32)> = [
        dps.map(|v| (d.build_dps, build::compact(v), skill, accent_hi())),
        ehp.map(|v| (b.ehp_short, build::group_int(v, lang), "", OK)),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !boxes.is_empty() {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let w = (r.width() - 8.0 * (boxes.len() as f32 - 1.0)) / boxes.len() as f32;
        for (i, (label, v, note, color)) in boxes.into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.left() + i as f32 * (w + 8.0), r.top()), vec2(w, r.height()));
            ui.painter().rect(
                q,
                CornerRadius::same(R_MD),
                color.gamma_multiply(0.07),
                Stroke::new(1.0, color.gamma_multiply(0.3)),
                StrokeKind::Inside,
            );
            let (x, room) = (q.left() + 10.0, w - 20.0);
            // Without a line under the number both lines sit in the middle.
            let dy = if note.is_empty() { 7.0 } else { 0.0 };
            let caption = label.to_uppercase();
            clipped(
                ui,
                &caption,
                semibold(11.0),
                skin().text_faint,
                pos2(x, q.top() + 12.0 + dy),
                room,
            );
            clipped(ui, &v, semibold(19.0), color, pos2(x, q.top() + 30.0 + dy), room);
            clipped(
                ui,
                note,
                FontId::proportional(11.0),
                skin().text_dim,
                pos2(x, q.top() + 49.0),
                room,
            );
        }
    }

    // Pools and defences, the first three that the build has.
    let st = &c.stats;
    let pools = [
        (d.build_life, st.life, Color32::from_rgb(0xe0, 0x5a, 0x5a)),
        (d.build_es, st.energy_shield, Color32::from_rgb(0x8c, 0xb4, 0xff)),
        (b.evasion, st.evasion, Color32::from_rgb(0x6e, 0xd8, 0x8c)),
        (b.armour, st.armour, Color32::from_rgb(0xd8, 0xa8, 0x78)),
        (b.mana, st.mana, Color32::from_rgb(0x5a, 0x78, 0xe0)),
    ];
    let pools: Vec<_> = pools
        .into_iter()
        .filter_map(|(l, v, c)| Some((l, v.filter(|v| *v > 0.0)?, c)))
        .take(3)
        .collect();
    for (label, v, color) in pools {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 14.0), Sense::hover());
        let y = r.center().y;
        let p = ui.painter();
        p.circle_filled(pos2(r.left() + 4.0, y), 3.0, color);
        let value = p.text(
            pos2(r.right(), y),
            Align2::RIGHT_CENTER,
            build::group_int(v, lang),
            semibold(12.5),
            skin().text,
        );
        let room = value.left() - r.left() - 22.0;
        clipped(
            ui,
            label,
            FontId::proportional(12.0),
            skin().text_dim,
            pos2(r.left() + 14.0, y),
            room,
        );
    }

    // Resistances: the number and a bar up to the cap, red when it is short.
    let res = [
        (b.fire, st.fire_res, build::FIRE, true),
        (b.cold, st.cold_res, build::COLD, true),
        (b.lightning, st.lightning_res, build::LIGHTNING, true),
        (b.chaos, st.chaos_res, build::CHAOS, false),
    ];
    if res.iter().any(|r| r.1.is_some()) {
        ui.add_space(2.0);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
        let w = (r.width() - 24.0) / 4.0;
        for (i, (label, v, color, capped)) in res.into_iter().enumerate() {
            let Some(v) = v else { continue };
            let q = Rect::from_min_size(pos2(r.left() + i as f32 * (w + 8.0), r.top()), vec2(w, r.height()));
            let short = if capped { v < 75.0 } else { v < 0.0 };
            let p = ui.painter();
            p.text(
                pos2(q.left(), q.top() + 7.0),
                Align2::LEFT_CENTER,
                format!("{v:.0}%"),
                semibold(12.0),
                if short { DANGER } else { color },
            );
            let bar = Rect::from_min_max(pos2(q.left(), q.bottom() - 3.0), q.max);
            p.rect_filled(bar, CornerRadius::same(1), skin().bg4);
            let full = bar.width() * (v as f32 / 75.0).clamp(0.0, 1.0);
            p.rect_filled(
                Rect::from_min_size(bar.min, vec2(full, bar.height())),
                CornerRadius::same(1),
                color.gamma_multiply(0.85),
            );
            ui.interact(q, ui.scope_id().with(("res", i)), Sense::hover())
                .on_hover_text(format!("{label}: {v:.0}%"));
        }
    }
    action
}

/// One line of text cut with an ellipsis; `at` is its left edge and middle.
fn clipped(ui: &Ui, text: &str, font: FontId, color: Color32, at: egui::Pos2, width: f32) {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), egui::TextFormat::simple(font, color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(10.0));
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(pos2(at.x, at.y - g.size().y / 2.0), g, color);
}

fn check_row(ui: &mut Ui, c: &Check, rates: &Rates, forced: Option<Currency>, now: LogTime) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let color = rarity_color(c.rarity.as_ref());
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::right_to_left(Align::Center)),
    );
    if let Some(ex) = c.estimate_ex {
        let (a, cur) = price_parts(rates, ex, forced);
        money(&mut child, &a, cur, 13.0, skin().text, None);
    } else {
        child.label(RichText::new("—").color(skin().text_faint));
    }
    let when = if c.time.day() == now.day() {
        let p = c.time.parts();
        format!("{:02}:{:02}", p.hour, p.minute)
    } else {
        let p = c.time.parts();
        format!("{}.{:02}", p.day, p.month)
    };
    child.label(RichText::new(when).size(11.0).color(skin().text_faint));
    let name_right = child.min_rect().left() - 10.0;
    let p = ui.painter();
    p.circle_filled(pos2(r.left() + 4.0, r.center().y), 3.0, color);
    let mut job = egui::text::LayoutJob::single_section(
        crate::game_text::item_line(&c.name).into_owned(),
        egui::TextFormat::simple(FontId::proportional(12.5), color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((name_right - (r.left() + 14.0)).max(20.0));
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter()
        .galley(pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, color);
}

fn hotkey_line(ui: &mut Ui, d: &Dt, shell: &Shell<'_>, cfg: &AppConfig) {
    let (text, color) = if !cfg.price_check.enabled {
        (d.hotkey_disabled, skin().text_faint)
    } else if shell.hotkey_ok {
        (d.hotkey_ready, OK)
    } else {
        (d.hotkey_off, DANGER)
    };
    status_pill(ui, text, color);
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn legend_item(ui: &mut Ui, color: Color32, text: &str) {
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), FontId::proportional(12.0), skin().text_dim);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 16.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(
        Rect::from_center_size(pos2(r.left() + 4.0, r.center().y), vec2(8.0, 8.0)),
        CornerRadius::same(2),
        color,
    );
    p.galley(
        pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0),
        g,
        skin().text_dim,
    );
}

fn area_name(v: &Visit) -> &str {
    if v.name.is_empty() { &v.id } else { &v.name }
}

/// Monday = 0 (1970-01-01, day 0, was a Thursday).
fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// `Tue, 16 Dec · 21:14`.
fn stamp(d: &Dt, t: LogTime) -> String {
    let p = t.parts();
    format!(
        "{}, {}  ·  {:02}:{:02}",
        d.weekday(weekday(t.day())),
        d.date(p.day, p.month),
        p.hour,
        p.minute
    )
}

/// Levels gained by `c` on `day`.
fn levels_gained(c: &LogCharacter, day: i64) -> u32 {
    let before = c.levels.iter().rev().find(|(t, _)| t.day() < day).map(|(_, l)| *l);
    let first_today = c.levels.iter().find(|(t, _)| t.day() == day).map(|(_, l)| *l);
    match (before, first_today) {
        (Some(b), Some(_)) => c.level.saturating_sub(b),
        (None, Some(f)) => c.level.saturating_sub(f) + 1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekday_and_level_gain() {
        // 2026-12-17 is a Thursday.
        let t = LogTime::parse("2026/12/17 12:00:00").unwrap();
        assert_eq!(weekday(t.day()), 3);
        let at = |s: &str| LogTime::parse(s).unwrap();
        let c = LogCharacter {
            name: "DemoExile".into(),
            class: "Stormweaver".into(),
            level: 84,
            last_seen: at("2026/12/17 20:00:00"),
            levels: vec![
                (at("2026/12/16 20:00:00"), 81),
                (at("2026/12/17 19:00:00"), 82),
                (at("2026/12/17 19:30:00"), 83),
                (at("2026/12/17 20:00:00"), 84),
            ],
            deaths: 0,
            death_days: Default::default(),
            level_days: Default::default(),
        };
        assert_eq!(levels_gained(&c, t.day()), 3);
        assert_eq!(levels_gained(&c, t.day() + 1), 0);
    }
}
