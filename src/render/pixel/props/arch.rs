//! The rock arch (not in the mockup): a natural sea arch in the cliffs' cobbled rock. One heavy
//! pillar leans over an off-centre opening towards a slimmer one; the bridge thins out along the
//! way and its skyline is broken. Both feet flare into boulders sunk in the sand, with loose
//! stones beside them, and moss hangs from the edges.
//!
//! The outline is a polygon with seeded corners. A cell takes the side of its whole cobble, half
//! way, so the rock breaks along its own joints as a cliff does, not along a drawn curve.
//! About 100 x 73 art px; the passage stays at least 35 px wide over 20 rows and more.

use super::buried::{Foot, SKIRT};
use super::Pen;
use crate::noise::{bayer, hash2, n1, n2};
use crate::render::pixel::frame::PX;
use crate::render::pixel::ground::{cobble, rock_c, MOSS, ROCK};
use crate::rng::Rng;

/// Half width of the footprint in art px, and rows above the base the arch may reach.
const HALF_W: i32 = 50;
const MAX_H: i32 = 76;
/// Rows below the base line the mask still covers; the sand decides how much of them shows.
const SUNK: i32 = 6;
/// The ground line, in rows above the pen's base row.
const GROUND_H: i32 = super::SINK;

/// Outline corners (column, height above the base), clockwise from the heavy foot.
const OUTER: [(f64, f64); 27] = [
    (-49.0, -9.0), (-50.0, 4.0), (-46.0, 11.0), (-41.0, 17.0), (-42.0, 27.0), (-38.0, 37.0), (-39.0, 45.0), (-33.0, 54.0), (-29.0, 62.0),
    (-22.0, 66.0), (-17.0, 72.0), (-8.0, 71.0), (-4.0, 66.0), (4.0, 67.0), (9.0, 62.0), (15.0, 63.0), (19.0, 57.0), (28.0, 56.0),
    (33.0, 59.0), (38.0, 54.0), (42.0, 45.0), (40.0, 35.0), (42.0, 25.0), (41.0, 16.0), (45.0, 9.0), (50.0, 3.0), (49.0, -9.0),
];
/// The opening, clockwise from the heavy foot's inner side.
const HOLE: [(f64, f64); 15] = [
    (-13.0, -9.0), (-13.0, 5.0), (-17.0, 12.0), (-19.0, 20.0), (-18.0, 29.0), (-12.0, 36.0), (-4.0, 40.0), (2.0, 46.0), (10.0, 50.0),
    (18.0, 47.0), (25.0, 41.0), (28.0, 31.0), (28.0, 19.0), (26.0, 9.0), (24.0, -9.0),
];
/// Loose stones in the passage: free columns from the nearer foot's sand, half width, height.
/// The first two lie by the left foot, the last by the right one.
const STONES: [(f64, f64, f64); 3] = [(1.0, 4.5, 6.0), (10.0, 2.6, 3.6), (1.0, 3.6, 5.0)];

/// Solid mask in (column, height) with column 0 at -HALF_W and height 0 on the base row;
/// heights run from -SUNK.
struct Mask {
    cells: Vec<bool>,
}

const MASK_W: usize = (2 * HALF_W) as usize;
const MASK_H: usize = (MAX_H + SUNK + 1) as usize;

impl Mask {
    fn at(&self, x: i32, h: i32) -> bool {
        let (c, r) = (x + HALF_W, h + SUNK);
        c >= 0 && r >= 0 && (c as usize) < MASK_W && (r as usize) < MASK_H && self.cells[r as usize * MASK_W + c as usize]
    }

    /// Steps from a solid cell to the first open one in direction (dx, dh), at most `cap`.
    fn depth(&self, x: i32, h: i32, dx: i32, dh: i32, cap: i32) -> i32 {
        (1..=cap).find(|&k| !self.at(x + k * dx, h + k * dh)).unwrap_or(cap + 1)
    }
}

