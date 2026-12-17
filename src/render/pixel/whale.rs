//! The whale visitor, ported from the mockup's `drawWhale` (a 190 px, 285 mm body that swims right,
//! mirrored for the other way). It can lie across a bezel and over screens whose art pixels differ
//! by a few percent, so nothing here is drawn in whole art pixels: for every canvas column the body
//! coordinate comes from the column's mm x (`Frame::col_x`), top and bottom are continuous mm values
//! and a row is filled when its centre lies between them. Flukes, pectoral fin and eye are shapes
//! tested per cell in mm. Everything goes behind rocks and wreck (`put_far`), so the same body
//! lines up on every screen it crosses.

use super::canvas::Canvas;
use super::frame::PX;
use super::light::mul;
use super::plants::Env;
use crate::noise::h2;
use crate::geom::V2;

/// Body length, mockup px.
pub const L: f64 = 190.0;

/// Share of the water colour each part is drawn at (the mockup's `mul(water(Y), k)`).
const K_BACK: f32 = 0.5;
const K_TOP: f32 = 0.68;
const K_SPOT: f32 = 0.6;
const K_BELLY: f32 = 0.8;
const K_GROOVE: f32 = 0.62;
const K_FLUKE: f32 = 0.55;
const K_FIN_EDGE: f32 = 0.78;
const K_FIN: f32 = 0.46;
const K_EYE: f32 = 0.2;
const K_EYE_LIGHT: f32 = 1.4;
/// A spot cell is a block of 5 x 3 px, one in `1 / (1 - SPOT)` of them.
const SPOT: f64 = 0.965;

fn cl(v: f64, a: f64, b: f64) -> f64 {
    v.clamp(a, b)
}

/// Where the body is at body coordinate `s`, without the bend: top and bottom px below the swim line,
/// the bend there, and the share `u` of the length from the head.
struct Slice {
    top: f64,
    bot: f64,
    bend: f64,
    u: f64,
}

fn slice(s: f64, t: f64) -> Option<Slice> {
    let i = L / 2.0 - s;
    let u = i / L;
    if !(-10.0 / L..1.0).contains(&u) {
        return None;
    }
    let a = (t * 1.25).sin();
    let bend = a * 9.0 * cl(u, 0.0, 1.0).powf(2.4);
    let (top, bot);
    if u < 0.0 {
        top = -9.0 * (1.0 + i / 10.0).max(0.0).sqrt();
        bot = -top * 0.9;
    } else {
        let p = (1.0 - u).powf(0.9);
        let mut tp = -19.0 * cl(u * 3.2 + 0.22, 0.0, 1.0).powf(0.6) * p.powf(0.8) - 2.0;
        if u > 0.64 && u < 0.73 {
            // The dorsal fin.
            tp -= 6.0 * ((u - 0.64) / 0.09 * std::f64::consts::PI).sin().powf(0.8) * (1.3 - (u - 0.64) * 9.0);
        }
        top = tp;
        bot = 31.0 * cl(u * 3.4 + 0.1, 0.0, 1.0).powf(0.7) * p.powf(1.45) + 2.0;
    }
    Some(Slice { top, bot, bend, u })
}

/// Top and bottom of the body at body coordinate `s` (mockup px from the centre, positive towards the
/// head) at animation time `t`: px below the swim line, bend and dorsal fin included, tail fin and
/// pectoral fin not. None where there is no body.
#[cfg(test)]
pub(super) fn outline(s: f64, t: f64) -> Option<(f64, f64)> {
    slice(s, t).map(|b| (b.bend + b.top, b.bend + b.bot))
}

/// The cell range of canvas columns (or rows) whose centres can lie in `lo..=hi` mm, kept on the canvas.
fn span(first: i32, last: i32, size: i32) -> std::ops::Range<i32> {
    first.max(0)..last.min(size)
}

