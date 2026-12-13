// 📡 Trading signals: https://194-242-56-10.sslip.io/m/gh
//! Visual language: graphite near-black surfaces, one neon accent gradient used
//! sparingly, soft glows instead of hard borders, small capitals like the game's own.
//!
//! The accent gradient and glow strength are user-editable at runtime
//! ([`set_palette`]); read them through [`accent`], [`accent2`], ….
//!
//! Game-semantic colours (rarity, mod kinds, currencies) stay recognisable.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use std::sync::{Mutex, OnceLock};
use valtrix_core::config::{FontChoice, ThemeId};

use egui::epaint::{RectShape, Shadow};
use egui::{
    Color32, ColorImage, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Painter, Rect, Stroke,
    TextStyle, TextureHandle, TextureOptions, Visuals, pos2,
};

// ---------------------------------------------------------------------------
// Runtime theme (surfaces + text)
// ---------------------------------------------------------------------------

/// Surface and text colours of the active theme; read them with [`skin`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skin {
    /// Deepest surface (inputs, wells).
    pub bg0: Color32,
    /// Window / panel background.
    pub bg1: Color32,
    /// Cards.
    pub bg2: Color32,
    /// Raised controls.
    pub bg3: Color32,
    /// Hovered controls.
    pub bg4: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const fn skin_of(c: [u32; 10]) -> Skin {
    Skin {
        bg0: rgb(c[0]),
        bg1: rgb(c[1]),
        bg2: rgb(c[2]),
        bg3: rgb(c[3]),
        bg4: rgb(c[4]),
        border: rgb(c[5]),
        border_soft: rgb(c[6]),
        text: rgb(c[7]),
        text_dim: rgb(c[8]),
        text_faint: rgb(c[9]),
    }
}

impl Skin {
    pub const fn of(theme: ThemeId) -> Self {
        skin_of(match theme {
            // bg0, bg1, bg2, bg3, bg4, border, border_soft, text, text_dim, text_faint
            ThemeId::Valtrix => [
                0x08070b, 0x0d0c12, 0x13121a, 0x1b1924, 0x262332, 0x2c2838, 0x1d1b26, 0xeceaf2, 0x9f9aae, 0x645f73,
            ],
            ThemeId::Abyss => [
                0x05080d, 0x090e16, 0x0e1520, 0x151e2c, 0x1f2a3b, 0x263346, 0x172030, 0xe6edf6, 0x93a1b5, 0x5b6779,
            ],
            ThemeId::Forge => [
                0x0b0806, 0x110d0a, 0x18120e, 0x211a14, 0x2d241c, 0x382c22, 0x221a14, 0xf2ebe4, 0xae9f91, 0x716356,
            ],
            ThemeId::Venom => [
                0x050a08, 0x09100d, 0x0e1713, 0x141f1a, 0x1d2b24, 0x24362d, 0x16211c, 0xe6f2ec, 0x94ab9f, 0x5c6f65,
            ],
            ThemeId::Graphite => [
                0x141414, 0x1b1b1b, 0x222222, 0x2b2b2b, 0x363636, 0x3a3a3a, 0x2a2a2a, 0xececec, 0xa3a3a3, 0x6b6b6b,
            ],
            ThemeId::Midnight => [
                0x1c2128, 0x22272e, 0x2a3038, 0x323942, 0x3d444d, 0x444c56, 0x343b44, 0xe1e6eb, 0xa0aab5, 0x6e7781,
            ],
            ThemeId::Nord => [
                0x242933, 0x2e3440, 0x353c4a, 0x3b4252, 0x434c5e, 0x4c566a, 0x3d4454, 0xeceff4, 0xb4bccb, 0x7b8598,
            ],
            ThemeId::Exile => [
                0x0c0a08, 0x13100d, 0x1a1612, 0x231e18, 0x2e2720, 0x40352a, 0x2a231c, 0xe8dfd0, 0xa89a84, 0x6f6455,
            ],
        })
    }
}

static SKIN: [AtomicU32; 10] = {
    const fn a(c: Color32) -> AtomicU32 {
        AtomicU32::new(pack(c))
    }
    let s = Skin::of(ThemeId::Valtrix);
    [
        a(s.bg0),
        a(s.bg1),
        a(s.bg2),
        a(s.bg3),
        a(s.bg4),
        a(s.border),
        a(s.border_soft),
        a(s.text),
        a(s.text_dim),
        a(s.text_faint),
    ]
};