/// Seeded corners and the place on the rock grid this arch is cut from.
struct Shape {
    s: i32,
    gx: i32,
    gy: i32,
    outer: Vec<(f64, f64)>,
    hole: Vec<(f64, f64)>,
    stones: Vec<(f64, f64, f64)>,
}

/// Is (x, y) inside the closed polygon? (Even-odd rule.)
fn inside(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut odd = false;
    let Some(&last) = poly.last() else { return false };
    let mut a = last;
    for &b in poly {
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            odd = !odd;
        }
        a = b;
    }
    odd
}

impl Shape {
    fn new(seed: u64) -> Shape {
        let mut rng = Rng::new(seed);
        let mut jitter = |pts: &[(f64, f64)], by: f64| -> Vec<(f64, f64)> { pts.iter().map(|&(x, h)| (x + rng.range(-by, by), h + rng.range(-by, by))).collect() };
        let (outer, hole) = (jitter(&OUTER, 2.0), jitter(&HOLE, 1.5));
        let stones = STONES.iter().map(|&(x, rx, h)| (x + rng.range(0.0, 3.0), rx * rng.range(0.8, 1.2), h * rng.range(0.7, 1.2))).collect();
        Shape { stones, s: (seed % 991) as i32 + 3, gx: (seed >> 4) as i32 % 300, gy: (seed >> 24) as i32 % 300, outer, hole }
    }

    fn solid(&self, x: i32, h: i32) -> bool {
        // Rock grid rows grow down, heights grow up.
        let (gx, gy) = (f64::from(x + self.gx), f64::from(self.gy - h));
        let c = cobble(gx, gy, self.s);
        let (xf, hf) = (f64::from(x) + 0.5 * (c.x - gx), f64::from(h) - 0.5 * (c.y - gy));
        (inside(&self.outer, xf, hf) && !inside(&self.hole, xf, hf)) || (h > -SUNK && h < 0 && self.solid(x, 0))
    }

    fn mask(&self) -> Mask {
        let mut cells = vec![false; MASK_W * MASK_H];
        for r in 0..MASK_H {
            for c in 0..MASK_W {
                cells[r * MASK_W + c] = self.solid(c as i32 - HALF_W, r as i32 - SUNK);
            }
        }
        Mask { cells }
    }
}

/// The moss cells of the arch of `seed`, in local cells: every rock cell `shade` gives a moss colour
/// and every hanging strand cell. (The sand and loose stones drawn after may cover a few.)
pub fn moss(seed: u64) -> Vec<(i32, i32)> {
    let shape = Shape::new(seed);
    let m = shape.mask();
    let feet = feet(&m, shape.s);
    let mut out = Vec::new();
    rock(&m, &shape, &feet, &mut |x, y, c| {
        if MOSS.contains(&c) {
            out.push((x, y));
        }
    });
    out
}

/// Every rock and hanging-moss cell, column by column, as `put(x, y, colour)` in local cells.
fn rock(m: &Mask, shape: &Shape, feet: &[Foot], put: &mut dyn FnMut(i32, i32, u32)) {
    for x in -HALF_W..HALF_W {
        let foot = feet.iter().find(|f| x >= f.x0 && x <= f.x1);
        // Lowest height of rock that the sand leaves open in this column.
        let open = foot.map_or(GROUND_H + 1, |f| GROUND_H + f.rise(x) + 1);
        for h in open..=MAX_H {
            if m.at(x, h) {
                put(x, -h, shade(m, shape, x, h, h - open));
            }
        }
        hanging_moss(put, m, shape, x);
    }
}

