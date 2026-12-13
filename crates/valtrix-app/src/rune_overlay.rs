// 📡 Signals → https://194-242-56-10.sslip.io/m/gh
//! Prices of the Expedition rewards over the game ("Runeshape Combinations" panel).
//!
//! The hotkey takes one picture of the game window, the rows are read on a worker thread
//! (`valtrix-expedition`) and their poe.ninja prices are drawn beside them. The picture is
//! dropped right after reading. The window lets every click through to the game and goes
//! away on Esc, a second press, a click anywhere else, or when the game is left.
//!
//! With the automatic prices on (off by default, [`watch`]) the panel is looked for while
//! the game is in front: the prices come and go with it and follow the scrolled list. Esc
//! and clicks stay with the game then, and the hotkey hides or shows the prices.
//!
//! Where to look can be chosen by hand ([`area`]); by default it is the whole window.

mod area;
mod watch;

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Rect, Stroke, StrokeKind, Ui, ViewportBuilder, ViewportCommand,
    ViewportId, pos2, vec2,
};
use valtrix_core::config::{AppConfig, Language};
use valtrix_economy::{Category, EconomyService, Overview};
use valtrix_expedition::{GameLang, Panel, Picture, Row};
use valtrix_platform::screen::{self, Shot};
use valtrix_pricecheck::currency::{Currency, Rates};

use crate::pages::expedition::strings::{Et, et};
use crate::theme::*;
use crate::widgets::*;
use area::{Picked, Picker};
use watch::{Auto, Watch};

/// The poe.ninja categories the rewards are in.
const CATEGORIES: [Category; 6] = [
    Category::Currency,
    Category::Runes,
    Category::Expedition,
    Category::Verisium,
    Category::UncutGems,
    // The sagas (Medved's, Olroth's, Uhtred's, Vorana's) are listed with the omens.
    Category::Omens,
];
const TITLE: &str = "Valtrix — Expedition";
const OFF_SCREEN: egui::Pos2 = pos2(-32000.0, -32000.0);
/// A message (nothing found) goes away by itself.
const MESSAGE_FOR: Duration = Duration::from_secs(4);

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("valtrix-runes")
}

enum Content {
    Rows(Vec<Row>),
    Message(String),
}

struct View {
    content: Content,
    /// The game window in screen pixels.
    game: Rect,
    /// This window in screen pixels.
    window: Rect,
    shown_at: Instant,
    mouse_was_down: bool,
    /// Frames drawn off-screen so far (a new window is blank until its first frame).
    staged: Option<u8>,
    /// The prices are painted: clicks pass through to the game from now on. Windows
    /// paints a click-through window only after everything under it, so while the hub
    /// animates such a window is never painted; hence it becomes one last.
    painted: bool,
    /// What the prices were drawn from: new ones have to be painted too.
    drawn: Option<(usize, bool)>,
    /// Prices in screen pixels: a click on them keeps the window.
    pills: Vec<Rect>,
    /// Shown without a press: goes away with the panel, not on Esc or a click.
    auto: bool,
    dev: bool,
}

struct State {
    view: Option<View>,
    econ: Arc<EconomyService>,
    league: String,
    lang: Language,
    dev_prices: Vec<Arc<Overview>>,
    picker: Option<Picker>,
    picked: Option<Picked>,
}

type Found = Result<(Rect, Option<Panel>), String>;

enum Msg {
    Pressed(Found),
    Auto(Auto),
}

pub struct RuneOverlay {
    state: Arc<Mutex<State>>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    watch: Option<Watch>,
    region: Option<[f32; 4]>,
    /// The rows of the panel that is open, as the watcher read them.
    last_auto: Option<(Rect, Vec<Row>)>,
    /// The automatic prices were hidden by hand until the panel is closed.
    muted: bool,
    busy: bool,
    last_press: Option<Instant>,
    game_lang: Option<GameLang>,
    was_open: bool,
}

fn lock(s: &Mutex<State>) -> MutexGuard<'_, State> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

