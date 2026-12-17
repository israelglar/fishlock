//! How rock meets the sand. Nothing on a sea floor ends in a ruler line: the sand lies a little
//! below the ground line in front of a rock's middle and climbs against its flanks. Boulders and
//! the arch's feet share this edge.

use super::Pen;
use crate::noise::{bayer, n1};
use crate::render::pixel::ground::SAND;

/// Columns the sand keeps sloping down beyond the rock.
pub const SKIRT: i32 = 4;

/// One foot of rock standing in the sand, in the pen's local columns.
pub struct Foot {
    /// First and last column of rock at the ground line.
    pub x0: i32,
    pub x1: i32,
    pub seed: i32,
}

impl Foot {
    /// Rows the sand stands above the ground line at column `x`; negative where rock shows below it.
    pub fn rise(&self, x: i32) -> i32 {
        let half = f64::from(self.x1 - self.x0 + 1) / 2.0;
        let mid = f64::from(self.x0 + self.x1) / 2.0;
        let u = (f64::from(x) - mid).abs() / half.max(1.0);
        // Each flank has its own height, so the two sides never match.
        let flank = 1.2 + 1.8 * n1(if f64::from(x) < mid { 0.5 } else { 7.5 }, self.seed);
        let v = if u <= 1.0 {
            let k = u.powf(2.2);
            // The wave is stronger than the noise, so the noise can never iron it flat. Together
            // they stay within 2.3 rows, so the middle always dips.
            let noise = 1.8 * (n1(f64::from(x) / 5.0, self.seed + 5) - 0.5);
            let wave = 1.4 * (f64::from(x) / 2.1 + f64::from(self.seed)).sin();
            let wobble = noise + wave;
            -2.8 + (2.8 + flank) * k + (1.0 - k) * wobble
        } else {
            let out = (u - 1.0) * half / f64::from(SKIRT);
            flank * (1.0 - out).max(0.0)
        };
        v.round() as i32
    }

    /// The sand heaped above the ground line. `ground(x)` is the local row of the first ground row
    /// in column `x`. Draw it after the rock, which must stop above `ground(x) - rise(x)`.
    pub fn draw_sand(&self, p: &mut Pen, ground: &dyn Fn(i32) -> i32) {
        for x in self.x0 - SKIRT..=self.x1 + SKIRT {
            let rise = self.rise(x);
            for d in 0..rise {
                let s = match d {
                    0 => 5,
                    1 => 4,
                    _ => 3 + usize::from(bayer(x, d) > 0.5),
                };
                p.put_sand(x, ground(x) - rise + d, SAND[s]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sand_dips_before_the_middle_and_climbs_both_flanks_unevenly() {
        for seed in 0..1000 {
            let f = Foot { x0: -15, x1: 15, seed };
            let rises: Vec<i32> = (-15..=15).map(|x| f.rise(x)).collect();
            assert!(f.rise(0) <= -1, "seed {seed}: sand does not dip: {rises:?}");
            assert!(f.rise(-15) >= 1 && f.rise(15) >= 1, "seed {seed}: sand does not climb: {rises:?}");
            assert!(rises.iter().all(|r| (-5..=4).contains(r)), "seed {seed}: {rises:?}");
            // Never a ruler line: no flat run of half the width.
            let mut run = 1;
            for w in rises.windows(2) {
                run = if w[0] == w[1] { run + 1 } else { 1 };
                assert!(run <= 12, "seed {seed}: flat for {run} columns: {rises:?}");
            }
            assert_eq!(f.rise(-15 - SKIRT), 0);
            assert_eq!(f.rise(15 + SKIRT), 0);
        }
    }
}
