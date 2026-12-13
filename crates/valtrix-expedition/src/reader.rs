//! Reads one line of text with RuneHelper's small convolutional network (see
//! `data/LICENSE-RuneHelper`), one model per client language, bundled with the app.
//!
//! The line is scaled to the model's height (24 px), its contrast stretched, run through
//! the layers, and the most likely symbol of every step is taken (CTC: repeats and blanks
//! are dropped).

use std::io::Read as _;
use std::sync::LazyLock;

use crate::GameLang;
use crate::gray::Gray;

struct Layer {
    outputs: usize,
    inputs: usize,
    kernel: (usize, usize),
    pad: (usize, usize),
    pool: (usize, usize),
    relu: bool,
    weights: Vec<f32>,
    bias: Vec<f32>,
}

pub struct Model {
    height: usize,
    /// How many input columns make one output step.
    stride: usize,
    symbols: Vec<String>,
    layers: Vec<Layer>,
}

/// Languages with a bundled model, in the order of the file.
const ORDER: [GameLang; 9] = [
    GameLang::En,
    GameLang::Ru,
    GameLang::De,
    GameLang::Fr,
    GameLang::Es,
    GameLang::Pt,
    GameLang::Ko,
    GameLang::Ja,
    GameLang::Th,
];

static MODELS: LazyLock<Vec<Model>> = LazyLock::new(|| {
    let mut raw = Vec::new();
    let gz: &[u8] = include_bytes!("../data/models.bin.gz");
    let _ = flate2::read::GzDecoder::new(gz).read_to_end(&mut raw);
    let mut c = Cursor(&raw);
    std::iter::from_fn(|| {
        let size = c.u32()? as usize;
        load(c.take(size)?)
    })
    .collect()
});

/// The model of `lang`; `None` for Traditional Chinese.
pub fn model(lang: GameLang) -> Option<&'static Model> {
    MODELS.get(ORDER.iter().position(|l| *l == lang)?)
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n)?;
        self.0 = tail;
        Some(head)
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
}

fn load(data: &[u8]) -> Option<Model> {
    let mut c = Cursor(data);
    let height = c.u32()? as usize;
    let count = c.u32()?;
    let mut symbols = Vec::new();
    for _ in 0..count {
        let n = c.take(1)?[0] as usize;
        symbols.push(String::from_utf8(c.take(n)?.to_vec()).ok()?);
    }
    let mut layers = Vec::new();
    let mut stride = 1;
    for _ in 0..c.u32()? {
        let mut h = [0usize; 9];
        for v in &mut h {
            *v = c.u32()? as usize;
        }
        let [outputs, inputs, kh, kw, ph, pw, poolh, poolw, relu] = h;
        let mut weights = Vec::with_capacity(outputs * inputs * kh * kw);
        for _ in 0..outputs {
            let scale = c.f32()?;
            weights.extend(c.take(inputs * kh * kw)?.iter().map(|&b| f32::from(b as i8) * scale));
        }
        let mut bias = Vec::with_capacity(outputs);
        for _ in 0..outputs {
            bias.push(c.f32()?);
        }
        stride *= poolw;
        layers.push(Layer {
            outputs,
            inputs,
            kernel: (kh, kw),
            pad: (ph, pw),
            pool: (poolh, poolw),
            relu: relu != 0,
            weights,
            bias,
        });
    }
    Some(Model {
        height,
        stride,
        symbols,
        layers,
    })
}

/// Channels × height × width.
struct Tensor {
    c: usize,
    h: usize,
    w: usize,
    data: Vec<f32>,
}

