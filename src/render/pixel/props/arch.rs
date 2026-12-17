//! The rock arch (not in the mockup): two uneven pillars of cobbled rock with a thin, asymmetric
//! bridge over a natural passage, in the cliffs' ROCK shades with MOSS on every upward face.
//! The silhouette is built as a solid mask from seeded noise, then shaded cell by cell.
//! About 100 x 73 art px; the passage stays at least 35 px wide for most of its height, so fish
//! show through it.

use super::Pen;
use crate::noise::{bayer, hash2, n1};
use crate::render::pixel::frame::PX;
use crate::render::pixel::ground::{rock_c, MOSS, ROCK};

/// Half width of the footprint in art px, and rows above the base the arch may reach.
const HALF_W: i32 = 50;
const MAX_H: i32 = 72;
/// Rows drawn below the base line (the feet are sunk in the sand).
const SUNK: i32 = 2;

/// Solid mask in (column, height) with column 0 at -HALF_W and height 0 on the base row;
/// heights run from -SUNK.
struct Mask {
    w: usize,
    h: usize,
    cells: Vec<bool>,
}

impl Mask {
    fn at(&self, x: i32, h: i32) -> bool {
        let (c, r) = (x + HALF_W, h + SUNK);
        c >= 0 && r >= 0 && (c as usize) < self.w && (r as usize) < self.h && self.cells[r as usize * self.w + c as usize]
    }
}

/// Seeded shape knobs, in art px.
struct Shape {
    s: i32,
    /// Centre and half width of the passage floor, ceiling height at the middle.
    xc: f64,
    a: f64,
    ceil: f64,
    /// Height of the bridge's top at the left pillar, over the passage and at the right pillar.
    top: [f64; 3],
}

impl Shape {
    fn new(seed: u64) -> Shape {
        let u = |k: u32| ((seed >> k) & 0xff) as f64 / 255.0;
        Shape {
            s: (seed % 991) as i32 + 3,
            xc: -4.0 + 8.0 * u(8),
            a: 20.0 + 3.0 * u(16),
            ceil: 47.0 + 6.0 * u(24),
            top: [64.0 + 6.0 * u(32), 70.0 + 2.0 * u(40), 56.0 + 8.0 * u(48)],
        }
    }

    fn noise(&self, x: f64, lane: i32) -> f64 {
        n1(x, self.s + lane) - 0.5
    }

    /// Outer silhouette: left and right edge at height `h`, wide feet that narrow to a waist.
    fn outer(&self, h: f64) -> (f64, f64) {
        let foot = (-h / 9.0).exp();
        let left = -44.0 - 6.5 * foot + 7.0 * self.noise(h / 7.0, 1) - 3.0 * (h / 70.0);
        let right = 43.0 + 6.5 * foot + 8.0 * self.noise(h / 6.0, 2) + 4.0 * (h / 70.0).powi(2);
        (left, right)
    }

    /// Top of the mass at column `x`.
    fn top(&self, x: f64) -> f64 {
        let t = (x + 50.0) / 100.0;
        let base = if t < 0.3 {
            lerp(self.top[0] - 12.0, self.top[0], t / 0.3)
        } else if t < 0.5 {
            lerp(self.top[0], self.top[1], (t - 0.3) / 0.2)
        } else if t < 0.75 {
            lerp(self.top[1], self.top[2] + 4.0, (t - 0.5) / 0.25)
        } else {
            lerp(self.top[2] + 4.0, self.top[2] - 12.0, (t - 0.75) / 0.25)
        };
        (base + 5.0 * self.noise(x / 4.0, 3) + 2.5 * self.noise(x / 1.7, 4) + 2.0).min(f64::from(MAX_H))
    }

    /// Is (x, h) inside the passage?
    fn hole(&self, x: f64, h: f64) -> bool {
        let half = self.a + 3.0 * self.noise(h / 5.0, 5);
        let dx = (x - self.xc).abs();
        if dx >= half {
            return false;
        }
        let curve = (1.0 - (dx / half).powi(2)).sqrt();
        h < 28.0 + (self.ceil - 28.0) * curve.powf(0.55) + 2.0 * self.noise(x / 3.0, 6)
    }

    fn solid(&self, x: i32, h: i32) -> bool {
        let (xf, hf) = (f64::from(x) + 0.5, f64::from(h));
        let (l, r) = self.outer(hf.max(0.0));
        xf > l && xf < r && hf < self.top(xf) && !self.hole(xf, hf)
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn mask(shape: &Shape) -> Mask {
    let (w, h) = ((2 * HALF_W) as usize, (MAX_H + SUNK + 1) as usize);
    let mut cells = vec![false; w * h];
    for r in 0..h {
        for c in 0..w {
            cells[r * w + c] = shape.solid(c as i32 - HALF_W, r as i32 - SUNK);
        }
    }
    Mask { w, h, cells }
}

pub fn draw(p: &mut Pen, seed: u64) {
    let shape = Shape::new(seed);
    let m = mask(&shape);
    let (gx, gy) = ((seed >> 4) as i32 % 300, (seed >> 24) as i32 % 300);
    for h in -SUNK..=MAX_H {
        for x in -HALF_W..HALF_W {
            if !m.at(x, h) {
                continue;
            }
            let c = shade(&m, &shape, x, h, gx, gy);
            p.pl_hex(f64::from(x), f64::from(-h), c);
        }
    }
}

/// Rows of solid rock above (x, h) up to the first open cell, capped.
fn depth_below_air(m: &Mask, x: i32, h: i32) -> i32 {
    let mut d = 0;
    while d < 6 && m.at(x, h + 1 + d) {
        d += 1;
    }
    if d == 6 {
        6
    } else {
        d
    }
}

fn shade(m: &Mask, shape: &Shape, x: i32, h: i32, gx: i32, gy: i32) -> u32 {
    let base = rock_c(f64::from(x + gx) * PX, f64::from(-h + gy) * PX, shape.s, bayer(x, h)) as i32;
    let mut s = base + i32::from(h > 36 && x < 12) - i32::from(x > 14) - i32::from(h < 8);
    // Left and top faces catch the light; undersides and right faces are dark.
    if !m.at(x - 1, h) && !m.at(x - 1, h + 1) {
        s += 1;
    }
    if !m.at(x, h - 1) || !m.at(x, h - 2) {
        s -= 2;
    }
    if !m.at(x + 1, h) {
        s -= 1;
    }
    let d = depth_below_air(m, x, h);
    let mx = hash2(x, shape.s + 11);
    // Moss on every upward face, longer in a few columns where it hangs over the edge.
    let reach = 1 + if mx > 0.78 { 2 + (hash2(x, shape.s + 13) * 3.0) as i32 } else { 0 };
    if d < reach {
        return MOSS[(2 - usize::from(d > 0)).min(2)];
    }
    if d < 3 && hash2(x / 2, h / 2 + shape.s) > 0.55 && !m.at(x, h + 1) {
        return MOSS[0];
    }
    let patch = crate::noise::n2(f64::from(x) / 7.0, f64::from(h) / 6.0, 40 + shape.s % 9);
    if patch > 0.76 && s > 0 {
        return MOSS[usize::from(s > 2)];
    }
    ROCK[s.clamp(0, 5) as usize]
}
