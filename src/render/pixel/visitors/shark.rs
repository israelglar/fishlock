//! The shark, far off like the whale and drawn like it: per canvas cell from its mm, so it lines up across a bezel
//! and on screens whose art pixels differ, in shares of the water's colour, behind rocks and wreck. It is seen from
//! the side, so its tail sweeps towards and away from the viewer: the rear of the body gets shorter and longer.

use super::swordfish::edge;
use crate::geom::V2;
use crate::noise::lerp;
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::light::mul;
use crate::render::pixel::plants::Env;
use crate::sim::VisitorKind;
use std::f64::consts::TAU;

/// Share of the water colour each part is drawn at.
const K_BACK: f32 = 0.44;
const K_TOP: f32 = 0.66;
const K_BELLY: f32 = 0.76;
const K_FIN: f32 = 0.36;
/// The gill slits and the mouth.
const K_GILL: f32 = 0.28;
const K_EYE: f32 = 0.12;
const K_EYE_LIGHT: f32 = 1.5;

/// Everything below is in mm: `s` along the body from its centre, positive towards the snout, `y` down from the
/// swim line. The snout, the root of the tail fin and the end of its upper lobe.
const SNOUT: f64 = 93.0;
const ROOT: f64 = -70.0;
const TAIL: f64 = -93.0;
/// The tips of the dorsal fin, the tail's two lobes and the pectoral fin.
const DORSAL: f64 = -32.0;
const LOBES: (f64, f64) = (-29.0, 19.0);
const PECTORAL: f64 = 24.5;

/// The body's top and bottom edge, (s, y) from the tail to the snout.
const TOP: [(f64, f64); 10] = [(ROOT - 6.0, -2.4), (-58.0, -3.4), (-36.0, -7.6), (-12.0, -12.0), (12.0, -14.6), (34.0, -14.8), (54.0, -13.0), (72.0, -9.4), (85.0, -5.2), (SNOUT, -1.6)];
const BOTTOM: [(f64, f64); 10] = [(ROOT - 6.0, 2.4), (-58.0, 3.0), (-36.0, 6.6), (-12.0, 10.6), (12.0, 13.0), (34.0, 13.0), (54.0, 11.0), (70.0, 8.0), (83.0, 4.0), (SNOUT, 0.4)];

/// Seconds of one sweep of the tail, how much shorter it makes the shark, and where the bend dies out.
const BEAT: f64 = 2.0;
const SWEEP: f64 = 16.0;
const STIFF: f64 = 30.0;

/// The body coordinate seen `x` mm ahead of the centre: the same up to `STIFF`, squeezed more and more behind it.
fn along(x: f64, t: f64) -> f64 {
    let q = ((STIFF - x) / (STIFF - TAIL)).max(0.0);
    x - SWEEP * (0.5 - 0.5 * (TAU * t / BEAT).cos()) * q.powi(3)
}

/// Does a fin that stands off the body hold the cell (s, y)?
fn fin(s: f64, y: f64) -> bool {
    // The tall dorsal, leaning back; `h` is 0 in the back and 1 at its tip.
    let h = (y + 11.0) / (DORSAL + 11.0);
    let dorsal = (0.0..=1.0).contains(&h) && (lerp(5.0, -3.0, h.powi(2))..=lerp(33.0, 0.5, h.powf(1.2))).contains(&s);
    // The upright sickle of the tail; `q` is 0 on the middle line and 1 at the tip of a lobe.
    let (q, tip) = if y < 0.0 { (y / LOBES.0, TAIL) } else { (y / LOBES.1, TAIL + 7.0) };
    let tail = q <= 1.0 && (lerp(ROOT - 7.0, tip, q.powf(1.8))..=lerp(ROOT + 6.0, tip + 3.0, q.powf(1.1))).contains(&s);
    // The two small ones by the tail.
    let small = (-10.0..=-3.0).contains(&y) && (-53.0..=-41.0 + y).contains(&s) || (3.0..=9.0).contains(&y) && (-56.0..=-41.0 - y).contains(&s);
    dorsal || tail || small
}

