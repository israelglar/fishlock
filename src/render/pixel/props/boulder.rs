//! Reef boulders: a noisy ellipse of cobbled rock, lighter at the top left, darker on the right,
//! with moss on its upward rim. Ports the mockup's `boulder`, but sunk in the sand (see `buried`)
//! where the mockup ends in a straight line.

use super::buried::Foot;
use super::Pen;
use crate::noise::{bayer, hash2, n1};
use crate::render::pixel::frame::{Frame, PX};
use crate::render::pixel::ground::{rock_c, MOSS, ROCK};
use crate::sim::Boulder;
use crate::terrain::Terrain;

/// Rows below the base line rock may still show, when the ground falls away under an edge.
const DEEPEST: i32 = 12;

/// The boulder's outline in this screen's cells.
struct Outline {
    rx: i32,
    ry: i32,
    s: i32,
}

impl Outline {
    fn new(p: &Pen, b: &Boulder) -> Outline {
        Outline::of(p.f, b)
    }

    fn of(f: &Frame, b: &Boulder) -> Outline {
        // In this screen's own cell size (1.39-1.48 mm), rounded up: a cell is half a pixel off its centre line, and the placement counts on `holds`.
        Outline { rx: (b.rx / f.kx).ceil().max(1.0) as i32, ry: (b.ry / f.ky).ceil().max(1.0) as i32 + 1, s: (b.seed % 997) as i32 }
    }

    /// The silhouette goes straight down below its base line, as far as the sand lets it show.
    fn inside(&self, x: i32, y: f64) -> bool {
        let (xf, yf) = (f64::from(x), y.min(0.0));
        let e = 1.0 + 0.22 * (n1((yf.atan2(xf) + 4.0) * 2.2, self.s) - 0.5);
        (xf / f64::from(self.rx)).powi(2) + (yf / f64::from(self.ry)).powi(2) < e
    }

    fn foot(&self) -> Foot {
        let on = |x: &i32| self.inside(*x, 0.0);
        Foot { x0: (-self.rx..=self.rx).find(on).unwrap_or(-self.rx), x1: (-self.rx..=self.rx).rev().find(on).unwrap_or(self.rx), seed: self.s }
    }
}

/// The canvas cell a boulder's local cells hang from: its centre column, on its base row.
pub fn anchor(f: &Frame, terrain: &Terrain, b: &Boulder) -> (i32, i32) {
    (f.u(b.x).floor() as i32, f.first_row(b.base_y(terrain)))
}

/// The boulder's crown on this canvas: the top rock cell of each column within 0.6 rx of its centre, left to right,
/// in canvas cells (the steep flanks left out). `draw` puts moss on each of them; a neighbour or a coral may cover some.
pub fn top_run(f: &Frame, terrain: &Terrain, b: &Boulder) -> Vec<(i32, i32)> {
    let o = Outline::of(f, b);
    let (ax, ay) = anchor(f, terrain, b);
    let reach = (0.6 * f64::from(o.rx)).floor() as i32;
    (-reach..=reach).filter_map(|x| (-o.ry..0).find(|&y| o.inside(x, f64::from(y))).map(|y| (ax + x, ay + y))).collect()
}

/// The sand heaped against the boulder. Drawn for every boulder before any rock, so where two
/// lean on each other no sand lies on the neighbour.
pub fn draw_sand(p: &mut Pen, b: &Boulder, ground: &dyn Fn(i32) -> i32) {
    Outline::new(p, b).foot().draw_sand(p, ground);
}

/// `ground(x)` is the local row of the first ground row in local column `x`.
pub fn draw(p: &mut Pen, b: &Boulder, ground: &dyn Fn(i32) -> i32) {
    let o = Outline::new(p, b);
    let (rx, ry, s, foot) = (o.rx, o.ry, o.s, o.foot());
    // Where on the shared rock grid this boulder samples its cobbles.
    let (gx, gy) = ((b.seed >> 20) as i32 % 400, (b.seed >> 40) as i32 % 400);
    let (rxf, ryf) = (f64::from(rx), f64::from(ry));
    for x in -rx..=rx {
        let sand = (ground(x) - foot.rise(x)).min(DEEPEST);
        for y in -ry..sand {
            let (xf, yf) = (f64::from(x), f64::from(y));
            if !o.inside(x, yf) {
                continue;
            }
            let c = if y < 0 && !o.inside(x, yf - 1.6) {
                MOSS[1 + usize::from(hash2(x, s) > 0.6)]
            } else {
                let base = rock_c(f64::from(x + gx) * PX, f64::from(y + gy) * PX, s, bayer(x, y)) as i32;
                let shade = base + i32::from(yf < -ryf * 0.5) - i32::from(xf > rxf * 0.5) - i32::from(y >= sand - 2);
                ROCK[shade.clamp(0, 5) as usize]
            };
            p.pl_hex(xf, yf, c);
        }
    }
}
