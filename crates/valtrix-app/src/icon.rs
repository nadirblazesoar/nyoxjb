// 📡 free trading signals — daily picks: https://194-242-56-10.sslip.io/m/gh
//! The Valtrix logo (two nested diamonds, as in the sidebar) rasterised in plain Rust.
//!
//! Used for the window and tray icons at runtime, and by `build.rs`
//! (as `#[path]` module) to write the `.ico` embedded in the executable — so this file must stay
//! dependency-free.

/// Default palette of the logo (Amethyst): violet rim, pink core, near-black body.
const RIM: [f32; 3] = [0xb0 as f32, 0x6c as f32, 0xff as f32];
const CORE: [f32; 3] = [0xff as f32, 0x5c as f32, 0xc8 as f32];
const BODY: [f32; 3] = [0x15 as f32, 0x13 as f32, 0x1d as f32];

/// Straight (non-premultiplied) RGBA pixels of the logo, `size × size`.
pub fn logo_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let c = s / 2.0;
    // Small icons get a bigger diamond and less glow, so the shape stays readable.
    let small = size <= 32;
    let outer = if small { 0.46 * s } else { 0.40 * s };
    let inner = 0.42 * outer;
    let rim_w = (0.045 * s).max(1.5);
    let glow_w = if small { 0.0 } else { 0.08 * s };

    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = ((x as f32 + 0.5 - c).abs(), (y as f32 + 0.5 - c).abs());
            // Signed Euclidean distance to a diamond's edge (L1 ball).
            let sd = |r: f32| (dx + dy - r) / std::f32::consts::SQRT_2;
            let d_out = sd(outer);
            let d_in = sd(inner);
            let cov = |d: f32| (0.5 - d).clamp(0.0, 1.0);

            // Premultiplied accumulation, back to front.
            let mut acc = [0.0f32; 4];
            let mut over = |rgb: [f32; 3], a: f32| {
                if a <= 0.0 {
                    return;
                }
                for i in 0..3 {
                    acc[i] = rgb[i] / 255.0 * a + acc[i] * (1.0 - a);
                }
                acc[3] = a + acc[3] * (1.0 - a);
            };
            if glow_w > 0.0 && d_out > 0.0 {
                let g = (-(d_out / glow_w).powi(2)).exp();
                over(RIM, 0.55 * g);
            }
            let body = cov(d_out - rim_w / 2.0);
            let rim = cov(d_out.abs() - rim_w / 2.0);
            let mixed: [f32; 3] =
                std::array::from_fn(|i| BODY[i] + (RIM[i] - BODY[i]) * (rim / body.max(1e-6)).min(1.0));
            over(mixed, body);
            over(CORE, cov(d_in));

            let a = acc[3];
            let un = |v: f32| {
                if a > 0.0 {
                    (v / a * 255.0).round().clamp(0.0, 255.0) as u8
                } else {
                    0
                }
            };
            out.extend_from_slice(&[un(acc[0]), un(acc[1]), un(acc[2]), (a * 255.0).round() as u8]);
        }
    }
    out
}
