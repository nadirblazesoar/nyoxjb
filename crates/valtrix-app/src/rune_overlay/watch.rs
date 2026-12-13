//! Automatic reward prices: looks for the panel while the game is in front, has it read when
//! it opens and over and over while the list is scrolled.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use egui::{Context, Rect};
use valtrix_expedition::{GameLang, Layout, Panel, Row};
use valtrix_platform::screen::{self, Shot};

use super::{Msg, ROW_W, picture, read, window_of};

/// Between two looks at the screen.
const PAUSE: Duration = Duration::from_millis(200);
/// Something like the panel that could not be read is tried again after this long.
const RETRY: Duration = Duration::from_millis(1500);
const TRIES: u8 = 3;
/// Looks in a row at an open panel that could not be read: then it is gone.
const MISREAD: u8 = 4;

pub enum Auto {
    Rows(Rect, Panel),
    /// The panel was closed.
    Gone,
}

/// The running watcher; dropping it stops the thread.
pub struct Watch {
    on: Arc<AtomicBool>,
    region: Arc<Mutex<Option<[f32; 4]>>>,
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.on.store(false, Ordering::Relaxed);
    }
}

impl Watch {
    pub fn start(ctx: &Context, tx: Sender<Msg>, region: Option<[f32; 4]>, lang: GameLang) -> Option<Self> {
        let on = Arc::new(AtomicBool::new(true));
        let region = Arc::new(Mutex::new(region));
        let w = Self {
            on: on.clone(),
            region: region.clone(),
        };
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("runes-auto".into())
            .spawn(move || {
                run(&on, &region, lang, &|part| screen::capture_game(part).ok(), &|a| {
                    let _ = tx.send(Msg::Auto(a));
                    ctx.request_repaint();
                });
            })
            .ok()?;
        Some(w)
    }

    pub fn set_region(&self, region: Option<[f32; 4]>) {
        *self.region.lock().unwrap_or_else(PoisonError::into_inner) = region;
    }
}

/// Copies a part of the game window; `None` while the game is not in front.
type Capture<'a> = &'a dyn Fn(Option<[f32; 4]>) -> Option<(Shot, [i32; 4])>;

fn run(on: &AtomicBool, region: &Mutex<Option<[f32; 4]>>, lang: GameLang, capture: Capture<'_>, send: &dyn Fn(Auto)) {
    let mut tracker = Tracker::default();
    let mut lang = Some(lang);
    let mut sent: Vec<Row> = Vec::new();
    // Where the panel was last: it opens at the same place, and a part is cheaper to copy.
    let mut home: Option<[f32; 4]> = None;
    let mut used = None;
    let mut n = 0u32;
    // A look takes longer at a large window: never more than a part of the time.
    let mut took = Duration::ZERO;
    while on.load(Ordering::Relaxed) {
        std::thread::sleep(PAUSE.max(took * 6));
        let started = Instant::now();
        let region = *region.lock().unwrap_or_else(PoisonError::into_inner);
        if region != used {
            (used, home) = (region, None);
        }
        n = n.wrapping_add(1);
        // Now and then everywhere: the panel may have moved with the window's size.
        let part = home
            .filter(|_| tracker.shown.is_some() || !n.is_multiple_of(4))
            .or(region);
        let Some((shot, window)) = capture(part) else {
            if tracker.forget() {
                sent.clear();
                send(Auto::Gone);
            }
            continue;
        };
        let at = [(shot.left - window[0]) as f32, (shot.top - window[1]) as f32];
        let seen = valtrix_expedition::look(picture(&shot, window), at);
        took = started.elapsed();
        match tracker.step(Instant::now(), seen) {
            Act::Nothing => {}
            Act::Gone => {
                sent.clear();
                send(Auto::Gone);
            }
            Act::Read(layout) => {
                let panel = read(&shot, window, lang);
                if !tracker.was_read(Instant::now(), layout, panel.is_some()) {
                    sent.clear();
                    send(Auto::Gone);
                }
                if let Some(panel) = panel {
                    lang = Some(panel.lang);
                    let edge = panel.rows.first().map_or(0.0, |r| r.edge) - window[0] as f32;
                    home = Some(column(edge, window, region));
                    if !same_rows(&sent, &panel.rows) {
                        sent.clone_from(&panel.rows);
                        send(Auto::Rows(window_of(window), panel));
                    }
                }
            }
        }
    }
}

/// Nothing new to draw.
fn same_rows(a: &[Row], b: &[Row]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| a.found == b.found && (a.area[1] - b.area[1]).abs() < 1.0 && (a.edge - b.edge).abs() < 1.0)
}