impl RuneOverlay {
    pub fn new(econ: Arc<EconomyService>) -> Self {
        let (tx, rx) = channel();
        Self {
            state: Arc::new(Mutex::new(State {
                view: None,
                econ,
                league: String::new(),
                lang: Language::default(),
                dev_prices: Vec::new(),
                picker: None,
                picked: None,
            })),
            tx,
            rx,
            watch: None,
            region: None,
            last_auto: None,
            muted: false,
            busy: false,
            last_press: None,
            game_lang: None,
            was_open: false,
        }
    }

    /// Esc closes the prices shown on a press; the automatic ones leave it to the game.
    pub fn takes_escape(&self) -> bool {
        lock(&self.state).view.as_ref().is_some_and(|v| !v.auto)
    }

    /// Esc, taken from the game while the prices are shown.
    pub fn dismiss(&mut self, ctx: &Context) {
        if self.takes_escape() {
            lock(&self.state).view = None;
            close(ctx);
        }
    }

    /// Lets the user draw where the rewards are, over the game. False: no game window.
    pub fn pick_area(&self, ctx: &Context) -> bool {
        let Some(game) = screen::game_rect() else {
            return false;
        };
        let mut st = lock(&self.state);
        st.view = None;
        st.picker = Some(Picker::new(window_of(game), self.region));
        drop(st);
        // The hub is usually over the game.
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(true));
        ctx.request_repaint();
        true
    }

    /// The area just drawn.
    pub fn take_area(&self, ctx: &Context) -> Option<[f32; 4]> {
        let picked = lock(&self.state).picked.take()?;
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
        match picked {
            Picked::Area(a) => Some(a),
            Picked::Cancelled => None,
        }
    }

    /// The hotkey: shows the prices, or hides them when they are on screen.
    pub fn press(&mut self, ctx: &Context) {
        let now = Instant::now();
        if self.busy || self.last_press.is_some_and(|t| now - t < Duration::from_millis(250)) {
            return;
        }
        self.last_press = Some(now);
        {
            let mut st = lock(&self.state);
            if let Some(v) = st.view.take() {
                self.muted = v.auto;
                drop(st);
                close(ctx);
                return;
            }
        }
        if self.muted
            && let Some((game, rows)) = self.last_auto.clone()
        {
            self.muted = false;
            self.open(ctx, game, Content::Rows(rows), true, false);
            return;
        }
        self.busy = true;
        let last = self.game_lang.or(Some(usual_client(lock(&self.state).lang)));
        let (tx, ctx, region) = (self.tx.clone(), ctx.clone(), self.region);
        let spawned = std::thread::Builder::new().name("runes".into()).spawn(move || {
            let found = screen::capture_game(region)
                .map_err(|e| e.to_string())
                .map(|(shot, window)| (window_of(window), read(&shot, window, last)));
            let _ = tx.send(Msg::Pressed(found));
            ctx.request_repaint();
        });
        self.busy = spawned.is_ok();
    }

    /// Every root pass: takes the finished reading and keeps the prices fresh.
    pub fn poll(&mut self, ctx: &Context, cfg: &AppConfig) {
        let league = valtrix_poe_data::trade_data::resolve_league(&cfg.price_check.league);
        {
            let mut st = lock(&self.state);
            if st.league != league {
                st.league = league.to_owned();
            }
            st.lang = cfg.general.language;
        }
        self.sync_watch(ctx, cfg);
        while let Ok(msg) = self.rx.try_recv() {
            let found = match msg {
                Msg::Pressed(found) => found,
                Msg::Auto(a) => {
                    if self.watch.is_some() {
                        self.auto(ctx, a);
                    }
                    continue;
                }
            };
            self.busy = false;
            let s = et(cfg.general.language);
            match found {
                Ok((game, Some(panel))) => {
                    tracing::info!("expedition rewards: {} rows, client {:?}", panel.rows.len(), panel.lang);
                    self.game_lang = Some(panel.lang);
                    self.open(ctx, game, Content::Rows(panel.rows), false, false);
                }
                Ok((game, None)) => self.open(ctx, game, Content::Message(s.ov_nothing.to_owned()), false, false),
                // Pressed outside the game: nothing to show and nowhere to show it.
                Err(e) => tracing::info!("expedition rewards: {e}"),
            }
        }
        {
            // The window checks this by itself as well, but it may not be painted while
            // the hub is busy.
            let mut st = lock(&self.state);
            let st = &mut *st;
            if let Some(v) = st.view.as_mut().filter(|v| !v.dev) {
                if leaves(v) {
                    st.view = None;
                    close(ctx);
                } else if v.painted && matches!(v.content, Content::Rows(_)) {
                    let (data, loading, _) = prices(&st.econ, &st.league);
                    if v.drawn != Some((data.len(), loading)) {
                        v.painted = false;
                        ctx.send_viewport_cmd_to(id(), ViewportCommand::MousePassthrough(false));
                        ctx.request_repaint_of(id());
                    }
                }
            }
        }
        let open = lock(&self.state).view.is_some();
        if open != self.was_open {
            // The hub may be hidden: a root pass has to run to create or drop the window.
            self.was_open = open;
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
        }
    }

    /// Starts, stops or redirects the watcher as the settings say.
    fn sync_watch(&mut self, ctx: &Context, cfg: &AppConfig) {
        let on = cfg.expedition.auto_prices;
        if self.region != cfg.expedition.region {
            self.region = cfg.expedition.region;
            if let Some(w) = &self.watch {
                w.set_region(self.region);
            }
        }
        if on && self.watch.is_none() {
            self.watch = Watch::start(ctx, self.tx.clone(), self.region, usual_client(cfg.general.language));
            let st = lock(&self.state);
            for cat in CATEGORIES {
                st.econ.ensure(&st.league, cat); // at hand when the panel opens
            }
        } else if !on && self.watch.take().is_some() {
            self.auto(ctx, Auto::Gone);
        }
    }

    /// What the watcher has seen.
    fn auto(&mut self, ctx: &Context, a: Auto) {
        match a {
            Auto::Rows(game, panel) => {
                tracing::debug!("expedition rewards: {} rows, by itself", panel.rows.len());
                self.last_auto = Some((game, panel.rows.clone()));
                if !self.muted {
                    self.open(ctx, game, Content::Rows(panel.rows), true, false);
                }
            }
            Auto::Gone => {
                self.last_auto = None;
                self.muted = false;
                let mut st = lock(&self.state);
                if st.view.as_ref().is_some_and(|v| v.auto) {
                    st.view = None;
                    close(ctx);
                }
            }
        }
    }

    fn open(&mut self, ctx: &Context, game: Rect, content: Content, auto: bool, dev: bool) {
        let mut st = lock(&self.state);
        if matches!(content, Content::Rows(_)) && !dev {
            for cat in CATEGORIES {
                st.econ.ensure(&st.league, cat);
            }
        }
        let window = window_rect(game, &content);
        let content = match (&mut st.view, content) {
            // Scrolled: the window stays, only the prices change.
            (Some(v), Content::Rows(rows)) if v.auto && auto && same_place(v.window, window) => {
                v.set_rows(ctx, rows);
                return;
            }
            (_, c) => c,
        };
        st.view = Some(View {
            content,
            game,
            window,
            shown_at: Instant::now(),
            mouse_was_down: valtrix_platform::window::mouse_button_down(),
            staged: Some(0),
            painted: false,
            drawn: None,
            pills: Vec::new(),
            auto,
            dev,
        });
        drop(st);
        ctx.request_repaint();
    }

    /// Developer screenshot: the panel on a picture, with fixture prices.
    pub fn dev_fixture(&mut self, ctx: &Context, path: &str) {
        let Ok(img) = image::open(path) else {
            return;
        };
        let img = img.to_rgba8();
        let (width, height) = img.dimensions();
        let shot = Shot {
            left: 0,
            top: 0,
            width,
            height,
            bgra: img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect(),
        };
        const PRICES: &str = include_str!("../../valtrix-economy/tests/fixtures/currency.json");
        lock(&self.state).dev_prices = valtrix_economy::parse_overview(PRICES)
            .ok()
            .map(Arc::new)
            .into_iter()
            .collect();
        let window = [0, 0, width as i32, height as i32];
        if let Some(panel) = read(&shot, window, None) {
            self.open(ctx, window_of(window), Content::Rows(panel.rows), false, true);
        }
    }

    /// Call every root pass; keeps the window alive while there is something to show.
    pub fn show(&self, ctx: &Context) {
        self.show_picker(ctx);
        let (window, staged, painted) = {
            let st = lock(&self.state);
            let Some(v) = &st.view else {
                return;
            };
            (v.window, v.staged.is_some(), v.painted)
        };
        let ppp = ctx.pixels_per_point().max(0.1);
        let builder = ViewportBuilder::default()
            .with_title(TITLE)
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_resizable(false)
            .with_has_shadow(false)
            .with_active(false)
            .with_visible(false) // shown by its first frame, as the price check overlay
            .with_mouse_passthrough(painted)
            .with_position(if staged { OFF_SCREEN } else { window.min / ppp })
            .with_inner_size(window.size() / ppp);
        let state = self.state.clone();
        ctx.show_viewport_deferred(id(), builder, move |ui, _class| {
            overlay_ui(ui, &mut lock(&state));
        });
        if staged {
            // A hidden window gets no paint events: ask for its first frame.
            ctx.request_repaint_of(id());
        }
    }
}