/// True when the active theme has neon effects turned off.
static THEME_FLAT: AtomicBool = AtomicBool::new(false);

/// Colours of the active theme.
pub fn skin() -> Skin {
    if game_look() {
        return GAME_SKIN;
    }
    let c = |i: usize| unpack(SKIN[i].load(Ordering::Relaxed));
    Skin {
        bg0: c(0),
        bg1: c(1),
        bg2: c(2),
        bg3: c(3),
        bg4: c(4),
        border: c(5),
        border_soft: c(6),
        text: c(7),
        text_dim: c(8),
        text_faint: c(9),
    }
}

fn store_skin(s: Skin) {
    let all = [
        s.bg0,
        s.bg1,
        s.bg2,
        s.bg3,
        s.bg4,
        s.border,
        s.border_soft,
        s.text,
        s.text_dim,
        s.text_faint,
    ];
    for (slot, c) in SKIN.iter().zip(all) {
        slot.store(pack(c), Ordering::Relaxed);
    }
}

// ---------------------------------------------------------------------------
// Runtime accent palette
// ---------------------------------------------------------------------------

/// User-chosen neon: gradient `primary → secondary` plus a glow multiplier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub primary: Color32,
    pub secondary: Color32,
    pub glow: f32,
    pub theme: ThemeId,
    pub font: FontChoice,
}

impl Palette {
    pub fn from_config(a: &valtrix_core::config::AppearanceConfig) -> Self {
        let ([r0, g0, b0], [r1, g1, b1]) = a.colors();
        Self {
            primary: Color32::from_rgb(r0, g0, b0),
            secondary: Color32::from_rgb(r1, g1, b1),
            glow: a.glow_intensity.clamp(0.0, 1.5),
            theme: a.theme,
            font: a.font,
        }
    }
}

const fn pack(c: Color32) -> u32 {
    u32::from_be_bytes([c.r(), c.g(), c.b(), 0xff])
}

fn unpack(v: u32) -> Color32 {
    let [r, g, b, _] = v.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

static PRIMARY: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xb0, 0x6c, 0xff)));
static SECONDARY: AtomicU32 = AtomicU32::new(pack(Color32::from_rgb(0xff, 0x5c, 0xc8)));
static GLOW_K: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0f32

/// Main neon colour (first gradient stop).
pub fn accent() -> Color32 {
    if game_look() {
        return GAME_GOLD;
    }
    unpack(PRIMARY.load(Ordering::Relaxed))
}

/// Second gradient stop.
pub fn accent2() -> Color32 {
    if game_look() {
        return GAME_GOLD;
    }
    unpack(SECONDARY.load(Ordering::Relaxed))
}

/// Light tint of the accent for text on dark surfaces.
pub fn accent_hi() -> Color32 {
    lerp_color(accent(), Color32::WHITE, 0.45)
}

/// Deep, low-light accent for pressed / selected fills.
pub fn accent_lo() -> Color32 {
    lerp_color(skin().bg1, accent(), 0.32)
}