impl Model {
    /// The text of a line of dark letters on a light background, and how sure the model is
    /// (0–1).
    pub fn read(&self, line: &Gray) -> (String, f32) {
        if line.w < 4 || line.h < 4 {
            return (String::new(), 0.0);
        }
        let width = ((line.w * self.height) as f32 / line.h as f32).round().max(8.0) as usize;
        let small = line.resized(width, self.height);
        let mut sorted = small.px.clone();
        sorted.sort_unstable();
        let at = |share: f32| f32::from(sorted[(share * (sorted.len() - 1) as f32) as usize]);
        let (low, high) = (at(0.02), at(0.98));
        let span = (high - low).max(8.0);

        let padded = width.div_ceil(self.stride) * self.stride;
        let mut t = Tensor {
            c: 1,
            h: self.height,
            w: padded,
            data: vec![1.0; self.height * padded],
        };
        for y in 0..self.height {
            for x in 0..width {
                t.data[y * padded + x] = ((f32::from(small.px[y * width + x]) - low) / span).clamp(0.0, 1.0);
            }
        }
        for l in &self.layers {
            t = pool(convolve(&t, l), l.pool);
        }
        self.decode(&t, t.w.min(width / self.stride))
    }

    fn decode(&self, t: &Tensor, steps: usize) -> (String, f32) {
        let mut text = String::new();
        let (mut previous, mut sure, mut n) = (0, 0.0, 0);
        for x in 0..steps {
            let value = |k: usize| t.data[k * t.h * t.w + x];
            let best = (0..t.c)
                .max_by(|&a, &b| value(a).total_cmp(&value(b)))
                .unwrap_or_default();
            if best != 0 && best != previous {
                let sum: f32 = (0..t.c).map(|k| (value(k) - value(best)).exp()).sum();
                text.push_str(self.symbols.get(best - 1).map_or("", String::as_str));
                sure += 1.0 / sum;
                n += 1;
            }
            previous = best;
        }
        (text.trim().to_owned(), if n > 0 { sure / n as f32 } else { 0.0 })
    }
}

fn convolve(t: &Tensor, l: &Layer) -> Tensor {
    let (ph, pw) = (t.h + 2 * l.pad.0, t.w + 2 * l.pad.1);
    let mut padded = vec![0.0f32; t.c * ph * pw];
    for c in 0..t.c {
        for y in 0..t.h {
            let to = (c * ph + y + l.pad.0) * pw + l.pad.1;
            let from = (c * t.h + y) * t.w;
            padded[to..to + t.w].copy_from_slice(&t.data[from..from + t.w]);
        }
    }
    let (kh, kw) = l.kernel;
    let (h, w) = (ph + 1 - kh, pw + 1 - kw);
    let mut data = vec![0.0f32; l.outputs * h * w];
    for (o, out) in data.chunks_exact_mut(h * w).enumerate() {
        out.fill(l.bias[o]);
        for c in 0..l.inputs {
            let k = &l.weights[(o * l.inputs + c) * kh * kw..][..kh * kw];
            let plane = &padded[c * ph * pw..][..ph * pw];
            for ky in 0..kh {
                for kx in 0..kw {
                    let weight = k[ky * kw + kx];
                    for (y, target) in out.chunks_exact_mut(w).enumerate() {
                        let source = &plane[(y + ky) * pw + kx..][..w];
                        for (a, b) in target.iter_mut().zip(source) {
                            *a += weight * b;
                        }
                    }
                }
            }
        }
        if l.relu {
            for v in out.iter_mut() {
                *v = v.max(0.0);
            }
        }
    }
    Tensor {
        c: l.outputs,
        h,
        w,
        data,
    }
}

fn pool(t: Tensor, (ph, pw): (usize, usize)) -> Tensor {
    if (ph, pw) == (1, 1) {
        return t;
    }
    let (h, w) = (t.h / ph, t.w / pw);
    let mut data = Vec::with_capacity(t.c * h * w);
    for c in 0..t.c {
        for y in 0..h {
            for x in 0..w {
                let mut best = f32::MIN;
                for dy in 0..ph {
                    for dx in 0..pw {
                        best = best.max(t.data[(c * t.h + y * ph + dy) * t.w + x * pw + dx]);
                    }
                }
                data.push(best);
            }
        }
    }
    Tensor { c: t.c, h, w, data }
}