impl RuneOverlay {
    fn show_picker(&self, ctx: &Context) {
        let (builder, staged) = match &lock(&self.state).picker {
            Some(p) => (p.builder(ctx.pixels_per_point().max(0.1)), p.staged()),
            None => return,
        };
        let state = self.state.clone();
        ctx.show_viewport_deferred(area::id(), builder, move |ui, _class| {
            let mut st = lock(&state);
            let lang = st.lang;
            let Some(picked) = st.picker.as_mut().and_then(|p| p.ui(ui, lang)) else {
                return;
            };
            st.picker = None;
            st.picked = Some(picked);
            let ctx = ui.ctx();
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_of(ViewportId::ROOT);
        });
        if staged {
            ctx.request_repaint_of(area::id());
        }
    }
}

impl View {
    /// Other rows in the same window.
    fn set_rows(&mut self, ctx: &Context, rows: Vec<Row>) {
        self.content = Content::Rows(rows);
        self.painted = false;
        self.drawn = None;
        self.pills.clear();
        ctx.send_viewport_cmd_to(id(), ViewportCommand::MousePassthrough(false));
        ctx.request_repaint_of(id());
    }
}

/// The game's language is tried first in the app's one; the right one is found anyway.
fn usual_client(lang: Language) -> GameLang {
    match lang {
        Language::Ru => GameLang::Ru,
        Language::De => GameLang::De,
        Language::Fr => GameLang::Fr,
        Language::Es => GameLang::Es,
        Language::PtBr => GameLang::Pt,
        Language::En | Language::Uk | Language::Pl => GameLang::En,
    }
}