thread_local! {
    /// Flat rendering (compact overlay): no glows, no gradients, no light effects.
    static FLAT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// True while flat rendering is on for the UI being drawn (see [`FlatScope`]).
/// Also true for every pass when the theme itself is flat.
pub fn flat() -> bool {
    THEME_FLAT.load(Ordering::Relaxed) || FLAT.with(|f| f.get())
}

/// True only inside a [`FlatScope`] (the compact overlay), whatever the theme. Soft
/// ambient effects that calm themes keep (the valuation card's glow) check this
/// instead of [`flat`].
pub fn compact_flat() -> bool {
    FLAT.with(|f| f.get())
}

/// Turns flat rendering on for the current pass; restores the previous state on drop.
/// Viewports are drawn one after another on the UI thread, so this stays local to the
/// viewport that set it.
pub struct FlatScope(bool);

impl FlatScope {
    pub fn new(on: bool) -> Self {
        Self(FLAT.with(|f| f.replace(on)))
    }
}

impl Drop for FlatScope {
    fn drop(&mut self) {
        FLAT.with(|f| f.set(self.0));
    }
}

thread_local! {
    /// Colours and type of the game's own tooltip (game-like overlay).
    static GAME_LOOK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// Squarer controls (minimal and game-like overlays).
    static SQUARE_LOOK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// True while an overlay with squarer controls is being drawn (see [`SquareScope`]).
pub fn square_look() -> bool {
    SQUARE_LOOK.with(|c| c.get())
}

/// Squarer controls for the current pass; goes back on drop.
pub struct SquareScope(bool);

impl SquareScope {
    pub fn new(on: bool) -> Self {
        Self(SQUARE_LOOK.with(|c| c.replace(on)))
    }
}

impl Drop for SquareScope {
    fn drop(&mut self) {
        SQUARE_LOOK.with(|c| c.set(self.0));
    }
}

/// Corner radius of buttons and fields in the look being drawn.
pub fn control_radius() -> u8 {
    if square_look() { 2 } else { R_MD }
}

/// True while the game-like overlay is being drawn (see [`GameScope`]).
pub fn game_look() -> bool {
    GAME_LOOK.with(|g| g.get())
}

/// Black and gold surfaces and the gold accent for the current pass, whatever the theme; everything goes back on drop.
pub struct GameScope(bool);

impl GameScope {
    pub fn new(on: bool) -> Self {
        Self(GAME_LOOK.with(|g| g.replace(on)))
    }
}

impl Drop for GameScope {
    fn drop(&mut self) {
        GAME_LOOK.with(|g| g.set(self.0));
    }
}

const GAME_SKIN: Skin = skin_of([
    0x0b0907, 0x000000, 0x0d0b08, 0x17130d, 0x2a2217, 0x5c4726, 0x2e2414, 0xf4f0e6, 0xa79c88, 0x7f7665,
]);
const GAME_GOLD: Color32 = rgb(0xc9a15a);

/// Global glow multiplier (0 = flat UI, 1 = default, 1.5 = strong).
pub fn glow_k() -> f32 {
    f32::from_bits(GLOW_K.load(Ordering::Relaxed))
}

// Status.
pub const OK: Color32 = Color32::from_rgb(0x45, 0xf0, 0xa6);
pub const WARN: Color32 = Color32::from_rgb(0xff, 0xc8, 0x5a);
pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x8f, 0x57);
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x4d, 0x4d);
pub const NEUTRAL: Color32 = Color32::from_rgb(0x6f, 0x77, 0x8c);

// Item rarity (game hues, tuned for a cool dark UI).
pub const RARITY_NORMAL: Color32 = Color32::from_rgb(0xd6, 0xd9, 0xe0);
pub const RARITY_MAGIC: Color32 = Color32::from_rgb(0x8c, 0x96, 0xff);
pub const RARITY_RARE: Color32 = Color32::from_rgb(0xff, 0xf0, 0x7a);
pub const RARITY_UNIQUE: Color32 = Color32::from_rgb(0xe0, 0x87, 0x48);
pub const RARITY_GEM: Color32 = Color32::from_rgb(0x2c, 0xd3, 0xc4);
pub const RARITY_CURRENCY: Color32 = Color32::from_rgb(0xc4, 0xb6, 0x94);

// Mod lines.
pub const MOD_EXPLICIT: Color32 = Color32::from_rgb(0xa6, 0xae, 0xff);
pub const MOD_IMPLICIT: Color32 = Color32::from_rgb(0x8e, 0x98, 0xe0);
pub const MOD_ENCHANT: Color32 = Color32::from_rgb(0xb4, 0xe4, 0xff);
pub const MOD_FRACTURED: Color32 = Color32::from_rgb(0xd6, 0xbc, 0x84);
pub const MOD_DESECRATED: Color32 = Color32::from_rgb(0xd2, 0x9c, 0xff);
pub const MOD_CRAFTED: Color32 = Color32::from_rgb(0xbc, 0xc4, 0xff);

// Currencies.
pub const CUR_DIVINE: Color32 = Color32::from_rgb(0xff, 0xd8, 0x7a);
pub const CUR_EXALTED: Color32 = Color32::from_rgb(0x9c, 0xd8, 0xff);
pub const CUR_CHAOS: Color32 = Color32::from_rgb(0xff, 0x7a, 0x5c);

pub const R_SM: u8 = 6;
pub const R_MD: u8 = 9;
pub const R_LG: u8 = 14;

/// Semibold text (egui has no weight axis; bold text uses this family).
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Regular text for painted labels.
pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn rarity_color(r: Option<&valtrix_poe_data::Rarity>) -> Color32 {
    use valtrix_poe_data::Rarity::*;
    match r {
        Some(Normal) => RARITY_NORMAL,
        Some(Magic) => RARITY_MAGIC,
        Some(Rare) => RARITY_RARE,
        Some(Unique) => RARITY_UNIQUE,
        Some(Gem) => RARITY_GEM,
        Some(Currency) => RARITY_CURRENCY,
        _ => skin().text,
    }
}