pub fn draw(p: &mut Pen, seed: u64) {
    let shape = Shape::new(seed);
    let m = shape.mask();
    let ground = |_: i32| -GROUND_H;
    let feet = feet(&m, shape.s);
    rock(&m, &shape, &feet, &mut |x, y, c| p.pl_hex(f64::from(x), f64::from(y), c));
    for f in &feet {
        f.draw_sand(p, &ground);
    }
    if let [left, .., right] = &feet[..] {
        for (i, &(gap, rx, h)) in shape.stones.iter().enumerate() {
            let off = f64::from(SKIRT) + gap + rx;
            let x = if i < 2 { f64::from(left.x1) + off } else { f64::from(right.x0) - off };
            stone(p, (x, rx, h), shape.s + i as i32, &ground);
        }
    }
}

/// The runs of rock at the ground line.
fn feet(m: &Mask, s: i32) -> Vec<Foot> {
    let mut out: Vec<Foot> = Vec::new();
    for x in (-HALF_W..HALF_W).filter(|&x| m.at(x, GROUND_H)) {
        match out.last_mut() {
            Some(f) if f.x1 == x - 1 => f.x1 = x,
            _ => out.push(Foot { x0: x, x1: x, seed: s + x }),
        }
    }
    out
}

/// Colour of a solid cell, `low` rows above the sand.
fn shade(m: &Mask, shape: &Shape, x: i32, h: i32, low: i32) -> u32 {
    let mut s = rock_c(f64::from(x + shape.gx) * PX, f64::from(shape.gy - h) * PX, shape.s, bayer(x, h)) as i32;
    let up = m.depth(x, h, 0, 1, 6);
    let (under, left, right) = (m.depth(x, h, 0, -1, 5), m.depth(x, h, -1, 0, 3), m.depth(x, h, 1, 0, 6));
    // The cliffs' light: edges facing up and left catch it, undersides and right flanks do not.
    s += i32::from(left <= 1 || up <= 3);
    s -= i32::from(under <= 5 && h > 8) + i32::from(under <= 2 && h > 8);
    s -= i32::from(right <= 2 || (right <= 6 && bayer(x, h) > 0.5));
    s -= i32::from(low < 2);
    // Moss lies on every upward face, deeper in patches.
    let deep = 1 + (3.4 * n1(f64::from(x) / 5.0, shape.s + 11) - 0.6).max(0.0) as i32;
    if up <= deep {
        return MOSS[if up == 1 { 2 } else { usize::from(up == 2) }];
    }
    if n2(f64::from(x) / 7.0, f64::from(h) / 8.0, 40 + shape.s % 9) > 0.76 {
        return MOSS[usize::from(s > 2)];
    }
    ROCK[s.clamp(0, 5) as usize]
}

/// Strands that hang from the bridge's underside and from overhangs of the outline.
fn hanging_moss(put: &mut dyn FnMut(i32, i32, u32), m: &Mask, shape: &Shape, x: i32) {
    for h in 30..MAX_H {
        if !m.at(x, h) || m.at(x, h - 1) || hash2(x, shape.s + 17) < 0.62 {
            continue;
        }
        let len = 2 + (hash2(x, shape.s + 19) * 6.0) as i32;
        for k in 0..len {
            if m.at(x, h - 1 - k) {
                break;
            }
            put(x, k + 1 - h, MOSS[usize::from(k < len / 2)]);
        }
    }
}

/// A loose stone half sunk in the sand.
fn stone(p: &mut Pen, (x, rx, h): (f64, f64, f64), seed: i32, ground: &dyn Fn(i32) -> i32) {
    let (x0, x1) = ((x - rx).ceil() as i32, (x + rx).floor() as i32);
    for cx in x0..=x1 {
        let u = (f64::from(cx) - x) / rx;
        let top = (h * (1.0 - u * u).max(0.0).sqrt() + hash2(cx, seed) * 0.8).round() as i32 - 1;
        for k in 0..top {
            let s = 3 + i32::from(k >= top - 2 && u < 0.4) - i32::from(u > 0.5) - i32::from(k == 0);
            p.put_i(cx, ground(cx) - 1 - k, crate::render::pixel::light::hex(ROCK[s.clamp(0, 5) as usize]));
        }
    }
}