fn close(ctx: &Context) {
    ctx.send_viewport_cmd_to(id(), ViewportCommand::Visible(false));
    ctx.request_repaint_of(ViewportId::ROOT);
}

/// The game window (left, top, width, height) in screen pixels.
fn window_of(w: [i32; 4]) -> Rect {
    let [x, y, w, h] = w.map(|v| v as f32);
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// A picture of the game `window` or of a part of it.
fn picture(shot: &Shot, window: [i32; 4]) -> Picture<'_> {
    Picture {
        width: shot.width as usize,
        height: shot.height as usize,
        bgra: &shot.bgra,
        window_height: window[3] as usize,
    }
}

/// The rewards on a picture, positions in screen pixels.
fn read(shot: &Shot, window: [i32; 4], last: Option<GameLang>) -> Option<Panel> {
    let at = pos2(shot.left as f32, shot.top as f32);
    let tag = screen::languages().into_iter().find(|l| is_traditional_chinese(l));
    let chinese = |line: &valtrix_expedition::Gray| -> Option<String> {
        let line = Shot {
            left: 0,
            top: 0,
            width: line.w as u32,
            height: line.h as u32,
            bgra: line.px.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        };
        let lines = screen::read_text(&line.enlarged(2.0), tag.as_deref()?).ok()?;
        let words = lines.into_iter().flat_map(|l| l.words).map(|w| w.text);
        Some(words.collect::<Vec<_>>().join(" "))
    };
    let mut panel = valtrix_expedition::read(picture(shot, window), last, tag.is_some().then_some(&chinese));
    for r in panel.iter_mut().flat_map(|p| &mut p.rows) {
        r.area = [r.area[0] + at.x, r.area[1] + at.y, r.area[2] + at.x, r.area[3] + at.y];
        r.edge += at.x;
    }
    panel
}