/// Does a pectoral-fin cell at body coordinate `s`, `y` px below the swim line, belong to the fin at
/// flutter `f` (sin of its phase)? Some(is the leading edge). The fin is a run of cells per step `i`
/// along a diagonal: the mockup draws `9 - 0.23 i` cells ending at x = 42 - 0.75 i, y = 12 + i (0.75 + 0.25 f).
fn fin(s: f64, y: f64, f: f64) -> Option<bool> {
    let sl = 0.75 + 0.25 * f;
    let lo = 0.0f64.max((y - 12.5) / sl).max((32.5 - s) / 0.52);
    let hi = 34.0f64.min((y - 11.5) / sl).min((42.5 - s) / 0.75);
    (lo <= hi).then_some(s > 42.0 - 0.75 * lo - 1.0)
}

/// Does a tail-fin cell belong to a fluke? Each fluke is a run of `6 - 0.22 i` cells per step `i`,
/// starting 0.9 i behind the tail and `0.42 i` to one side of it, swept by the bend.
fn fluke(s: f64, y: f64, a: f64) -> bool {
    let ty = a * 9.0;
    let behind = -L / 2.0 - s;
    let (x_lo, x_hi) = ((behind - 0.5) / 0.9, (behind + 6.5) / 1.12);
    [-1.0, 1.0].into_iter().any(|d| {
        let sl = d * 0.42 - a * 0.35;
        let (p, q) = ((y - ty - 0.5) / sl, (y - ty + 0.5) / sl);
        let lo = 0.0f64.max(p.min(q)).max(x_lo);
        let hi = 22.0f64.min(p.max(q)).min(x_hi);
        lo <= hi
    })
}