/// Does the long pectoral fin, hanging down and back in front of the belly, hold the cell? Some(is its front edge).
fn pectoral(s: f64, y: f64) -> Option<bool> {
    let p = (y - 5.0) / (PECTORAL - 5.0);
    let front = lerp(46.0, 11.0, p.max(0.0).powf(1.1));
    ((0.0..=1.0).contains(&p) && (lerp(27.0, 8.0, p)..=front).contains(&s)).then_some(s > front - 2.0)
}

/// The share of the water's colour of the cell whose centre is (s, y), if the shark covers it.
fn shade(s: f64, y: f64) -> Option<f32> {
    if let Some(front) = pectoral(s, y) {
        return Some(if front { K_TOP } else { K_FIN });
    }
    let (top, bottom) = (edge(&TOP, s), edge(&BOTTOM, s));
    if !(top..bottom).contains(&y) {
        return fin(s, y).then_some(K_FIN);
    }
    Some(if (73.0..76.0).contains(&s) && (-4.6..-1.6).contains(&y) {
        if s >= 74.5 && y < -3.1 { K_EYE_LIGHT } else { K_EYE }
    } else if (48.0..58.0).contains(&s) && (s - 48.0).rem_euclid(4.0) < 1.5 && (-6.0..2.5).contains(&y) || (68.0..80.0).contains(&s) && (3.0..4.5).contains(&(y + 0.12 * (s - 68.0))) {
        K_GILL
    } else if y > bottom * 0.3 {
        K_BELLY
    } else if y < top + 1.5 {
        K_TOP
    } else {
        K_BACK
    })
}