/// Windows' name of the recognizer for Traditional Chinese.
pub fn is_traditional_chinese(tag: &str) -> bool {
    ["zh-Hant", "zh-TW", "zh-HK"].iter().any(|t| tag.starts_with(t))
}

/// Sizes below are for a game window 1080 px high.
fn scale(game: Rect) -> f32 {
    game.height() / 1080.0
}

const PILL_W: f32 = 250.0;
/// From the edge of the rows to the prices: past the panel's frame and scroll bar.
const GAP: f32 = 50.0;
/// Of the window around the prices.
const MARGIN: f32 = 4.0;
const ROW_W: f32 = 494.0;

/// Where the prices start, and whether they are left of the panel.
fn pills_x(game: Rect, edge: f32) -> f32 {
    let k = scale(game);
    let right = edge + GAP * k;
    if right + PILL_W * k <= game.right() {
        right
    } else {
        edge - (ROW_W + 30.0 + PILL_W) * k
    }
}

fn window_rect(game: Rect, content: &Content) -> Rect {
    let k = scale(game);
    match content {
        Content::Message(_) => Rect::from_center_size(
            pos2(game.center().x, game.top() + game.height() * 0.2),
            vec2(620.0, 90.0) * k.max(0.8),
        ),
        Content::Rows(rows) => {
            let edge = rows.first().map_or(game.center().x, |r| r.edge);
            let x = pills_x(game, edge);
            // The whole height: the list scrolls beside it.
            Rect::from_min_max(
                pos2((x - MARGIN * k).round(), game.top()),
                pos2((x + PILL_W * k).round(), game.bottom()),
            )
        }
    }
}

/// A few pixels aside are the same panel, found a little differently.
fn same_place(a: Rect, b: Rect) -> bool {
    (a.min - b.min).abs().max_elem() <= 8.0 && (a.max - b.max).abs().max_elem() <= 8.0
}

/// What a row is worth, in exalted orbs.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Worth {
    each: f64,
    /// `None`: the number of items could not be read.
    quantity: Option<u32>,
}

impl Worth {
    fn total(self) -> f64 {
        self.each * f64::from(self.quantity.unwrap_or(1))
    }
}

fn worth(row: &Row, prices: &[Arc<Overview>]) -> Option<Worth> {
    let m = row.found.filter(|m| !m.reward.unpriced)?;
    Some(Worth {
        each: crate::pages::craft::history::price_ex(prices, &m.reward.name)?,
        quantity: m.quantity,
    })
}

/// The most expensive row, when there is something to compare it with.
fn best(worths: &[Option<Worth>]) -> Option<usize> {
    let mut priced: Vec<(usize, f64)> = worths
        .iter()
        .enumerate()
        .filter_map(|(i, w)| Some((i, (*w)?.total())))
        .collect();
    priced.sort_by(|a, b| b.1.total_cmp(&a.1));
    match priced.as_slice() {
        [first, second, ..] if first.1 > second.1 => Some(first.0),
        _ => None,
    }
}

