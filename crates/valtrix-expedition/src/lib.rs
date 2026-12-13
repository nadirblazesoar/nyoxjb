// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! The Expedition "Runeshape Combinations" panel: which rewards it offers, read from one
//! picture of the game window. No windows, no network: a picture in, rows out.

mod gray;
pub mod guide;
pub mod panel;
mod reader;
pub mod rewards;

pub use gray::Gray;
pub use rewards::{Match, Reward};

/// Languages of the game client, in the column order of the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameLang {
    En,
    Ru,
    De,
    Fr,
    Es,
    Pt,
    Ko,
    Ja,
    /// Traditional Chinese. There is no bundled model: read by Windows, if it can.
    ZhHant,
    Th,
}

impl GameLang {
    pub const ALL: [Self; 10] = [
        Self::En,
        Self::Ru,
        Self::De,
        Self::Fr,
        Self::Es,
        Self::Pt,
        Self::Ko,
        Self::Ja,
        Self::ZhHant,
        Self::Th,
    ];
}

/// A picture of the game window: BGRA, rows from the top.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub width: usize,
    pub height: usize,
    pub bgra: &'a [u8],
    /// Height of the game window (the picture's own height unless it is a part of it).
    pub window_height: usize,
}

/// One reward of the panel. Positions are in pixels of the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub text: String,
    /// `None`: there is a row, but it could not be read.
    pub found: Option<Match>,
    /// Around the letters: left, top, right, bottom.
    pub area: [f32; 4],
    /// Right edge of the row's parchment.
    pub edge: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub lang: GameLang,
    /// From top to bottom.
    pub rows: Vec<Row>,
}

/// Reads a line of text with something else than the bundled models (Windows, for
/// Traditional Chinese): the line's picture in, text out.
pub type OtherReader<'a> = &'a (dyn Fn(&Gray) -> Option<String> + Sync);

/// Where the rows of a panel are, without reading them: cheap enough to look for the panel
/// again and again. Sizes are for a game window 1080 px high.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Right edge of the rows.
    pub edge: f32,
    /// Top and left end of every row's text. Other rewards have other text widths, so a
    /// list scrolled by whole rows differs as well.
    pub rows: Vec<[f32; 2]>,
}

impl Layout {
    fn common(&self, o: &Self) -> usize {
        let near = |a: &[f32; 2], b: &[f32; 2]| (a[0] - b[0]).abs() <= 3.0 && (a[1] - b[1]).abs() <= 4.0;
        self.rows.iter().filter(|a| o.rows.iter().any(|b| near(a, b))).count()
    }

    /// The same rows at the same places.
    pub fn same(&self, o: &Self) -> bool {
        (self.edge - o.edge).abs() <= 6.0 && self.rows.len() == o.rows.len() && self.common(o) == self.rows.len()
    }

    /// Most rows are where they were: the list has not been scrolled (a row under the
    /// cursor or at the cut lower end may look different).
    pub fn mostly(&self, o: &Self) -> bool {
        (self.edge - o.edge).abs() <= 6.0 && self.common(o) * 10 >= self.rows.len().max(o.rows.len()) * 7
    }
}

/// Looks for something like the panel: at least two light strips with text that end at one
/// edge. `at`: where the picture starts in the game window, in pixels. Whether these are
/// rewards only [`read`] can tell.
pub fn look(pic: Picture, at: [f32; 2]) -> Option<Layout> {
    let (_, small, k) = prepare(pic)?;
    LIGHT.into_iter().find_map(|light| {
        let lines = panel::lines(&small, light);
        let of = |e: f32| lines.iter().filter(move |l| (l.edge - e).abs() <= 6.0);
        let edge = lines.iter().map(|l| l.edge).max_by_key(|e| of(*e).count())?;
        let mut rows: Vec<[f32; 2]> = Vec::new();
        for l in of(edge) {
            let y = l.y0 + at[1] / k;
            if rows.last().is_none_or(|r| y - r[0] >= 24.0) {
                rows.push([y, l.x0 + at[0] / k]);
            }
        }
        (rows.len() >= 2).then_some(Layout {
            edge: edge + at[0] / k,
            rows,
        })
    })
}

/// Parchment is about 165 bright; darker when the game is dimmed.
const LIGHT: [u8; 3] = [125, 95, 65];

/// The picture in grey, the same for a window 1080 px high, and the scale between them.
fn prepare(pic: Picture) -> Option<(Gray, Gray, f32)> {
    let full = Gray::from_bgra(pic.width, pic.height, pic.bgra);
    if full.w < 64 || full.h < 32 || full.px.len() < full.w * full.h {
        return None;
    }
    let k = pic.window_height as f32 / panel::BASE_H;
    let small = full.resized(
        ((full.w as f32 / k) as usize).max(1),
        ((full.h as f32 / k) as usize).max(1),
    );
    Some((full, small, k))
}

/// Finds and reads the panel. `last`: the client language found the previous time (tried
/// first). `None` when no reward is on the picture.
pub fn read(pic: Picture, last: Option<GameLang>, chinese: Option<OtherReader>) -> Option<Panel> {
    // Rows are looked for at one size; the text is read from the original pixels.
    let (full, small, k) = prepare(pic)?;
    let usual = LIGHT.into_iter().find_map(|light| {
        let lines = panel::lines(&small, light);
        read_lines(&full, &lines, k, last, chinese)
    });
    // Nothing read: once more, looking for the rows less strictly (a single reward).
    usual.or_else(|| {
        LIGHT.into_iter().find_map(|light| {
            let lines = panel::lines_loose(&small, light);
            read_lines(&full, &lines, k, last, chinese)
        })
    })
}