/// The shark with its centre at `pos` (mm), `t` seconds into its visit.
pub(super) fn draw(c: &mut Canvas, e: &Env, pos: V2, t: f64, left_to_right: bool) {
    let ext = VisitorKind::Shark.extent();
    if !(pos.x.is_finite() && pos.y.is_finite() && t.is_finite()) || !e.sees(pos.x, ext.half_w) {
        return;
    }
    let f = e.f;
    let dir = if left_to_right { 1.0 } else { -1.0 };
    let (x0, x1) = (e.col_round(pos.x - ext.half_w) - 1, e.col_round(pos.x + ext.half_w) + 1);
    for cy in f.first_row(pos.y - ext.up).max(0)..f.first_row(pos.y + ext.down).min(c.h) {
        let water = e.light.water(f.t(f.row_y(cy)));
        for cx in x0.max(0)..=x1.min(c.w - 1) {
            if let Some(k) = shade(along(dir * (f.col_x(cx) - pos.x), t), f.row_y(cy) - pos.y) {
                c.put_far(cx, cy, mul(water, k));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::light::hex;
    use crate::render::pixel::testrig::Rig;

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const MID: V2 = V2 { x: 200.0, y: 150.0 };

    fn shot(rig: &Rig, pos: V2, t: f64, ltr: bool) -> Canvas {
        let mut c = rig.canvas();
        draw(&mut c, &rig.env(), pos, t, ltr);
        c
    }

    fn drawn(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != 0).collect()
    }

    /// `n` moments spread over one beat of the tail.
    fn beat(n: i32) -> impl Iterator<Item = f64> {
        (0..n).map(move |k| BEAT * f64::from(k) / f64::from(n))
    }

    #[test]
    fn it_never_leaves_its_extent() {
        let ext = VisitorKind::Shark.extent();
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            for t in beat(20) {
                for ltr in [true, false] {
                    for (x, y) in drawn(&shot(&rig, MID, t, ltr)) {
                        let (dx, dy) = (rig.frame.col_x(x) - MID.x, rig.frame.row_y(y) - MID.y);
                        // Inside the limits `draw` looks in: a part that reached them would be cut off.
                        assert!(dx.abs() < ext.half_w - 1.5 && dy > 1.5 - ext.up && dy < ext.down - 1.0, "ppm {ppm} t {t} ltr {ltr}: ({dx:.1}, {dy:.1}) mm");
                    }
                }
            }
        }
    }

    #[test]
    fn right_to_left_is_the_mirror_image_and_the_snout_leads() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            // The canvas is symmetric about its centre; put the shark there.
            let pos = V2::new(rig.frame.ox + f64::from(rig.frame.w) * rig.frame.kx / 2.0, 150.0);
            for t in beat(5) {
                let (a, b) = (shot(&rig, pos, t, true), shot(&rig, pos, t, false));
                for (x, y) in (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))) {
                    assert_eq!(a.get(x, y), b.get(a.w - 1 - x, y), "ppm {ppm} t {t} cell ({x},{y})");
                }
                // Only the tail's lobes stand this high and low so far from the middle.
                let tips: Vec<f64> = drawn(&a).iter().map(|p| (rig.frame.col_x(p.0) - pos.x, (rig.frame.row_y(p.1) - pos.y).abs())).filter(|p| p.0.abs() > 60.0 && p.1 > 13.0).map(|p| p.0).collect();
                assert!(!tips.is_empty() && tips.iter().all(|&x| x < 0.0), "ppm {ppm} t {t}: the tail is not behind");
            }
        }
    }

    #[test]
    fn both_art_sizes_show_the_same_shark() {
        let (a, b) = (Rig::new(EXT, 400.0, 300.0), Rig::new(LAP, 400.0, 300.0));
        for t in beat(8) {
            let (ca, cb) = (shot(&a, MID, t, true), shot(&b, MID, t, true));
            for (from, c, to, d) in [(&a, &ca, &b, &cb), (&b, &cb, &a, &ca)] {
                for (x, y) in drawn(c) {
                    let (u, v) = (to.frame.u(from.frame.col_x(x)) as i32, ((from.frame.row_y(y) - to.frame.oy) / to.frame.ky) as i32);
                    let near = (-1..=1).any(|j| (-1..=1).any(|i| d.get(u + i, v + j) != 0));
                    assert!(near, "t {t}: cell ({x},{y}) has no partner within a cell of ({u},{v})");
                }
            }
        }
        // With the tail straight it has its full length on both.
        for rig in [&a, &b] {
            let cells = drawn(&shot(rig, MID, 0.0, true));
            let (x0, x1) = (cells.iter().map(|p| p.0).min().unwrap(), cells.iter().map(|p| p.0).max().unwrap());
            let long = f64::from(x1 - x0 + 1) * rig.frame.kx;
            assert!((182.0..=190.0).contains(&long), "{long} mm long");
        }
    }

    #[test]
    fn it_swims_behind_rocks_and_wreck() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        let (mut c, rock) = (rig.canvas(), hex(0x336699));
        for y in 0..c.h {
            for x in (0..c.w).filter(|x| (x / 8 + y / 8) % 2 == 0) {
                c.put_near(x, y, rock);
            }
        }
        let before = c.clone();
        draw(&mut c, &rig.env(), MID, 0.7, true);
        let (mut hidden, mut seen) = (0, 0);
        for (x, y) in drawn(&shot(&rig, MID, 0.7, true)) {
            if before.is_near(x, y) {
                assert_eq!(c.get(x, y), before.get(x, y), "drawn over a near cell ({x},{y})");
                hidden += 1;
            } else {
                assert_ne!(c.get(x, y), 0, "missing in open water at ({x},{y})");
                seen += 1;
            }
        }
        assert!(hidden > 500 && seen > 500, "hidden {hidden}, seen {seen}");
    }

    #[test]
    fn bad_positions_draw_nothing() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        // The last two are just above and below the screen: its edge rows must stay empty.
        for (x, y) in [(-9000.0, 100.0), (9000.0, 100.0), (f64::NAN, 100.0), (100.0, f64::NAN), (100.0, f64::INFINITY), (1.0e300, 1.0e300), (200.0, -60.0), (200.0, 360.0)] {
            assert!(drawn(&shot(&rig, V2::new(x, y), 1.0, true)).is_empty(), "({x}, {y})");
        }
        assert!(drawn(&shot(&rig, MID, f64::NAN, true)).is_empty(), "NaN time");
    }
}