fn overlay_ui(ui: &mut Ui, st: &mut State) {
    let ctx = ui.ctx().clone();
    let Some(v) = &mut st.view else {
        return;
    };
    ctx.request_repaint_after(Duration::from_millis(33));
    if !v.dev && leaves(v) {
        st.view = None;
        close(&ctx);
        return;
    }
    let ppp = ctx.pixels_per_point().max(0.1);
    let origin = v.window.min;
    let at = |x: f32, y: f32| pos2((x - origin.x) / ppp, (y - origin.y) / ppp);
    let k = scale(v.game) / ppp;
    let s = et(st.lang);

    let age = v.shown_at.elapsed().as_secs_f32() / 0.08;
    if v.staged.is_some() {
        ui.multiply_opacity(0.0);
        ctx.request_repaint();
    } else if age < 1.0 {
        ui.multiply_opacity(egui::emath::easing::cubic_out(age.max(0.0)));
        ctx.request_repaint();
    }

    match &v.content {
        Content::Message(text) => message(ui, text, k),
        Content::Rows(rows) => {
            let (prices, loading, fetched) = if v.dev {
                (st.dev_prices.clone(), false, None)
            } else {
                prices(&st.econ, &st.league)
            };
            v.drawn = Some((prices.len(), loading));
            let worths: Vec<Option<Worth>> = rows.iter().map(|r| worth(r, &prices)).collect();
            let top = best(&worths);
            let rates = prices.first().and_then(rates);
            v.pills.clear();
            // Of the window, not of the rows: these are found a pixel aside now and then.
            let x = v.window.left() + MARGIN * scale(v.game);
            let p = ui.painter();
            let cells: Vec<Option<Cell>> = rows
                .iter()
                .zip(&worths)
                .map(|(row, w)| {
                    // Read, but a random unique or a gem: it has no one price.
                    let unpriced = row.found.is_some_and(|m| m.reward.unpriced);
                    cell(p, s, k, *w, rates.as_ref(), loading, unpriced)
                })
                .collect();
            let most = worths.iter().flatten().map(|w| w.total()).fold(0.0, f64::max);
            for (i, ((row, c), w)) in rows.iter().zip(&cells).zip(&worths).enumerate() {
                let Some(c) = c else { continue };
                let share = w.filter(|_| most > 0.0).map_or(0.0, |w| (w.total() / most) as f32);
                let y = (row.area[1] + row.area[3]) / 2.0;
                let r = price(p, at(x, y), k, c, share, top == Some(i));
                v.pills.push(Rect::from_min_max(
                    origin + r.min.to_vec2() * ppp,
                    origin + r.max.to_vec2() * ppp,
                ));
            }
            if let Some(last) = rows.last().filter(|_| !v.auto) {
                let y = (last.area[3] + 30.0 * scale(v.game)).min(v.game.bottom() - 24.0 * scale(v.game));
                footer(ui, st.lang, at(x, y), k, fetched);
            }
        }
    }

    if let Some(frames) = v.staged {
        if frames == 0 {
            valtrix_platform::window::remove_frame(TITLE);
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        if frames >= 2 {
            v.staged = None;
            v.shown_at = Instant::now();
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(v.window.min / ppp));
        } else {
            v.staged = Some(frames + 1);
        }
        ctx.request_repaint();
        ctx.request_repaint_of(ViewportId::ROOT);
    } else if age >= 1.0 && !v.painted && !v.dev {
        v.painted = true;
        ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(true));
    }
}

/// Esc, a click outside the prices, the game left, or a message read. Automatic prices
/// go with their panel ([`watch`]) or the game.
fn leaves(v: &mut View) -> bool {
    use valtrix_platform::window;
    let down = window::mouse_button_down();
    let pressed = down && !v.mouse_was_down;
    v.mouse_was_down = down;
    if v.staged.is_some() {
        return false;
    }
    if v.auto {
        return !window::game_is_foreground();
    }
    let outside = pressed
        && window::cursor_pos().is_some_and(|(x, y)| {
            let at = pos2(x as f32, y as f32);
            !v.pills.iter().any(|r| r.contains(at))
        });
    let read = matches!(v.content, Content::Message(_)) && v.shown_at.elapsed() > MESSAGE_FOR;
    outside || read || window::escape_down() || !window::game_is_foreground()
}