pub fn currency_color(c: valtrix_pricecheck::currency::Currency) -> Color32 {
    use valtrix_pricecheck::currency::Currency::*;
    match c {
        Divine => CUR_DIVINE,
        Exalted => CUR_EXALTED,
        Chaos => CUR_CHAOS,
        Regal => Color32::from_rgb(0x8f, 0xa8, 0xff),
        Alchemy => Color32::from_rgb(0xf0, 0xc0, 0x6a),
        Vaal => Color32::from_rgb(0xff, 0x6a, 0x6a),
        Annulment => Color32::from_rgb(0xe8, 0xec, 0xf4),
        Augmentation => Color32::from_rgb(0x7c, 0xb6, 0xff),
        Transmutation => Color32::from_rgb(0xa8, 0xd4, 0xff),
        Mirror => Color32::from_rgb(0xb8, 0xf4, 0xff),
        Chance => Color32::from_rgb(0xd8, 0xb0, 0x6c),
    }
}

pub fn confidence_color(c: valtrix_pricecheck::valuation::Confidence) -> Color32 {
    use valtrix_pricecheck::valuation::Confidence::*;
    match c {
        High => OK,
        Medium => WARN,
        Low => ORANGE,
        Insufficient => NEUTRAL,
    }
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

// ---------------------------------------------------------------------------
// Neon helpers
// ---------------------------------------------------------------------------

static GRADIENT: Mutex<Option<TextureHandle>> = Mutex::new(None);

/// Horizontal accent gradient (`accent → accent2`) as an anti-aliased rounded rect.
pub fn gradient_rect(p: &Painter, rect: Rect, radius: impl Into<CornerRadius>, alpha: f32) {
    if flat() {
        p.rect_filled(rect, radius, accent().gamma_multiply(alpha.clamp(0.0, 1.0)));
        return;
    }
    let tint = Color32::from_white_alpha((alpha.clamp(0.0, 1.0) * 255.0) as u8);
    // egui paints very thin rects as plain lines (no texture): use a vertex-coloured mesh.
    if rect.height() <= 3.0 || rect.width() <= 3.0 {
        let a = alpha.clamp(0.0, 1.0);
        let (c0, c1) = (accent().gamma_multiply(a), accent2().gamma_multiply(a));
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(rect.left_top(), c0);
        mesh.colored_vertex(rect.right_top(), c1);
        mesh.colored_vertex(rect.right_bottom(), c1);
        mesh.colored_vertex(rect.left_bottom(), c0);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(mesh);
        return;
    }
    let tex = GRADIENT.lock().ok().and_then(|g| g.as_ref().map(|t| t.id()));
    match tex {
        Some(id) => {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.add(RectShape::filled(rect, radius, tint).with_texture(id, uv));
        }
        None => {
            p.rect_filled(rect, radius, accent().gamma_multiply(alpha));
        }
    }
}

/// Soft coloured glow around `rect` (painted behind whatever comes next).
/// Scaled by the user's glow intensity.
pub fn glow(p: &Painter, rect: Rect, radius: u8, color: Color32, strength: f32) {
    if flat() {
        return;
    }
    let a = (0.55 * strength.clamp(0.0, 1.0) * glow_k()).min(1.0);
    if a <= 0.005 {
        return;
    }
    let shadow = Shadow {
        offset: [0, 0],
        blur: 18,
        spread: 0,
        color: color.gamma_multiply(a),
    };
    p.add(shadow.as_shape(rect, CornerRadius::same(radius)));
}

/// Neon light strip: a thin line that tapers to nothing at both ends (so it never
/// shows hard corners), coloured `c0 → c1`, with a soft bloom above/below it.
/// `rect` is the core line; `bloom_up` / `bloom_down` are the glow heights.
pub fn light_bar(p: &Painter, rect: Rect, c0: Color32, c1: Color32, bloom_up: f32, bloom_down: f32, intensity: f32) {
    if flat() {
        return;
    }
    const N: usize = 24;
    let k = intensity.clamp(0.0, 1.0);
    let bloom_k = (k * glow_k()).min(1.5);
    // Alpha profile along the bar: soft shoulders, full in the middle.
    let profile = |t: f32| (std::f32::consts::PI * t).sin().max(0.0).powf(0.7);
    let color_at = |t: f32, a: f32| {
        // A touch of white in the middle reads as the hot core of a neon tube.
        let base = lerp_color(c0, c1, t);
        let hot = lerp_color(base, Color32::WHITE, 0.25 * profile(t));
        hot.gamma_multiply(a)
    };
    let xs: Vec<(f32, f32)> = (0..=N)
        .map(|i| {
            let t = i as f32 / N as f32;
            (rect.left() + t * rect.width(), t)
        })
        .collect();

    // Bloom: rows [top - up, top, bottom, bottom + down] with alpha [0, g, g, 0].
    let mut bloom = egui::Mesh::default();
    let ys = [
        rect.top() - bloom_up,
        rect.top(),
        rect.bottom(),
        rect.bottom() + bloom_down,
    ];
    for &(x, t) in &xs {
        let g = (0.38 * bloom_k * profile(t)).min(1.0);
        for (row, y) in ys.iter().enumerate() {
            let a = if row == 0 || row == 3 { 0.0 } else { g };
            bloom.colored_vertex(pos2(x, *y), color_at(t, a));
        }
    }
    // Core line on top.
    let mut core = egui::Mesh::default();
    for &(x, t) in &xs {
        let a = k * profile(t);
        core.colored_vertex(pos2(x, rect.top()), color_at(t, a));
        core.colored_vertex(pos2(x, rect.bottom()), color_at(t, a));
    }
    for i in 0..N as u32 {
        for row in 0..3u32 {
            let a = i * 4 + row;
            let b = (i + 1) * 4 + row;
            bloom.add_triangle(a, b, b + 1);
            bloom.add_triangle(a, b + 1, a + 1);
        }
        let (a, b) = (i * 2, (i + 1) * 2);
        core.add_triangle(a, b, b + 1);
        core.add_triangle(a, b + 1, a + 1);
    }
    p.add(bloom);
    p.add(core);
}

/// Eased 0..1 transition (cubic ease-out, mirrored on the way back): all hover /
/// selection animations go through this so the app moves with one rhythm.
pub fn anim(ctx: &egui::Context, id: egui::Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, on, secs * 1.3, egui::emath::easing::cubic_out)
}

