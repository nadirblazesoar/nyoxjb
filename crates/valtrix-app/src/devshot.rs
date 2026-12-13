// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Developer screenshot script (only active when `VALTRIX_DEV_SHOT=<dir>` is set).
//!
//! Opens a bundled demo item, waits for the valuation, saves PNGs of the hub and
//! the overlay (egui's own framebuffer capture — nothing else on screen) and exits.
//! Optional: `VALTRIX_DEV_ITEM=<index>`, `VALTRIX_DEV_PAGE=settings|pc-settings|economy|build|craft|mechanics|about|logs|planned`,
//! `VALTRIX_DEV_BUILD=pob|ninja|waiting|error|empty|load|code|other|last|compare|view|pair|library|edit|nomine`
//! (Build page state; default `pob`: the synthetic PoB code; `last`: the build saved on this PC, for local review
//! only; `compare` / `edit` / `nomine`: the demo build library comparing with a synthetic target; `view`: that
//! target on its own page; `pair`: two saved builds compared; `library`: adding a build),
//! `VALTRIX_DEV_TAB=skills|quests|tree|steps|gear` (Build page: scroll to that section; Crafting page: `db|paste|empty|assist`,
//! or `peek`: the crafting assistant's card in the overlay; `VALTRIX_DEV_RUN=1` with `assist`: the whole craft played),
//! `VALTRIX_DEV_WEAPON_SET=2` (Build page: the paper doll on weapon set II), `VALTRIX_DEV_ZOOM=<k>`
//! (passive tree zoom after fitting),
//! `VALTRIX_DEV_OPEN=1` (expand every overlay section), `VALTRIX_DEV_LANG=ru|en`,
//! `VALTRIX_DEV_RUNES=<png>` (Expedition reward prices over a picture of the whole game window, instead of the
//! price check), `VALTRIX_DEV_GLOW=<preset>` (amethyst, magenta, ember, venom, crimson, frost),
//! `VALTRIX_DEV_PAGE=settings` with `VALTRIX_DEV_TAB=general|hotkeys|appearance|price|data`,
//! `VALTRIX_DEV_PAGE=dashboard` with `VALTRIX_DEV_LOG=off` (dashboard without log reading),
//! `VALTRIX_DEV_PAGE=economy` with `VALTRIX_DEV_TAB=all|moves` (every category in one table; by the week's
//! change) and `VALTRIX_DEV_PINS=Currency/divine,…` (pinned items, when none are saved),
//! `VALTRIX_DEV_PREVIEW=1` with `VALTRIX_DEV_PAGE=pc-settings` (the settings' example card),
//! `VALTRIX_DEV_WIDTH=<px>` (hub window width), `VALTRIX_DEV_SHOT_AT=<secs>` (capture time, default 3.5;
//! about 2 catches a check that shows its listings while the price is still coming).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use egui::{ColorImage, ScreenshotCallback, ViewportCommand, ViewportId};

pub struct DevShot {
    dir: PathBuf,
    pub item: usize,
    pub page: Option<String>,
    /// `VALTRIX_DEV_LANG=en|ru|uk|de|fr|es|pt_br|pl`: interface language for this run (not saved).
    pub lang: Option<String>,
    /// `VALTRIX_DEV_GLOW=<preset>`: glow palette for this run (not saved).
    pub glow: Option<String>,
    /// `VALTRIX_DEV_THEME=<theme>`: colour theme for this run (not saved).
    pub theme: Option<String>,
    /// `VALTRIX_DEV_STYLE=detailed|compact|minimal|game`: overlay style for this run (not saved).
    pub style: Option<String>,
    started: Instant,
    checked: bool,
    requested: bool,
    saved: Arc<AtomicUsize>,
}

/// `VALTRIX_DEV_TIP=<slot>` (`Weapon`, `Helm`, …): the Build page shows that slot's item tooltip without
/// a pointer over it.
pub fn tip() -> Option<&'static str> {
    static TIP: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    TIP.get_or_init(|| {
        std::env::var("VALTRIX_DEV_TIP")
            .ok()
            .filter(|_| std::env::var_os("VALTRIX_DEV_SHOT").is_some())
    })
    .as_deref()
}