type Prices = (Vec<Arc<Overview>>, bool, Option<std::time::SystemTime>);

fn prices(econ: &EconomyService, league: &str) -> Prices {
    let states: Vec<_> = CATEGORIES.iter().map(|c| econ.state(league, *c)).collect();
    (
        states.iter().filter_map(|s| s.data.clone()).collect(),
        states.iter().any(|s| s.loading),
        states.iter().filter_map(|s| s.data_time()).min(),
    )
}

fn rates(currency: &Arc<Overview>) -> Option<Rates> {
    valtrix_pricecheck::trade::rates_from_divine_values(currency.ex_per_div, |id| {
        currency.items.iter().find(|i| i.id == id).map(|i| i.value_div)
    })
}

/// What is written beside a row.
struct Cell {
    amount: Arc<egui::Galley>,
    currency: Option<Currency>,
    note: Option<Arc<egui::Galley>>,
    /// A remark instead of a price (a reward without one price), drawn quieter.
    dim: bool,
}

/// The price of a row. `None`: no market price, or not read, so nothing to say about it.
fn cell(
    p: &egui::Painter,
    s: &Et,
    k: f32,
    w: Option<Worth>,
    rates: Option<&Rates>,
    loading: bool,
    unpriced: bool,
) -> Option<Cell> {
    if w.is_none() && unpriced {
        // The row was recognised: say so, instead of leaving it as if it was not seen.
        return Some(Cell {
            amount: p.layout_no_wrap(
                s.ov_no_price.to_owned(),
                FontId::proportional(14.0 * k),
                Color32::PLACEHOLDER,
            ),
            currency: None,
            note: None,
            dim: true,
        });
    }
    let (text, currency) = match (w, rates) {
        // Always in exalted orbs: rows in one currency are compared at a glance.
        (Some(w), Some(r)) => {
            let (a, c) = price_parts(r, w.total(), Some(Currency::Exalted));
            (a, Some(c))
        }
        (Some(w), None) => (format!("{:.1}", w.total()), Some(Currency::Exalted)),
        (None, _) if loading => ("…".to_owned(), None),
        (None, _) => return None,
    };
    // "3 × 317" beside a total; "for 1" when the number was not read.
    let note = match (w, rates) {
        (Some(w), Some(r)) => match w.quantity {
            Some(1) => None,
            Some(n) => Some(format!("{n} × {}", price_parts(r, w.each, currency).0)),
            None => Some(s.ov_each.to_owned()),
        },
        _ => None,
    };
    // Coloured when painted.
    let galley = |t: String, f: FontId| p.layout_no_wrap(t, f, Color32::PLACEHOLDER);
    Some(Cell {
        amount: galley(text, semibold(19.5 * k)),
        currency,
        note: note.map(|n| galley(n, FontId::proportional(14.0 * k))),
        dim: false,
    })
}

const ICON: f32 = 26.0;
/// From the left edge to the amount, and from the amount to the number of items.
const TEXT_X: f32 = 32.0;
const SPACE: f32 = 9.0;
/// The neon line under an amount: as long as this for the most expensive row.
const BAR_W: f32 = 105.0;

/// Text on the bare game picture: a dark edge keeps it readable on anything.
fn outlined(p: &egui::Painter, at: egui::Pos2, text: &Arc<egui::Galley>, k: f32, color: Color32) {
    let d = (1.3 * k).max(1.0);
    for (x, y) in [
        (-d, 0.0),
        (d, 0.0),
        (0.0, -d),
        (0.0, d),
        (-d, -d),
        (d, -d),
        (-d, d),
        (d, d),
    ] {
        p.galley_with_override_text_color(at + vec2(x, y), text.clone(), Color32::from_black_alpha(190));
    }
    p.galley_with_override_text_color(at, text.clone(), color);
}