/// Soft coloured light falling from the top edge of `rect` (`height` deep), brightest
/// in the middle and still lit at the sides. `corner` is the radius of the rounded
/// container: near the top the light follows the rounding so nothing spills outside.
pub fn aura(p: &Painter, rect: Rect, color: Color32, height: f32, alpha: f32, corner: f32) {
    const N: usize = 32;
    let a = (alpha * glow_k()).clamp(0.0, 1.0);
    if a <= 0.005 {
        return;
    }
    // Dense rows inside the corner band (to trace the arc), then evenly spaced rows.
    let corner = corner.clamp(0.0, height * 0.5);
    let mut rows: Vec<f32> = (0..6).map(|k| corner * k as f32 / 6.0).collect();
    let rest = 12;
    rows.extend((0..=rest).map(|k| corner + (height - corner) * k as f32 / rest as f32));
    let inset_at = |dy: f32| {
        if dy >= corner {
            0.0
        } else {
            let c = corner - dy;
            corner - (corner * corner - c * c).max(0.0).sqrt()
        }
    };
    let mut mesh = egui::Mesh::default();
    for i in 0..=N {
        let t = i as f32 / N as f32;
        let across = 0.5 + 0.5 * (std::f32::consts::PI * t).sin().max(0.0).powf(0.8);
        for &dy in &rows {
            let inset = inset_at(dy);
            let x = (rect.left() + t * rect.width()).clamp(rect.left() + inset, rect.right() - inset);
            // Smooth (smoothstep-squared) fall-off: no visible band where the light ends.
            let f = 1.0 - dy / height;
            let down = (f * f * (3.0 - 2.0 * f)).powf(1.6);
            mesh.colored_vertex(pos2(x, rect.top() + dy), color.gamma_multiply(a * across * down));
        }
    }
    let stride = rows.len() as u32;
    for i in 0..N as u32 {
        for row in 0..stride - 1 {
            let a0 = i * stride + row;
            let b0 = (i + 1) * stride + row;
            mesh.add_triangle(a0, b0, b0 + 1);
            mesh.add_triangle(a0, b0 + 1, a0 + 1);
        }
    }
    p.add(mesh);
}