/// `VALTRIX_DEV_FONT=clean`: the plain interface font for this run (not saved).
pub fn font() -> Option<valtrix_core::config::FontChoice> {
    (std::env::var_os("VALTRIX_DEV_SHOT").is_some() && std::env::var("VALTRIX_DEV_FONT").is_ok_and(|v| v == "clean"))
        .then_some(valtrix_core::config::FontChoice::Clean)
}

/// `VALTRIX_DEV_TALL=1`: windows grow to their full content height (review shots).
pub fn tall() -> bool {
    std::env::var("VALTRIX_DEV_TALL").is_ok_and(|v| v == "1")
}

/// Height of a `VALTRIX_DEV_TALL=1` window: 1500, or `VALTRIX_DEV_TALL_H=<px>` for a longer page.
pub fn tall_height() -> f32 {
    std::env::var("VALTRIX_DEV_TALL_H")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1500.0)
}

/// `VALTRIX_DEV_WIDTH=<px>`: hub window width (narrow-layout review; the minimum is 900).
pub fn width() -> Option<f32> {
    std::env::var("VALTRIX_DEV_WIDTH").ok()?.parse().ok()
}

pub fn expand_all() -> bool {
    std::env::var("VALTRIX_DEV_OPEN").is_ok_and(|v| v == "1")
}

impl DevShot {
    pub fn from_env() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("VALTRIX_DEV_SHOT")?);
        Some(Self {
            dir,
            item: std::env::var("VALTRIX_DEV_ITEM")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            page: std::env::var("VALTRIX_DEV_PAGE").ok(),
            lang: std::env::var("VALTRIX_DEV_LANG").ok(),
            glow: std::env::var("VALTRIX_DEV_GLOW").ok(),
            theme: std::env::var("VALTRIX_DEV_THEME").ok(),
            style: std::env::var("VALTRIX_DEV_STYLE").ok(),
            started: Instant::now(),
            checked: false,
            requested: false,
            saved: Arc::new(AtomicUsize::new(0)),
        })
    }

    /// Returns `true` once when the demo item should be checked.
    pub fn tick(&mut self, ctx: &egui::Context, overlay: ViewportId) -> bool {
        ctx.request_repaint();
        let t = self.started.elapsed().as_secs_f32();
        let mut check = false;
        if (tall() || width().is_some()) && t < 0.5 {
            let h = if tall() { tall_height() } else { 760.0 };
            let w = width().unwrap_or(1120.0);
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::InnerSize(egui::vec2(w, h)));
        }
        if !self.checked && t > 1.0 {
            self.checked = true;
            check = true;
        }
        let shot_at = std::env::var("VALTRIX_DEV_SHOT_AT")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(3.5);
        if !self.requested && t > shot_at {
            self.requested = true;
            for (id, name) in [(ViewportId::ROOT, "hub"), (overlay, "overlay")] {
                let path = self.dir.join(format!("{name}.png"));
                let saved = self.saved.clone();
                ctx.send_viewport_cmd_to(
                    id,
                    ViewportCommand::Screenshot(ScreenshotCallback::new(move |img| {
                        if let Err(e) = save_png(&path, &img) {
                            eprintln!("devshot {}: {e}", path.display());
                        }
                        saved.fetch_add(1, Ordering::SeqCst);
                    })),
                );
            }
        }
        if self.saved.load(Ordering::SeqCst) >= 2 || t > shot_at + 5.5 {
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
        }
        check
    }
}

/// Minimal PNG encoder (RGBA8, stored deflate blocks). Dev use only.
fn save_png(path: &std::path::Path, img: &ColorImage) -> std::io::Result<()> {
    let [w, h] = img.resolution();
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for p in &img.pixels()[y * w..(y + 1) * w] {
            raw.extend_from_slice(&p.to_array());
        }
    }
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65_535).peekable();
    while let Some(c) = chunks.next() {
        z.push(u8::from(chunks.peek().is_none()));
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, out)
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}