/// How much above and below the middle of the letters is given to the reader, in the order
/// tried: long names are written smaller, some scripts are taller.
const CUTS: [(f32, f32); 7] = [
    (17.0, 15.0),
    (14.0, 12.0),
    (12.0, 10.0),
    (15.0, 10.0),
    (17.0, 11.0),
    (13.0, 15.0),
    (20.0, 14.0),
];

struct Reading<'a> {
    full: &'a Gray,
    k: f32,
    chinese: Option<OtherReader<'a>>,
}

impl Reading<'_> {
    /// Reads a line with several cuts until two of them agree: one wrong digit (a level, a
    /// number of items) would give another price.
    fn line(&self, l: &panel::Line, lang: GameLang, cuts: &[(f32, f32)]) -> (String, Option<Match>) {
        let mut first = String::new();
        let mut seen: Vec<(Match, f32, String)> = Vec::new();
        for (up, down) in cuts {
            let at = |v: f32| (v * self.k).max(0.0).round() as usize;
            let middle = (l.y0 + l.y1) / 2.0;
            let side = (up + down) / 4.0;
            let line = self.full.crop(
                at(l.x0 - side),
                at(middle - up),
                at((l.x1 + side).min(l.edge)),
                at(middle + down),
            );
            let text = match (reader::model(lang), self.chinese) {
                (Some(m), _) => m.read(&line).0,
                (None, Some(other)) => other(&line).unwrap_or_default(),
                (None, None) => break,
            };
            if first.is_empty() {
                first.clone_from(&text);
            }
            let Some(m) = rewards::find(&text, lang) else { continue };
            match seen
                .iter_mut()
                .find(|(s, ..)| s.reward == m.reward && s.quantity == m.quantity)
            {
                Some((s, votes, t)) => {
                    *votes += m.fit;
                    if m.fit > s.fit {
                        (*s, *t) = (m, text);
                    }
                    if *votes > 1.7 {
                        break;
                    }
                }
                None => seen.push((m, m.fit, text)),
            }
        }
        match seen.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            Some((m, _, text)) => (text, Some(m)),
            None => (first, None),
        }
    }

    fn lines(&self, lines: &[panel::Line], lang: GameLang, cuts: &[(f32, f32)]) -> Vec<(String, Option<Match>)> {
        in_parallel(lines, |l| self.line(l, lang, cuts))
    }
}

fn score(rows: &[(String, Option<Match>)]) -> f32 {
    rows.iter().filter_map(|r| r.1).map(|m| m.fit).sum()
}

fn read_lines(
    full: &Gray,
    lines: &[panel::Line],
    k: f32,
    last: Option<GameLang>,
    chinese: Option<OtherReader>,
) -> Option<Panel> {
    if lines.is_empty() {
        return None;
    }
    let reading = Reading { full, k, chinese };
    let usual = last.map(|l| (l, reading.lines(lines, l, &CUTS)));
    let (lang, rows) = match usual {
        Some((l, rows)) if score(&rows) * 2.0 >= lines.len() as f32 => (l, rows),
        _ => {
            // The language whose names fit best, then all rows in it.
            let lang = GameLang::ALL
                .into_iter()
                .map(|l| (l, score(&reading.lines(lines, l, &CUTS[..2]))))
                .filter(|(_, s)| *s > 0.0)
                .max_by(|a, b| a.1.total_cmp(&b.1))?
                .0;
            (lang, reading.lines(lines, lang, &CUTS))
        }
    };

    // The panel is where the recognised rows end; other light strips are not rows.
    let middle_of = |value: fn(&panel::Line) -> f32| {
        let mut v: Vec<f32> = lines
            .iter()
            .zip(&rows)
            .filter(|(_, r)| r.1.is_some())
            .map(|(l, _)| value(l))
            .collect();
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied()
    };
    let (edge, end) = (middle_of(|l| l.edge)?, middle_of(|l| l.x1)?);
    let mut out: Vec<(f32, Row)> = Vec::new();
    for (l, (text, found)) in lines.iter().zip(rows) {
        // An unread row is one only if its text ends where the others do.
        let in_panel = (l.edge - edge).abs() <= 14.0 && (found.is_some() || (l.x1 - end).abs() <= 5.0);
        if !in_panel {
            continue;
        }
        let row = Row {
            text,
            found,
            area: [l.x0 * k, l.y0 * k, l.x1 * k, l.y1 * k],
            edge: edge * k,
        };
        // Two looks at the same row: keep the one that was read.
        match out.last_mut().filter(|(y, _)| l.y0 - y < 24.0) {
            Some((_, o)) if o.found.map_or(0.0, |m| m.fit) >= row.found.map_or(0.0, |m| m.fit) => {}
            Some(o) => *o = (l.y0, row),
            None => out.push((l.y0, row)),
        }
    }
    Some(Panel {
        lang,
        rows: out.into_iter().map(|(_, r)| r).collect(),
    })
}

/// `f` over `items` on a few threads, results in order.
fn in_parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 8));
    let size = items.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let jobs: Vec<_> = items
            .chunks(size)
            .map(|part| s.spawn(|| part.iter().map(&f).collect::<Vec<R>>()))
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    })
}