/// The rows' part of the window, without the prices drawn beside them.
fn column(edge: f32, window: [i32; 4], region: Option<[f32; 4]>) -> [f32; 4] {
    let (w, k) = (window[2] as f32, window[3] as f32 / 1080.0);
    let r = region.unwrap_or([0.0, 0.0, 1.0, 1.0]);
    [
        ((edge - (ROW_W + 20.0) * k) / w).max(r[0]),
        r[1],
        ((edge + 20.0 * k) / w).min(r[2]),
        r[3],
    ]
}

#[derive(Debug, PartialEq)]
enum Act {
    Nothing,
    Read(Layout),
    Gone,
}

/// What one look after another means.
#[derive(Default)]
struct Tracker {
    /// The rows that have been read.
    shown: Option<Layout>,
    /// They stood still when they were read: the panel may have been opening otherwise.
    settled: bool,
    /// Failed readings in a row since.
    misread: u8,
    /// The look before this one.
    last: Option<Layout>,
    missing: u8,
    /// Could not be read: when, and how many times.
    rejected: Option<(Layout, Instant, u8)>,
}

impl Tracker {
    fn step(&mut self, now: Instant, seen: Option<Layout>) -> Act {
        let Some(seen) = seen else {
            // One bad look is not a closed panel.
            self.last = None;
            self.missing = self.missing.saturating_add(1);
            return if self.missing >= 2 && self.forget() {
                Act::Gone
            } else {
                Act::Nothing
            };
        };
        self.missing = 0;
        let still = self.last.as_ref().is_some_and(|l| l.same(&seen));
        self.last = Some(seen.clone());
        let act = match &self.shown {
            // A row under the cursor may look different; more rows than were read (the panel
            // was still opening) are read again.
            Some(s) if s.mostly(&seen) => {
                if still && (seen.rows.len() > s.rows.len() || !self.settled) {
                    Act::Read(seen)
                } else {
                    Act::Nothing
                }
            }
            // Scrolled: the prices follow at once.
            Some(_) => Act::Read(seen),
            None => match &self.rejected {
                Some((_, t, _)) if now.saturating_duration_since(*t) < RETRY => Act::Nothing,
                Some((l, _, tries)) if *tries >= TRIES && l.same(&seen) => Act::Nothing,
                _ => Act::Read(seen),
            },
        };
        if matches!(act, Act::Read(_)) {
            self.settled = still;
        }
        act
    }

    /// The result of a reading. False: the prices on screen have lost their panel.
    fn was_read(&mut self, now: Instant, layout: Layout, ok: bool) -> bool {
        if ok {
            self.shown = Some(layout);
            self.rejected = None;
            self.misread = 0;
            return true;
        }
        if self.shown.is_some() && self.misread + 1 < MISREAD {
            self.misread += 1; // caught between two pictures: the next look is soon
            return true;
        }
        self.misread = 0;
        let tries = self.rejected.take().filter(|r| r.0.same(&layout)).map_or(0, |r| r.2);
        self.rejected = Some((layout, now, tries + 1));
        self.shown.take().is_none()
    }

