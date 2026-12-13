//! Small seeded random generator (SplitMix64): the same seed and the same actions give
//! the same results, so a crafting session can be replayed.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: usize) -> usize {
        debug_assert!(n > 0);
        ((self.next_u64() as u128 * n as u128) >> 64) as usize
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A value in `[min, max]` on the grid of `decimals` decimals (game rolls are
    /// integers or tenths).
    pub fn roll(&mut self, min: f64, max: f64, decimals: u8) -> f64 {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        let scale = 10f64.powi(i32::from(decimals));
        let (a, b) = ((lo * scale).round() as i64, (hi * scale).round() as i64);
        let steps = (b - a).max(0) as usize + 1;
        (a + self.below(steps) as i64) as f64 / scale
    }

    /// A fresh seed from the clock (for "New seed").
    pub fn time_seed() -> u64 {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        Rng::new(nanos).next_u64()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_in_range() {
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut r = Rng::new(1);
        for _ in 0..1000 {
            let v = r.roll(5.0, 8.0, 0);
            assert!((5.0..=8.0).contains(&v) && v.fract() == 0.0);
            let d = r.roll(0.1, 0.3, 1);
            assert!((0.1..=0.3 + 1e-9).contains(&d));
            assert!(r.below(3) < 3);
        }
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
    }
}