/// Neon rim along the top of a rounded rect: follows the top edge, wraps around both
/// corners and fades down the sides over `side_h`, with a soft inner bloom.
/// The core line is painted *on* the container's 1 px border (`border` = its colour),
/// blending from border to neon, so there is never a second outline next to it.
pub fn rim_light(p: &Painter, rect: Rect, radius: f32, color: Color32, border: Color32, side_h: f32, intensity: f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let k = intensity.clamp(0.0, 1.0);
    let r = radius.min(rect.height() / 2.0).min(rect.width() / 2.0);
    // (point on the outline, inward normal, distance below the corners).
    let mut pts: Vec<(egui::Pos2, egui::Vec2, f32)> = Vec::new();
    let side_steps = 16;
    for i in (0..=side_steps).rev() {
        let d = side_h * i as f32 / side_steps as f32;
        pts.push((pos2(rect.left(), rect.top() + r + d), egui::vec2(1.0, 0.0), d));
    }
    let arc = |pts: &mut Vec<_>, c: egui::Pos2, from: f32, to: f32| {
        for i in 1..=10 {
            let a = from + (to - from) * i as f32 / 10.0;
            let dir = egui::vec2(a.cos(), a.sin());
            pts.push((c + dir * r, -dir, 0.0));
        }
    };
    arc(&mut pts, pos2(rect.left() + r, rect.top() + r), PI, PI + FRAC_PI_2);
    let top_steps = 24;
    for i in 1..top_steps {
        let x = rect.left() + r + (rect.width() - 2.0 * r) * i as f32 / top_steps as f32;
        pts.push((pos2(x, rect.top()), egui::vec2(0.0, 1.0), 0.0));
    }
    arc(
        &mut pts,
        pos2(rect.right() - r, rect.top() + r),
        PI + FRAC_PI_2,
        2.0 * PI,
    );
    for i in 0..=side_steps {
        let d = side_h * i as f32 / side_steps as f32;
        pts.push((pos2(rect.right(), rect.top() + r + d), egui::vec2(-1.0, 0.0), d));
    }

    let fade = |d: f32| {
        let f = (1.0 - d / side_h.max(1.0)).clamp(0.0, 1.0);
        f * f * (3.0 - 2.0 * f)
    };
    let bloom_k = (k * glow_k()).min(1.5);
    // Inward bloom depth: shallower than the corner radius, or the arc's normals cross.
    let depth = (r - 2.0).clamp(4.0, 16.0);
    let mut core = egui::Mesh::default();
    let mut bloom = egui::Mesh::default();
    for &(pt, n, d) in &pts {
        let a = fade(d);
        let line = lerp_color(border, color, 0.9 * k * a);
        core.colored_vertex(pt - n * 0.5, line);
        core.colored_vertex(pt + n * 1.0, line);
        bloom.colored_vertex(pt + n * 1.0, color.gamma_multiply((0.26 * bloom_k * a).min(1.0)));
        bloom.colored_vertex(pt + n * depth, Color32::TRANSPARENT);
    }
    for i in 0..(pts.len() as u32 - 1) {
        let (a, b) = (i * 2, (i + 1) * 2);
        for m in [&mut core, &mut bloom] {
            m.add_triangle(a, b, b + 1);
            m.add_triangle(a, b + 1, a + 1);
        }
    }
    p.add(bloom);
    p.add(core);
}

// ---------------------------------------------------------------------------
// Currency icons (game art from the official trade site; see assets/currency/SOURCE.txt)
// ---------------------------------------------------------------------------

static CURRENCY_ICONS: OnceLock<Vec<Option<TextureHandle>>> = OnceLock::new();

/// Icon files by trade id, in [`Currency::ALL`] order.
const CURRENCY_PNGS: [(&str, &[u8]); 11] = [
    ("exalted", include_bytes!("../assets/currency/exalted.png")),
    ("divine", include_bytes!("../assets/currency/divine.png")),
    ("chaos", include_bytes!("../assets/currency/chaos.png")),
    ("regal", include_bytes!("../assets/currency/regal.png")),
    ("alch", include_bytes!("../assets/currency/alch.png")),
    ("vaal", include_bytes!("../assets/currency/vaal.png")),
    ("annul", include_bytes!("../assets/currency/annul.png")),
    ("aug", include_bytes!("../assets/currency/aug.png")),
    ("transmute", include_bytes!("../assets/currency/transmute.png")),
    ("mirror", include_bytes!("../assets/currency/mirror.png")),
    ("chance", include_bytes!("../assets/currency/chance.png")),
];

