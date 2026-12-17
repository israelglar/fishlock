//! Near terrain: banded rippled sand with a bright top edge, cobbled blue-violet rock around
//! cliffs, and trench walls with moss on their top faces. Everything here is `put_near`, so
//! fish and bubbles pass behind it. Rows below the ground line are counted in ART ROWS from
//! the column's first solid row (also when that row is off canvas), so the highlight lines
//! have an even thickness on every screen.

use super::canvas::Canvas;
use super::frame::{Frame, PX};
use super::light::{hex, Light};
use crate::noise::{bayer, hash2, n2};
use crate::terrain::Terrain;

pub const ROCK: [u32; 6] = [0x2b2740, 0x3b3654, 0x504a68, 0x6a6480, 0x8a8498, 0xaca6b0];
pub const SAND: [u32; 6] = [0x8a6a4c, 0xa98558, 0xc6a26a, 0xdfc085, 0xf2dca6, 0xfff0c8];
pub const MOSS: [u32; 3] = [0x2c5a44, 0x3f7d4e, 0x68a85a];

/// Rock cell size, mockup px.
const CELL_W: f64 = 11.0;
const CELL_H: f64 = 8.0;
/// A cliff's lip reaches this far, mm (mockup 30 px); also the widest wall.
const NEAR_CLIFF_MM: f64 = 46.0;

/// JS `Math.round`: halves go up.
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// The cobble a point lies in, on the jittered 11x8 px grid (16.5 x 12 mm). Coordinates are art px.
pub struct Cobble {
    /// Centre of the cobble.
    pub x: f64,
    pub y: f64,
    /// Its own 0..1 shade value.
    id: f64,
    /// Distance difference to the next cobble: near 0 on the mortar between two.
    gap: f64,
}

pub fn cobble(x: f64, y: f64, seed: i32) -> Cobble {
    let (gx, gy) = ((x / CELL_W).floor() as i32, (y / CELL_H).floor() as i32);
    let (mut d1, mut d2) = (f64::INFINITY, f64::INFINITY);
    let mut c = Cobble { x: 0.0, y: 0.0, id: 0.0, gap: 0.0 };
    for j in -1..2 {
        for i in -1..2 {
            let px = (f64::from(gx + i) + 0.15 + 0.7 * hash2(gx + i + seed, gy + j)) * CELL_W;
            let py = (f64::from(gy + j) + 0.15 + 0.7 * hash2(gx + i, gy + j + 91 + seed)) * CELL_H;
            let d = (x - px).hypot((y - py) * 1.3);
            if d < d1 {
                d2 = d1;
                d1 = d;
                c.x = px;
                c.y = py;
                c.id = hash2(gx + i + 5, gy + j + seed);
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    c.gap = d2 - d1;
    c
}

/// The mockup's `rockC`: cobbled rock. `x_mm`, `y_mm` are any mm coordinates (shifted by the
/// caller); `seed` varies the pattern; `dither` is a 0..1 Bayer value. Returns 0 on the mortar
/// between cobbles, else a ROCK index 1..=5.
pub fn rock_c(x_mm: f64, y_mm: f64, seed: i32, dither: f64) -> usize {
    let (x, y) = (x_mm / PX, y_mm / PX);
    let c = cobble(x, y, seed);
    if c.gap < 1.1 {
        return 0;
    }
    round(2.1 + c.id * 1.3 - (y - c.y) * 0.23 - (x - c.x) * 0.09 + (dither - 0.5) * 0.8).clamp(1.0, 5.0) as usize
}

/// Paints every solid cell of the terrain.
pub fn paint(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain) {
    let cliffs = terrain.cliffs();
    for cx in 0..f.w {
        let x = f.col_x(cx);
        let first = f.first_row(terrain.ground(x));
        let mx = f.mx(x);
        let near_cliff = cliffs.iter().any(|c| (x - c.x).abs() < NEAR_CLIFF_MM);
        let wall_top = cliffs
            .iter()
            .filter(|c| {
                let d = (x - c.x) * c.low_side;
                d >= 0.0 && d < NEAR_CLIFF_MM
            })
            .map(|c| f.first_row(c.top_y))
            .min();
        let start = wall_top.map_or(first, |w| w.min(first)).max(0);
        for cy in start..f.h {
            let y = f.row_y(cy);
            let t = f.t(y);
            let my = f.my(y);
            let dith = bayer(cx, cy);
            if wall_top.is_some() {
                if let Some(e) = terrain.wall(x, y) {
                    let mut s = rock_c(mx * PX, my * PX, 0, dith);
                    if e < 1.5 * PX {
                        s = (s + 1).min(5);
                    }
                    if e > 7.0 * PX {
                        s = s.saturating_sub(1);
                    }
                    let up = terrain.wall(x, y - 2.0 * PX).is_none();
                    let c = if up {
                        MOSS[2]
                    } else if n2(mx / 7.0, my / 9.0, 33 + f.lane) > 0.74 {
                        MOSS[usize::from(s > 2)]
                    } else {
                        ROCK[s]
                    };
                    canvas.put_near(cx, cy, light.lit(hex(c), t, 0.0));
                    continue;
                }
            }
            if cy < first {
                continue;
            }
            let d = cy - first;
            // With no cliff within reach `lip` is 0, and `rocky` needs d > 14.2 rows then.
            let rocky = (near_cliff || d > 14) && terrain.rocky(x, y);
            let (c, haze): (u32, f32) = if rocky {
                let s = rock_c(mx * PX, my * PX, 0, dith);
                let c = if d < 2 {
                    MOSS[2 - usize::from(d > 0)]
                } else if d < 4 && hash2(mx.floor() as i32, my.floor() as i32) > 0.45 {
                    MOSS[0]
                } else {
                    ROCK[s]
                };
                (c, 0.0)
            } else {
                (sand(mx, my, d, dith), -0.1)
            };
            canvas.put_near(cx, cy, light.lit(hex(c), t, haze));
        }
    }
}

/// One sand cell: two bright rows on top, ripple bands below, a few pebbles.
fn sand(mx: f64, my: f64, d: i32, dith: f64) -> u32 {
    let rip = (mx * 0.16 + (mx * 0.05).sin() * 3.0 + f64::from(d) * 1.5).sin();
    let s = match d {
        0 => 5,
        1 => 4,
        _ => {
            let bump = if rip > 0.72 { 0.9 } else if rip < -0.75 { -0.8 } else { 0.0 };
            round(3.6 - f64::from(d) * 0.11 + bump + (dith - 0.5) * 0.9).clamp(0.0, 4.0) as usize
        }
    };
    let (fx, fy) = (mx.floor() as i32, my.floor() as i32);
    if d > 2 && hash2(fx.div_euclid(3), fy.div_euclid(2) + 300) > 0.975 {
        return if fx.rem_euclid(3) == 0 { 0xe9d6c0 } else { 0x9a7a68 };
    }
    SAND[s]
}
