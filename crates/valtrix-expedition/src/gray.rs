// free signals: https://194-242-56-10.sslip.io/m/gh
//! A grey picture and the few operations the panel reader needs.

#[derive(Clone)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Gray {
    /// From BGRA rows.
    pub fn from_bgra(w: usize, h: usize, bgra: &[u8]) -> Self {
        let px = bgra
            .as_chunks::<4>()
            .0
            .iter()
            .take(w * h)
            .map(|p| ((u32::from(p[0]) * 29 + u32::from(p[1]) * 150 + u32::from(p[2]) * 77) >> 8) as u8)
            .collect();
        Self { w, h, px }
    }

    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }

    /// The part `x0..x1`, `y0..y1` (clamped to the picture).
    pub fn crop(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> Self {
        let (x1, y1) = (x1.min(self.w), y1.min(self.h));
        let (x0, y0) = (x0.min(x1), y0.min(y1));
        let mut px = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            px.extend_from_slice(&self.px[y * self.w + x0..y * self.w + x1]);
        }
        Self {
            w: x1 - x0,
            h: y1 - y0,
            px,
        }
    }

    /// Scaled to `w` × `h`: area average when shrinking, cubic when enlarging.
    pub fn resized(&self, w: usize, h: usize) -> Self {
        let across = weights(self.w, w);
        let down = weights(self.h, h);
        // Rows first, then columns.
        let mut mid = vec![0.0f32; w * self.h];
        for y in 0..self.h {
            let row = &self.px[y * self.w..(y + 1) * self.w];
            for (x, (from, ks)) in across.iter().enumerate() {
                mid[y * w + x] = ks.iter().zip(&row[*from..]).map(|(k, &v)| k * f32::from(v)).sum();
            }
        }
        let mut px = Vec::with_capacity(w * h);
        let mut line = vec![0.0f32; w];
        for (from, ks) in &down {
            line.fill(0.0);
            for (i, k) in ks.iter().enumerate() {
                for (a, b) in line.iter_mut().zip(&mid[(from + i) * w..(from + i + 1) * w]) {
                    *a += k * b;
                }
            }
            px.extend(line.iter().map(|v| v.round().clamp(0.0, 255.0) as u8));
        }
        Self { w, h, px }
    }
}

/// For every target position: the first source position and the weights from there on.
fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            if step > 1.0 {
                let (a, b) = (i as f32 * step, ((i + 1) as f32 * step).min(from as f32));
                let first = (a as usize).min(from - 1);
                let last = (b.ceil() as usize).clamp(first + 1, from);
                let ks = (first..last)
                    .map(|s| ((b.min(s as f32 + 1.0) - a.max(s as f32)) / (b - a)).max(0.0))
                    .collect();
                (first, ks)
            } else {
                let center = (i as f32 + 0.5) * step - 0.5;
                let base = center.floor() as i64;
                let first = (base - 1).clamp(0, from as i64 - 1) as usize;
                let last = (base + 2).clamp(0, from as i64 - 1) as usize;
                let mut ks = vec![0.0f32; last - first + 1];
                for s in base - 1..=base + 2 {
                    let at = s.clamp(0, from as i64 - 1) as usize;
                    ks[at - first] += cubic(center - s as f32);
                }
                (first, ks)
            }
        })
        .collect()
}

/// Cubic kernel with a = -0.75 (the one the models were trained with).
fn cubic(d: f32) -> f32 {
    const A: f32 = -0.75;
    let d = d.abs();
    if d <= 1.0 {
        ((A + 2.0) * d - (A + 3.0)) * d * d + 1.0
    } else if d < 2.0 {
        (((d - 5.0) * d + 8.0) * d - 4.0) * A
    } else {
        0.0
    }
}