fn load_png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map_err(|e| tracing::warn!("currency icon {name}: {e}"))
        .ok()?
        .to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(format!("cur-{name}"), color, crate::icons::PICTURE))
}

/// Game icon texture for a currency, if it loaded.
pub fn currency_texture(c: valtrix_pricecheck::currency::Currency) -> Option<egui::TextureId> {
    CURRENCY_ICONS.get()?.get(c.index())?.as_ref().map(|t| t.id())
}

fn gradient_image() -> ColorImage {
    let w = 64;
    let mut img = ColorImage::filled([w, 1], Color32::TRANSPARENT);
    for x in 0..w {
        img[(x, 0)] = lerp_color(accent(), accent2(), x as f32 / (w - 1) as f32);
    }
    img
}

// ---------------------------------------------------------------------------
// Style
// ---------------------------------------------------------------------------

/// The interface font. `Game`: small capitals close to the game's own (Alegreya Sans SC)
/// for Latin letters and digits, Philosopher for Cyrillic, as Exiled Exchange 2 pairs
/// them; digits are lining and of equal width. `Clean`: Noto Sans for both.
fn fonts(choice: FontChoice) -> FontDefinitions {
    let mut f = FontDefinitions::default();
    // Keep egui's defaults as fallbacks (symbols such as ✕).
    let fallback = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let faces: &[(&str, &'static [u8], f32)] = match choice {
        FontChoice::Game => &[
            // Its letters are small for the point size.
            (
                "latin",
                include_bytes!("../assets/fonts/alegreya-sans-sc-500.ttf"),
                1.16,
            ),
            (
                "latin-bold",
                include_bytes!("../assets/fonts/alegreya-sans-sc-700.ttf"),
                1.16,
            ),
            ("cyrillic", include_bytes!("../assets/fonts/philosopher-400.ttf"), 1.12),
            (
                "cyrillic-bold",
                include_bytes!("../assets/fonts/philosopher-700.ttf"),
                1.12,
            ),
        ],
        FontChoice::Clean => &[
            ("latin", include_bytes!("../assets/fonts/noto-sans-400.ttf"), 1.0),
            ("latin-bold", include_bytes!("../assets/fonts/noto-sans-600.ttf"), 1.0),
        ],
    };
    for (name, bytes, scale) in faces {
        let tweak = egui::FontTweak {
            scale: *scale,
            ..Default::default()
        };
        f.font_data
            .insert((*name).to_owned(), FontData::from_static(bytes).tweak(tweak).into());
    }
    let semibold = FontFamily::Name("semibold".into());
    for (family, own) in [
        (FontFamily::Proportional, ["latin", "cyrillic"]),
        (semibold, ["latin-bold", "cyrillic-bold"]),
    ] {
        let chain = own
            .iter()
            .filter(|n| f.font_data.contains_key(**n))
            .map(|n| (*n).to_owned())
            .chain(fallback.iter().cloned());
        f.families.insert(family, chain.collect::<Vec<_>>());
    }
    f
}

/// The font the context was last given (`u32::MAX` = none yet).
static FONT: AtomicU32 = AtomicU32::new(u32::MAX);

/// Switches the theme and accent palette: updates the surface colours, the colour getters, the gradient texture and
/// the egui visuals (selection, hover, active colours). Cheap enough to call while a
/// colour picker is being dragged.
pub fn set_palette(ctx: &egui::Context, pal: Palette) {
    PRIMARY.store(pack(pal.primary), Ordering::Relaxed);
    SECONDARY.store(pack(pal.secondary), Ordering::Relaxed);
    GLOW_K.store(pal.glow.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
    if FONT.swap(pal.font as u32, Ordering::Relaxed) != pal.font as u32 {
        ctx.set_fonts(fonts(pal.font));
    }
    store_skin(Skin::of(pal.theme));
    THEME_FLAT.store(!pal.theme.neon(), Ordering::Relaxed);
    if let Ok(mut g) = GRADIENT.lock() {
        match g.as_mut() {
            Some(tex) => tex.set(gradient_image(), TextureOptions::LINEAR),
            None => *g = Some(ctx.load_texture("valtrix-accent-gradient", gradient_image(), TextureOptions::LINEAR)),
        }
    }
    ctx.set_visuals(visuals());
    ctx.request_repaint();
}

/// Applies the Valtrix style to every viewport of the context.
pub fn apply(ctx: &egui::Context, scale: f32, pal: Palette) {
    ctx.set_fonts(fonts(pal.font));
    FONT.store(pal.font as u32, Ordering::Relaxed);
    CURRENCY_ICONS.get_or_init(|| {
        debug_assert!(
            valtrix_pricecheck::currency::Currency::ALL
                .iter()
                .zip(CURRENCY_PNGS)
                .all(|(c, (id, _))| c.trade_id() == id)
        );
        CURRENCY_PNGS
            .iter()
            .map(|(id, bytes)| load_png(ctx, id, bytes))
            .collect()
    });

    set_palette(ctx, pal);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 7.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.window_margin = Margin::same(14);
        s.spacing.slider_width = 150.0;
        s.spacing.slider_rail_height = 4.0;
        s.spacing.combo_width = 120.0;
        s.spacing.icon_width = 16.0;
        s.spacing.icon_width_inner = 8.0;
        // Quiet scrollbar: a thin floating handle that is almost invisible until the
        // pointer is over the scroll area, and a reserved gutter so it never covers controls.
        let sc = &mut s.spacing.scroll;
        sc.floating = true;
        sc.bar_width = 6.0;
        sc.floating_width = 3.0;
        sc.floating_allocated_width = 8.0;
        sc.bar_inner_margin = 2.0;
        sc.bar_outer_margin = 1.0;
        sc.handle_min_length = 24.0;
        sc.foreground_color = false;
        sc.dormant_background_opacity = 0.0;
        sc.active_background_opacity = 0.0;
        sc.interact_background_opacity = 0.15;
        sc.dormant_handle_opacity = 0.0;
        sc.active_handle_opacity = 0.45;
        sc.interact_handle_opacity = 0.85;
        s.animation_time = 0.2;
        s.text_styles = [
            (TextStyle::Heading, semibold(22.0)),
            (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(13.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace)),
        ]
        .into();
    });
    // Mouse-wheel notch → points. egui's native default is 40; twice that feels
    // better on the long Build and Economy pages.
    ctx.options_mut(|o| o.input_options.line_scroll_speed = 80.0);
    ctx.set_zoom_factor(scale.clamp(0.7, 1.6));
}