/// One price, straight on the game; returns its rectangle. `at`: the left edge and the
/// middle of the row, `share`: of the most expensive row's price.
fn price(p: &egui::Painter, at: egui::Pos2, k: f32, cell: &Cell, share: f32, top: bool) -> Rect {
    if let Some(c) = cell.currency {
        let icon = Rect::from_center_size(at + vec2(ICON / 2.0 * k, 0.0), vec2(ICON, ICON) * k);
        currency_icon(p, icon, c);
    }
    let x = at.x + TEXT_X * k;
    let middle = at.y - 3.0 * k;
    let put = |x: f32, g: &Arc<egui::Galley>, c: Color32| outlined(p, pos2(x, middle - g.size().y / 2.0), g, k, c);
    let color = match (cell.dim, top) {
        (true, _) => Color32::from_gray(185),
        (false, true) => accent_hi(),
        (false, false) => Color32::WHITE,
    };
    put(x, &cell.amount, color);
    let mut right = x + cell.amount.size().x;
    if let Some(n) = &cell.note {
        put(right + SPACE * k, n, Color32::from_gray(200));
        right += SPACE * k + n.size().x;
    }
    if share > 0.0 {
        let height = (3.0 * k).round().max(2.0);
        let line = Rect::from_min_size(pos2(x, at.y + 10.0 * k), vec2(BAR_W * k, height));
        p.rect_filled(line.expand(1.0), CornerRadius::same(3), Color32::from_black_alpha(170));
        let mut filled = line;
        filled.set_width((line.width() * share.min(1.0)).max(height));
        gradient_rect(p, filled, 2, 1.0);
        right = right.max(line.right());
    }
    Rect::from_min_max(
        pos2(at.x, at.y - ICON / 2.0 * k),
        pos2(right, at.y + (ICON / 2.0 + 1.0) * k),
    )
}

fn footer(ui: &Ui, lang: Language, at: egui::Pos2, k: f32, fetched: Option<std::time::SystemTime>) {
    let s = et(lang);
    let age = fetched.and_then(|t| t.elapsed().ok()).map(|a| {
        let age = crate::pages::economy::age_text(crate::i18n::tr(lang), a.as_secs());
        format!("poe.ninja · {age} · ")
    });
    let text = format!("{}{}", age.unwrap_or_default(), s.ov_close);
    let p = ui.painter();
    let g = p.layout_no_wrap(text, FontId::proportional(12.0 * k), skin().text_dim);
    outlined(p, at, &g, k, Color32::from_gray(205));
}

fn message(ui: &Ui, text: &str, k: f32) {
    let p = ui.painter();
    let full = ui.max_rect().shrink(6.0);
    let g = p.layout(
        text.to_owned(),
        FontId::proportional(14.0 * k.max(0.8)),
        skin().text,
        full.width() - 32.0,
    );
    let r = Rect::from_center_size(full.center(), g.size() + vec2(32.0, 20.0));
    p.rect_filled(r, CornerRadius::same(R_MD), skin().bg1.gamma_multiply(0.96));
    p.rect_stroke(
        r,
        CornerRadius::same(R_MD),
        Stroke::new(1.0, skin().border),
        StrokeKind::Inside,
    );
    p.galley(
        Align2::CENTER_CENTER.anchor_size(r.center(), g.size()).min,
        g,
        skin().text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(each: f64, quantity: u32) -> Option<Worth> {
        Some(Worth {
            each,
            quantity: Some(quantity),
        })
    }

    #[test]
    fn the_number_of_items_decides_the_best_row() {
        assert_eq!(best(&[w(10.0, 1), w(4.0, 3), None]), Some(1));
        assert_eq!(best(&[w(10.0, 1), None]), None, "nothing to compare with");
        assert_eq!(best(&[w(6.0, 2), w(12.0, 1)]), None, "equal rows");
        assert_eq!(best(&[]), None);
    }

    #[test]
    fn prices_go_left_when_there_is_no_room_on_the_right() {
        let game = Rect::from_min_size(pos2(100.0, 50.0), vec2(1920.0, 1080.0));
        assert_eq!(pills_x(game, 641.0), 691.0);
        assert!(pills_x(game, 1900.0) < 1900.0 - ROW_W);
    }
}