/// Draws the whale whose body centre is `pos` (mm), `t` seconds into its crossing.
pub(super) fn draw(c: &mut Canvas, e: &Env, pos: V2, t: f64, left_to_right: bool) {
    if !(pos.x.is_finite() && pos.y.is_finite() && t.is_finite()) {
        return;
    }
    let f = e.f;
    let dir = if left_to_right { 1.0 } else { -1.0 };
    let a = (t * 1.25).sin();
    let paint = |c: &mut Canvas, cx: i32, cy: i32, k: f32| {
        c.put_far(cx, cy, mul(e.light.water(f.t(f.row_y(cy))), k));
    };
    // Canvas columns that a body-coordinate range covers, and the rows of a px range below the line.
    let cols = |s0: f64, s1: f64| {
        let (x0, x1) = (pos.x + dir * s0 * PX, pos.x + dir * s1 * PX);
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        span((f.u(x0) - 1.0).floor().clamp(-1.0e6, 1.0e6) as i32, (f.u(x1) + 1.0).ceil().clamp(-1.0e6, 1.0e6) as i32 + 1, f.w)
    };
    let rows = |y0: f64, y1: f64| span(f.first_row(pos.y + y0 * PX), f.first_row(pos.y + y1 * PX), f.h);
    let s_of = |cx: i32| dir * (f.col_x(cx) - pos.x) / PX;
    let y_of = |cy: i32| (f.row_y(cy) - pos.y) / PX;

    // The body: per column, every row whose centre is between top and bottom.
    for cx in cols(-L / 2.0, L / 2.0 + 10.0) {
        let s = s_of(cx);
        let Some(b) = slice(s, t) else { continue };
        for cy in rows(b.bend + b.top, b.bend + b.bot + 1.0e-9) {
            let y = y_of(cy) - b.bend;
            let ev = (y - b.bot * 0.34) / (b.bot * 0.66);
            let belly = b.bot > 1.0e-6 && ev > 0.0 && b.u < 0.68;
            let k = if belly {
                if b.u < 0.45 && (ev * 6.0).rem_euclid(1.0) < 0.3 { K_GROOVE } else { K_BELLY }
            } else if y < b.top + 1.5 {
                K_TOP
            } else if h2(s.floor() / 5.0, y.floor() / 3.0) > SPOT {
                K_SPOT
            } else {
                K_BACK
            };
            paint(c, cx, cy, k);
        }
    }
    // Tail fin: two thin flukes behind the peduncle.
    for cx in cols(-L / 2.0 - 22.0 * 0.9 - 1.0, -L / 2.0 + 7.0) {
        let s = s_of(cx);
        for cy in rows(a * 9.0 - 18.0, a * 9.0 + 18.0) {
            if fluke(s, y_of(cy), a) {
                paint(c, cx, cy, K_FLUKE);
            }
        }
    }
    // Pectoral fin, hanging down and back from the belly, rowing with its own phase.
    let flutter = (t * 1.1).sin();
    for cx in cols(6.0, 43.0) {
        let s = s_of(cx);
        for cy in rows(11.0, 47.0) {
            if let Some(edge) = fin(s, y_of(cy), flutter) {
                paint(c, cx, cy, if edge { K_FIN_EDGE } else { K_FIN });
            }
        }
    }
    // Eye: two dark cells and a light one between them.
    for cx in cols(66.0, 68.0) {
        let s = s_of(cx);
        for cy in rows(3.0, 5.0) {
            let y = y_of(cy);
            if (3.0..4.0).contains(&y) && (66.0..67.0).contains(&s) || (4.0..5.0).contains(&y) && (66.0..67.0).contains(&s) {
                paint(c, cx, cy, K_EYE);
            } else if (3.0..4.0).contains(&y) && (67.0..68.0).contains(&s) {
                paint(c, cx, cy, K_EYE_LIGHT);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::frame::{Frame, PX};
    use crate::render::pixel::testrig::Rig;
    use crate::sim::VisitorKind;

    /// (first, last) drawn row of every column, as the mm y of its centre; None for an empty column.
    fn column_extents(c: &Canvas, f: &Frame) -> Vec<Option<(f64, f64)>> {
        (0..c.w)
            .map(|x| {
                let rows: Vec<i32> = (0..c.h).filter(|&y| c.get(x, y) != 0).collect();
                Some((f.row_y(*rows.first()?), f.row_y(*rows.last()?)))
            })
            .collect()
    }

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const T: f64 = 2.4;

    /// Columns whose extent is the plain body: clear of the pectoral fin (s 6..43) and the flukes.
    fn body_only(s: f64) -> bool {
        (-92.0..=3.0).contains(&s) || (46.0..=100.0).contains(&s)
    }

    #[test]
    fn the_outline_is_a_closed_body_with_a_snout_and_a_tail() {
        let heights: Vec<f64> = [-10.0, -5.0, 0.0, 20.0, 60.0, 95.0, 120.0].iter().map(|&i| {
            let s = L / 2.0 - i;
            outline(s, 0.0).map_or(0.0, |(t, b)| b - t)
        }).collect();
        assert!(heights[0] < 1.0 && heights[2] > 10.0 && heights[4] > 30.0 && heights[6] > 0.0, "{heights:?}");
        assert!(outline(L / 2.0 + 11.0, 0.0).is_none(), "nothing beyond the snout");
        assert!(outline(-L / 2.0 - 1.0, 0.0).is_none(), "nothing beyond the peduncle");
    }

    /// The mockup's own formulas evaluated by node for body step `i` (px from the head): (i, top, bottom).
    #[test]
    fn the_outline_is_the_mockups_body() {
        const GOLD: [(f64, f64, f64); 12] = [
            (-9.0, -2.8460, 2.5614),
            (-5.0, -6.3640, 5.7276),
            (0.0, -9.6596, 8.1853),
            (20.0, -14.3428, 17.5189),
            (60.0, -16.4574, 20.8923),
            (100.0, -13.0944, 13.6916),
            (122.0, -12.0179, 10.1098),
            (130.0, -15.6964, 8.8877),
            (139.0, -9.3706, 7.5714),
            (150.0, -8.1878, 6.0577),
            (180.0, -4.2806, 2.6646),
            (189.0, -2.4346, 2.0329),
        ];
        // At t = 0 there is no bend, and the dorsal fin's sin(x * 3.14) differs from pi's by under 0.02.
        for (i, top, bot) in GOLD {
            let (t, b) = outline(L / 2.0 - i, 0.0).unwrap();
            assert!((t - top).abs() < 0.02 && (b - bot).abs() < 0.02, "i {i}: {t:.4}/{b:.4} want {top}/{bot}");
        }
    }

    #[test]
    fn the_belly_is_grooved_and_the_pectoral_fin_hangs_below_it_and_rows() {
        let rig = Rig::new(EXT, 500.0, 300.0);
        let pos = V2::new(250.0, 150.0);
        let col = |s: f64| ((pos.x + s * PX - rig.frame.ox) / rig.frame.kx) as i32;
        let shot = |t: f64| {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), pos, t, true);
            c
        };
        let c = shot(0.0);
        // Grooves: going down the throat the shade flips between the groove and the belly several times.
        let x = col(60.0);
        let (top, bot) = outline(60.0, 0.0).unwrap();
        // The shade of a cell as a share of the water colour of its row (green channel).
        let shade = |y: i32| {
            let water = rig.light.water(rig.frame.t(rig.frame.row_y(y)))[1];
            f64::from(c.get(x, y) >> 8 & 255) / f64::from(water)
        };
        let belly: Vec<f64> = (0..c.h).filter(|&y| c.get(x, y) != 0 && (rig.frame.row_y(y) - pos.y) / PX > top + 0.6 * (bot - top)).map(shade).collect();
        let flips = belly.windows(2).filter(|w| (w[0] - w[1]).abs() > 0.08).count();
        assert!(flips >= 5, "{flips} shade changes down the belly");
        // The fin: below the body's bottom at s = 25 by at least 8 px, and a quarter beat later elsewhere.
        let x = col(25.0);
        let last = |c: &Canvas, x: i32| (0..c.h).filter(|&y| c.get(x, y) != 0).max().map(|y| (rig.frame.row_y(y) - pos.y) / PX).unwrap();
        let body_bottom = outline(25.0, 0.0).unwrap().1;
        assert!(last(&c, x) > body_bottom + 8.0, "fin reaches {} px, body {body_bottom}", last(&c, x));
        // Same bend (the body beats at 1.25 rad/s), other fin phase (1.1 rad/s).
        let d = shot(std::f64::consts::TAU / 1.25);
        let moved = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| (col(6.0)..col(43.0)).contains(&x) && c.get(x, y) != d.get(x, y)).count();
        assert!(moved > 20, "the fin never rows: {moved} cells");
    }

    #[test]
    fn the_drawn_edges_are_the_outline_within_one_art_pixel_on_both_art_sizes() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 500.0, 300.0);
            let (mut c, pos) = (rig.canvas(), V2::new(250.0, 150.0));
            draw(&mut c, &rig.env(), pos, T, true);
            let ext = column_extents(&c, &rig.frame);
            let mut checked = 0;
            for (x, e) in ext.iter().enumerate() {
                let s = (rig.frame.col_x(x as i32) - pos.x) / PX;
                let Some((top, bot)) = outline(s, T) else { continue };
                if !body_only(s) { continue; }
                let (top, bot) = (pos.y + top * PX, pos.y + bot * PX);
                let (a, b) = e.expect("a body column is drawn");
                let ky = rig.frame.ky;
                assert!(a >= top - 1e-9 && a < top + ky + 1e-9, "ppm {ppm} col {x}: top {a} vs {top}");
                assert!(b <= bot + 1e-9 && b > bot - ky - 1e-9, "ppm {ppm} col {x}: bottom {b} vs {bot}");
                checked += 1;
            }
            assert!(checked > 150, "ppm {ppm}: {checked} columns");
        }
    }

    #[test]
    fn the_same_whale_through_art_6_and_art_11_has_the_same_edges() {
        let (a, b) = (Rig::new(EXT, 500.0, 300.0), Rig::new(LAP, 500.0, 300.0));
        let pos = V2::new(250.0, 150.0);
        let mut ea = Vec::new();
        for rig in [&a, &b] {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), pos, T, true);
            ea.push(column_extents(&c, &rig.frame));
        }
        let (mut checked, mut worst) = (0, 0.0f64);
        for (xb, eb) in ea[1].iter().enumerate() {
            let x_mm = b.frame.col_x(xb as i32);
            let xa = (a.frame.u(x_mm)).floor() as usize;
            let s = (x_mm - pos.x) / PX;
            if !body_only(s) { continue; }
            let (Some(Some((ta, ba))), Some((tb, bb))) = (ea[0].get(xa), eb) else { panic!("body column missing at {x_mm}") };
            // The outline moves under the half column that separates the two centres: allow for it.
            let sa = (a.frame.col_x(xa as i32) - pos.x) / PX;
            let (oa, ob) = (outline(sa, T).unwrap(), outline(s, T).unwrap());
            let slack = (oa.0 - ob.0).abs().max((oa.1 - ob.1).abs()) * PX;
            let tol = a.frame.ky.max(b.frame.ky) + slack;
            worst = worst.max((ta - tb).abs()).max((ba - bb).abs());
            assert!((ta - tb).abs() <= tol + 1e-9 && (ba - bb).abs() <= tol + 1e-9, "x {x_mm:.1}: top {ta:.2}/{tb:.2} bottom {ba:.2}/{bb:.2} tol {tol:.2}");
            checked += 1;
        }
        assert!(checked > 120, "{checked} columns compared");
        assert!(worst < 2.0 * 1.5, "worst edge difference {worst} mm");
    }

    #[test]
    fn no_column_of_the_body_has_a_hole_and_no_column_between_head_and_tail_is_empty() {
        for ppm in [EXT, LAP] {
            for t in [0.0, 1.3, 2.4, 3.1, 5.0, 8.7] {
                for ltr in [true, false] {
                    let rig = Rig::new(ppm, 500.0, 300.0);
                    let (mut c, pos) = (rig.canvas(), V2::new(250.0, 150.0));
                    draw(&mut c, &rig.env(), pos, t, ltr);
                    for x in 0..c.w {
                        let s = (rig.frame.col_x(x) - pos.x) / PX * if ltr { 1.0 } else { -1.0 };
                        let rows: Vec<i32> = (0..c.h).filter(|&y| c.get(x, y) != 0).collect();
                        if (-95.0..=100.0).contains(&s) {
                            assert!(!rows.is_empty(), "ppm {ppm} t {t} ltr {ltr}: empty column at s {s:.1}");
                        }
                        if body_only(s) {
                            if let (Some(&a), Some(&b)) = (rows.first(), rows.last()) {
                                assert_eq!(rows.len() as i32, b - a + 1, "ppm {ppm} t {t} ltr {ltr}: hole in column at s {s:.1}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_tail_fin_is_thin_and_joined_to_the_body() {
        let rig = Rig::new(EXT, 500.0, 300.0);
        let (mut c, pos) = (rig.canvas(), V2::new(250.0, 150.0));
        draw(&mut c, &rig.env(), pos, 0.0, true);
        // Left of the peduncle only the two flukes are drawn: each a streak a few rows thick.
        let col = |s: f64| ((pos.x + s * PX - rig.frame.ox) / rig.frame.kx) as i32;
        for s in [-100.0, -106.0, -112.0] {
            let rows = (0..c.h).filter(|&y| c.get(col(s), y) != 0).count();
            assert!((2..=14).contains(&rows), "s {s}: {rows} rows");
        }
        assert!((0..c.h).any(|y| c.get(col(-96.0), y) != 0 && c.get(col(-92.0), y) != 0));
    }

    #[test]
    fn right_to_left_is_the_mirror_image() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 500.0, 300.0);
            // The canvas is symmetric about its centre; put the whale there.
            let xc = rig.frame.ox + f64::from(rig.frame.w) * rig.frame.kx / 2.0;
            let pos = V2::new(xc, 150.0);
            let (mut a, mut b) = (rig.canvas(), rig.canvas());
            draw(&mut a, &rig.env(), pos, 3.3, true);
            draw(&mut b, &rig.env(), pos, 3.3, false);
            let mut drawn = 0;
            for y in 0..a.h {
                for x in 0..a.w {
                    assert_eq!(a.get(x, y), b.get(a.w - 1 - x, y), "ppm {ppm} cell ({x},{y})");
                    drawn += usize::from(a.get(x, y) != 0);
                }
            }
            assert!(drawn > 3000, "{drawn} cells");
        }
    }

    #[test]
    fn the_whale_swims_behind_rocks_and_wreck() {
        let rig = Rig::new(EXT, 500.0, 300.0);
        let pos = V2::new(250.0, 150.0);
        let mut c = rig.canvas();
        let rock = crate::render::pixel::light::hex(0x336699);
        for y in 0..c.h {
            for x in 0..c.w {
                if (x / 8 + y / 8) % 2 == 0 {
                    c.put_near(x, y, rock);
                }
            }
        }
        let before = c.clone();
        draw(&mut c, &rig.env(), pos, T, true);
        let (mut changed, mut kept) = (0, 0);
        for y in 0..c.h {
            for x in 0..c.w {
                if before.is_near(x, y) {
                    assert_eq!(c.get(x, y), before.get(x, y), "drawn over a near cell ({x},{y})");
                    kept += 1;
                } else if c.get(x, y) != before.get(x, y) {
                    changed += 1;
                }
            }
        }
        assert!(changed > 2000 && kept > 100, "changed {changed}, near cells kept {kept}");
    }

    #[test]
    fn the_whale_has_a_paler_grooved_belly_a_dark_eye_with_a_light_cell_and_spots_of_shade() {
        let rig = Rig::new(EXT, 500.0, 300.0);
        let (mut c, pos) = (rig.canvas(), V2::new(250.0, 150.0));
        draw(&mut c, &rig.env(), pos, T, true);
        let lum = |p: u32| (p >> 16 & 255) + (p >> 8 & 255) + (p & 255);
        let mut shades = std::collections::BTreeSet::new();
        for y in 0..c.h {
            for x in 0..c.w {
                if c.get(x, y) != 0 {
                    shades.insert(lum(c.get(x, y)) / 6);
                }
            }
        }
        assert!(shades.len() >= 5, "flat colours: {shades:?}");
        // The eye: a very dark cell and a light one side by side, 66-68 px ahead of the centre.
        let col = |s: f64| ((pos.x + s * PX - rig.frame.ox) / rig.frame.kx) as i32;
        let row = |dy: f64| ((pos.y + dy * PX - rig.frame.oy) / rig.frame.ky) as i32;
        let eye: Vec<u32> = (66..69).flat_map(|s| (3..6).map(move |d| (s, d))).map(|(s, d)| lum(c.get(col(f64::from(s) + 0.5), row(f64::from(d) + 0.5)))).collect();
        let (lo, hi) = (eye.iter().min().unwrap(), eye.iter().max().unwrap());
        assert!(*hi > lo * 3, "eye cells {eye:?}");
        // The belly is paler than the back at the same column.
        let x = col(30.0);
        let (back, belly) = (lum(c.get(x, row(-12.0))), lum(c.get(x, row(14.0))));
        assert!(belly > back, "back {back}, belly {belly}");
    }

    #[test]
    fn the_whale_never_leaves_its_extent() {
        let ext = VisitorKind::Whale.extent();
        let rig = Rig::new(EXT, 700.0, 700.0);
        let pos = V2::new(350.0, 350.0);
        for k in 0..60 {
            let t = f64::from(k) * 0.37;
            for ltr in [true, false] {
                let mut c = rig.canvas();
                draw(&mut c, &rig.env(), pos, t, ltr);
                for y in 0..c.h {
                    for x in 0..c.w {
                        if c.get(x, y) != 0 {
                            let (mx, my) = (rig.frame.col_x(x), rig.frame.row_y(y));
                            let slack = 2.0;
                            assert!((mx - pos.x).abs() <= ext.half_w + slack, "t {t}: x {mx}");
                            assert!(my >= pos.y - ext.up - slack && my <= pos.y + ext.down + slack, "t {t} ltr {ltr}: y {} outside {} .. {}", my - pos.y, -ext.up, ext.down);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn far_off_the_canvas_draws_nothing_and_a_nan_position_does_not_panic() {
        let rig = Rig::new(EXT, 500.0, 300.0);
        for pos in [V2::new(-5000.0, 100.0), V2::new(9000.0, 100.0), V2::new(f64::NAN, 100.0), V2::new(250.0, f64::INFINITY)] {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), pos, T, true);
            assert!((0..c.h).all(|y| (0..c.w).all(|x| c.get(x, y) == 0)), "{pos:?}");
        }
    }
}