/// egui's own widget colours from the current [`skin`] and accent.
pub fn visuals() -> Visuals {
    let (accent, accent_hi, accent_lo) = (accent(), accent_hi(), accent_lo());
    let mut v = Visuals::dark();
    v.override_text_color = Some(skin().text);
    v.weak_text_color = Some(skin().text_dim);
    v.panel_fill = skin().bg1;
    v.window_fill = skin().bg2;
    v.window_stroke = Stroke::new(1.0, skin().border);
    v.window_corner_radius = CornerRadius::same(R_LG);
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(160),
    };
    v.menu_corner_radius = CornerRadius::same(R_MD);
    v.faint_bg_color = skin().bg2;
    v.extreme_bg_color = skin().bg0;
    v.text_edit_bg_color = Some(skin().bg0);
    v.hyperlink_color = accent;
    v.warn_fg_color = WARN;
    v.error_fg_color = DANGER;
    v.selection.bg_fill = accent.gamma_multiply(0.28);
    v.selection.stroke = Stroke::new(1.0, accent);
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let w = &mut v.widgets;
    let r = CornerRadius::same(control_radius());
    w.noninteractive.bg_fill = skin().bg2;
    w.noninteractive.weak_bg_fill = skin().bg2;
    w.noninteractive.bg_stroke = Stroke::new(1.0, skin().border_soft);
    w.noninteractive.fg_stroke = Stroke::new(1.0, skin().text_dim);
    w.noninteractive.corner_radius = r;

    w.inactive.bg_fill = skin().bg3;
    w.inactive.weak_bg_fill = skin().bg3;
    w.inactive.bg_stroke = Stroke::new(1.0, skin().border_soft);
    w.inactive.fg_stroke = Stroke::new(1.0, skin().text);
    w.inactive.corner_radius = r;

    w.hovered.bg_fill = skin().bg4;
    w.hovered.weak_bg_fill = skin().bg4;
    w.hovered.bg_stroke = Stroke::new(1.0, accent.gamma_multiply(0.55));
    w.hovered.fg_stroke = Stroke::new(1.0, accent_hi);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;

    w.active.bg_fill = accent_lo;
    w.active.weak_bg_fill = accent_lo;
    w.active.bg_stroke = Stroke::new(1.0, accent);
    w.active.fg_stroke = Stroke::new(1.0, accent_hi);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;

    w.open = w.active;
    v
}