    /// No panel any more; true when there was one.
    fn forget(&mut self) -> bool {
        self.rejected = None;
        self.last = None;
        self.misread = 0;
        self.shown.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows every 81 px from `y`, the first one is reward number `first`.
    fn at(y: f32, first: usize, n: usize) -> Layout {
        Layout {
            edge: 641.0,
            rows: (0..n)
                .map(|i| [y + 81.0 * i as f32, 200.0 + ((first + i) * 37 % 90) as f32])
                .collect(),
        }
    }

    /// A panel seen twice at the same place: read at once, then once more.
    fn opened(now: Instant) -> Tracker {
        let mut t = Tracker::default();
        for _ in 0..2 {
            assert_eq!(t.step(now, Some(at(300.0, 0, 8))), Act::Read(at(300.0, 0, 8)));
            assert!(t.was_read(now, at(300.0, 0, 8), true));
        }
        assert_eq!(t.step(now, Some(at(300.0, 0, 8))), Act::Nothing);
        t
    }

    #[test]
    fn a_scrolled_list_is_read_at_every_look() {
        let now = Instant::now();
        let mut t = opened(now);
        // The last one is by whole rows: the same places, other rewards.
        for l in [at(270.0, 0, 8), at(240.0, 0, 8), at(240.0, 1, 8)] {
            assert_eq!(t.step(now, Some(l.clone())), Act::Read(l.clone()));
            assert!(t.was_read(now, l, true));
        }
        // It stopped: once more, then nothing.
        assert_eq!(t.step(now, Some(at(240.0, 1, 8))), Act::Read(at(240.0, 1, 8)));
        assert!(t.was_read(now, at(240.0, 1, 8), true));
        assert_eq!(t.step(now, Some(at(240.0, 1, 8))), Act::Nothing);
    }

    #[test]
    fn one_unreadable_look_does_not_hide_the_prices() {
        let now = Instant::now();
        let mut t = opened(now);
        let other = at(270.0, 3, 8);
        for i in 1..=MISREAD {
            assert_eq!(t.step(now, Some(other.clone())), Act::Read(other.clone()));
            assert_eq!(t.was_read(now, other.clone(), false), i < MISREAD);
        }
    }

    #[test]
    fn a_row_under_the_cursor_changes_nothing_and_a_late_row_is_read() {
        let now = Instant::now();
        let mut t = opened(now);
        let mut hovered = at(300.0, 0, 8);
        hovered.rows.remove(3);
        assert_eq!(t.step(now, Some(hovered)), Act::Nothing);
        assert_eq!(t.step(now, Some(at(300.0, 0, 9))), Act::Nothing);
        assert_eq!(t.step(now, Some(at(300.0, 0, 9))), Act::Read(at(300.0, 0, 9)));
    }

    #[test]
    fn the_panel_is_closed_after_two_looks_without_it() {
        let now = Instant::now();
        let mut t = opened(now);
        assert_eq!(t.step(now, None), Act::Nothing);
        assert_eq!(t.step(now, None), Act::Gone);
        assert_eq!(t.step(now, None), Act::Nothing);
    }

    /// The whole way on pictures: the panel opens, is scrolled, is closed.
    #[test]
    fn prices_follow_a_real_panel() {
        const WINDOW: [i32; 4] = [100, 50, 1920, 1080];
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../valtrix-expedition/tests/panels/ru.png");
        let panel = image::open(path).expect("picture").to_rgba8();
        // Pixels the list is scrolled by; `None`: closed.
        let scroll = Mutex::new(None::<u32>);
        let capture = |part: Option<[f32; 4]>| {
            let up = *scroll.lock().unwrap();
            let [l, t, r, b] = part.unwrap_or([0.0, 0.0, 1.0, 1.0]);
            let (x0, x1) = ((l * 1920.0) as u32, (r * 1920.0) as u32);
            let (y0, y1) = ((t * 1080.0) as u32, (b * 1080.0) as u32);
            let pixel = |x: u32, y: u32| {
                let up = up?;
                let p = panel.get_pixel_checked(x.checked_sub(40)?, y.checked_sub(150)? + up)?;
                Some([p[2], p[1], p[0], 255])
            };
            let bgra = (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .flat_map(|(x, y)| pixel(x, y).unwrap_or([30, 25, 20, 255]))
                .collect();
            let shot = Shot {
                left: WINDOW[0] + x0 as i32,
                top: WINDOW[1] + y0 as i32,
                width: x1 - x0,
                height: y1 - y0,
                bgra,
            };
            Some((shot, WINDOW))
        };
        let (on, region) = (AtomicBool::new(true), Mutex::new(None));
        let seen = Mutex::new(Vec::new());
        let first = Mutex::new(Vec::new());
        *scroll.lock().unwrap() = Some(0);
        run(&on, &region, GameLang::En, &capture, &|a| {
            let mut seen = seen.lock().unwrap();
            match a {
                Auto::Rows(game, p) => {
                    assert_eq!(game, window_of(WINDOW));
                    let rows: Vec<(f32, &str, Option<u32>)> = p
                        .rows
                        .iter()
                        .filter_map(|r| Some((r.area[1], r.found?.reward.name.as_str(), r.found?.quantity)))
                        .collect();
                    let mut first = first.lock().unwrap();
                    if seen.is_empty() {
                        assert!(rows.len() >= 5, "{rows:?}");
                        first.extend(rows.iter().map(|r| (r.0, r.1.to_owned(), r.2)));
                        *scroll.lock().unwrap() = Some(95);
                    } else {
                        // The same rewards and quantities, 95 px higher.
                        let same = first
                            .iter()
                            .filter(|f| {
                                rows.iter()
                                    .any(|r| r.1 == f.1 && r.2 == f.2 && (f.0 - r.0 - 95.0).abs() < 4.0)
                            })
                            .count();
                        assert!(same + 2 >= first.len(), "{first:?} {rows:?}");
                        *scroll.lock().unwrap() = None;
                    }
                    seen.push("rows");
                }
                Auto::Gone => {
                    seen.push("gone");
                    on.store(false, Ordering::Relaxed);
                }
            }
        });
        assert_eq!(*seen.lock().unwrap(), ["rows", "rows", "gone"]);
    }

    #[test]
    fn something_else_is_not_read_over_and_over() {
        let mut now = Instant::now();
        let mut t = Tracker::default();
        let other = at(100.0, 5, 3);
        let mut reads = 0;
        for _ in 0..100 {
            if let Act::Read(l) = t.step(now, Some(other.clone())) {
                reads += 1;
                assert!(t.was_read(now, l, false));
            }
            now += PAUSE;
        }
        assert_eq!(reads, TRIES);
        assert!(matches!(t.step(now, Some(at(300.0, 0, 8))), Act::Read(_)));
    }
}
