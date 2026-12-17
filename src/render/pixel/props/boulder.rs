//! Reef boulders: a noisy ellipse of cobbled rock, lighter at the top left, darker on the right,
//! with moss on its upward rim. Ports the mockup's `boulder`.

use super::Pen;
use crate::noise::{bayer, hash2, n1};
use crate::render::pixel::frame::PX;
use crate::render::pixel::ground::{rock_c, MOSS, ROCK};
use crate::sim::Boulder;

pub fn draw(p: &mut Pen, b: &Boulder) {
    // In this screen's own cell size (1.39-1.48 mm), rounded up: a cell is half a pixel off its centre line, and the placement counts on `holds`.
    let (rx, ry) = ((b.rx / p.f.kx).ceil().max(1.0) as i32, (b.ry / p.f.ky).ceil().max(1.0) as i32 + 1);
    let s = (b.seed % 997) as i32;
    // Where on the shared rock grid this boulder samples its cobbles.
    let (gx, gy) = ((b.seed >> 20) as i32 % 400, (b.seed >> 40) as i32 % 400);
    let (rxf, ryf) = (f64::from(rx), f64::from(ry));
    for y in -ry..=3 {
        for x in -rx..=rx {
            let (xf, yf) = (f64::from(x), f64::from(y));
            let e = 1.0 + 0.22 * (n1((yf.atan2(xf) + 4.0) * 2.2, s) - 0.5);
            if (xf / rxf).powi(2) + (yf / ryf).powi(2) >= e {
                continue;
            }
            let top = (xf / rxf).powi(2) + ((yf - 1.6) / ryf).powi(2) >= e && y < 0;
            let c = if top {
                MOSS[1 + usize::from(hash2(x, s) > 0.6)]
            } else {
                let base = rock_c(f64::from(x + gx) * PX, f64::from(y + gy) * PX, s, bayer(x, y)) as i32;
                let shade = base + i32::from(yf < -ryf * 0.5) - i32::from(xf > rxf * 0.5);
                ROCK[shade.clamp(0, 5) as usize]
            };
            p.pl_hex(xf, yf, c);
        }
    }
}
