/// SplitMix64: tiny, fast, fully deterministic across processes.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }
    /// One of `items`, chosen with odds proportional to its weight (the last one if rounding
    /// leaves none); one draw, even for an empty list, which gives None.
    pub fn weighted<'a, T>(&mut self, items: &'a [(T, f64)]) -> Option<&'a T> {
        let mut left = self.f64() * items.iter().map(|i| i.1).sum::<f64>();
        let hit = items.iter().find(|i| {
            left -= i.1;
            left < 0.0
        });
        hit.or(items.last()).map(|i| &i.0)
    }
}

/// Derive a new seed from two values (used for per-segment scenes).
pub fn mix(a: u64, b: u64) -> u64 {
    Rng::new(a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)).next_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn f64_in_unit_interval() {
        let mut r = Rng::new(1);
        for _ in 0..10_000 {
            let v = r.f64();
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn weighted_follows_the_weights_and_survives_an_empty_list() {
        let mut r = Rng::new(5);
        let items = [("a", 1.0), ("b", 3.0), ("c", 0.0)];
        let mut n = [0u32; 3];
        for _ in 0..4000 {
            let got = *r.weighted(&items).unwrap();
            n[["a", "b", "c"].iter().position(|&k| k == got).unwrap()] += 1;
        }
        assert!(n[0] > 800 && n[0] < 1200 && n[1] > 2800 && n[2] == 0, "{n:?}");
        assert!(r.weighted::<u8>(&[]).is_none());
    }

    #[test]
    fn mix_separates_segments() {
        assert_ne!(mix(7, 0), mix(7, 1));
        assert_eq!(mix(7, 3), mix(7, 3));
    }
}
