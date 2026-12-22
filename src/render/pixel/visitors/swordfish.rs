//! The swordfish visitor and the line of bubbles it leaves. The fish is drawn like the whale, per canvas cell
//! from its mm, so it lines up on screens whose art pixels differ; it is in one stiff pose, seen for under half a
//! second per screen, so all of it is silhouette: bill, sickle fin, crescent tail, dark back over a silver belly.

use crate::geom::V2;
use crate::noise::{hash2, lerp, n1};
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::{visitor_at, Visit};

/// Back and fins, flank, belly, the belly's shaded edge, eye.
const BACK: u32 = 0x1a3354;
const FLANK: u32 = 0x4f7fa3;
const BELLY: u32 = 0xe2edf0;
const BELLY_SHADE: u32 = 0xa3bac8;
const EYE: u32 = 0x07080e;

/// Everything below is in mm: `s` along the body from its centre, positive towards the bill, `y` down from the
/// swim line. Tip of the bill, where it meets the head, and the root of the tail.
const TIP: f64 = 74.0;
const HEAD: f64 = 36.0;
const ROOT: f64 = -58.0;
/// End of the tail's tips.
const TAIL: f64 = -74.0;
/// Highest and lowest point: the tip of the dorsal fin and the one of the pectoral.
const UP: f64 = 13.8;
const DOWN: f64 = 11.6;

/// The body's top and bottom edge, (s, y) from the tail to the head.
const TOP: [(f64, f64); 7] = [(ROOT, -1.2), (-35.0, -2.9), (-10.0, -4.9), (10.0, -5.6), (22.0, -4.8), (30.0, -3.2), (HEAD, -1.4)];
const BOTTOM: [(f64, f64); 7] = [(ROOT, 1.2), (-40.0, 2.4), (-20.0, 4.6), (0.0, 6.0), (14.0, 6.0), (28.0, 3.6), (HEAD, 0.9)];

/// The y of an edge at `s`, straight between its points; not a number outside them.
pub(super) fn edge(points: &[(f64, f64)], s: f64) -> f64 {
    let mut y = f64::NAN;
    for w in points.windows(2) {
        let ((a, ya), (b, yb)) = (w[0], w[1]);
        if (a..=b).contains(&s) {
            y = lerp(ya, yb, (s - a) / (b - a));
        }
    }
    y
}

/// Does a fin hold the cell (s, y)?
fn fin(s: f64, y: f64) -> bool {
    // The tall dorsal, a sickle that leans back; `h` is 0 at its foot and 1 at its tip.
    let h = (-y - 4.0) / (UP - 4.0);
    let dorsal = (0.0..=1.0).contains(&h) && (lerp(13.0, 6.0, h.sqrt())..=lerp(25.0, 9.0, h.powf(1.4))).contains(&s);
    // The tail, a crescent with its upper half a little longer; `q` is 0 on the middle line and 1 at the tips.
    let q = if y < 0.0 { -y / (UP - 0.8) } else { y / DOWN };
    let tail = q <= 1.0 && (lerp(-63.0, TAIL, q * q)..=lerp(-55.0, -69.0, q)).contains(&s);
    // The two small ones by the tail.
    let small = (-7.0..=0.0).contains(&y) && (-50.0..=-44.0 + y).contains(&s) || (0.0..=8.5).contains(&y) && (-38.0..=-25.0 - y).contains(&s);
    dorsal || tail || small
}

/// The pectoral fin, in front of the belly, hanging down and back from behind the gills.
fn pectoral(s: f64, y: f64) -> bool {
    let p = (y - 2.5) / (DOWN - 2.5);
    (0.0..=1.0).contains(&p) && (lerp(12.0, -1.0, p)..=lerp(18.0, 2.5, p)).contains(&s)
}

/// The colour of the cell whose centre is (s, y), if the fish covers it; `ky` is the height of a cell.
fn shade(s: f64, y: f64, ky: f64) -> Option<u32> {
    if (HEAD..=TIP).contains(&s) {
        // The bill: the one row that holds its line, and one under it near the head.
        let rows = if s < HEAD + 24.0 { 1.5 } else { 0.5 };
        return (-0.5 * ky..rows * ky).contains(&y).then_some(if y < 0.5 * ky { BACK } else { BELLY_SHADE });
    }
    let (top, bottom) = (edge(&TOP, s), edge(&BOTTOM, s));
    if pectoral(s, y) {
        return Some(BACK);
    }
    // Never under a cell thick, or the root of the tail would break up.
    let body = y >= top && y < bottom || (ROOT..HEAD).contains(&s) && (-0.5 * ky..0.5 * ky).contains(&y);
    if !body {
        return fin(s, y).then_some(BACK);
    }
    Some(if (27.0..29.9).contains(&s) && (-1.9..0.9).contains(&y) {
        EYE
    } else if y < top * 0.25 {
        BACK
    } else if y < bottom * 0.2 {
        FLANK
    } else if y < bottom - ky {
        BELLY
    } else {
        BELLY_SHADE
    })
}

/// Draws the swordfish whose centre is `pos` (mm).
pub(super) fn draw(c: &mut Canvas, e: &Env, pos: V2, left_to_right: bool) {
    if !(pos.x.is_finite() && pos.y.is_finite()) || !e.sees(pos.x, TIP) {
        return;
    }
    let f = e.f;
    let dir = if left_to_right { 1.0 } else { -1.0 };
    let (x0, x1) = (e.col_round(pos.x - TIP) - 1, e.col_round(pos.x + TIP) + 1);
    for cy in f.first_row(pos.y - UP).max(0)..f.first_row(pos.y + DOWN).min(c.h) {
        for cx in x0.max(0)..=x1.min(c.w - 1) {
            if let Some(col) = shade(dir * (f.col_x(cx) - pos.x), f.row_y(cy) - pos.y, f.ky) {
                e.pl_hex(c, f64::from(cx), f64::from(cy), col);
            }
        }
    }
}

/// A place for a bubble every this many mm of the track, `KEEP` of them used, but none where slow noise over `RUN`
/// places is under `GAP`: the line comes in pieces.
const PITCH: f64 = 4.0;
const KEEP: f64 = 0.85;
const RUN: f64 = 5.0;
const GAP: f64 = 0.4;
/// Steps a bubble lasts: what `Visit::steps` leaves after the crossing.
const LIFE: f64 = 45.0;
/// Least and most a bubble rises in its life, and how far off the track it can start, mm.
const RISE: (f64, f64) = (5.0, 11.0);
const OFF: f64 = 1.4;
/// How white a new bubble is, and the levels it fades in.
const WHITE: f64 = 0.8;
const LEVELS: f64 = 6.0;
/// `noise` lanes: is there a bubble, where in its place, how far off the track, how high it rises, the gaps.
const NOISE: i32 = 7301;

/// Draws the bubbles of `visit` as they are at `local_step`; the terrain is `e.terrain`.
pub(super) fn line(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64) {
    let (f, t) = (e.f, e.terrain);
    let Some(k) = local_step.checked_sub(visit.start_step) else { return };
    let (Some(a), Some(b)) = (visitor_at(visit, t, visit.start_step), visitor_at(visit, t, visit.start_step.saturating_add(1))) else { return };
    let per_step = b.x - a.x;
    if !(per_step.is_finite() && per_step != 0.0 && visit.y.is_finite()) {
        return;
    }
    // The end of the tail is this far behind the centre, on the side it came from.
    let behind = visit.kind.extent().half_w * per_step.signum();
    let place = |x: f64| ((x - t.x_min) / PITCH).floor().clamp(-1.0e6, 1.0e6) as i32;
    for i in place(f.ox.max(t.x_min))..=place((f.ox + f64::from(f.w) * f.kx).min(t.x_max)) {
        let roll = |lane: i32| hash2(i, NOISE + lane);
        if roll(0) >= KEEP || n1(f64::from(i) / RUN, NOISE + 4) < GAP {
            continue;
        }
        let x = t.x_min + (f64::from(i) + 0.2 + 0.6 * roll(1)) * PITCH;
        let age = (k as f64 - (x + behind - a.x) / per_step) / LIFE;
        if !(0.0..1.0).contains(&age) || x > t.x_max {
            continue;
        }
        let y = visit.y + (roll(2) * 2.0 - 1.0) * OFF - lerp(RISE.0, RISE.1, roll(3)) * age;
        let cell = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
        // Over whatever is there: it may be rock or sand, not water.
        let white = WHITE * ((1.0 - age) * LEVELS).ceil() / LEVELS;
        c.blend(cell(f.u(x)), cell((y - f.oy) / f.ky), [235.0, 250.0, 255.0], white as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::{Detail, VisitorKind};

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const START: u64 = 100;

    fn drawn(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != 0).collect()
    }

    fn visit(left_to_right: bool) -> Visit {
        Visit { kind: VisitorKind::Swordfish, start_step: START, y: 100.0, left_to_right, bob: 0.0, detail: Detail::None }
    }

    /// The line `k` steps into the visit.
    fn line_at(rig: &Rig, v: &Visit, k: u64) -> Canvas {
        let mut c = rig.canvas();
        line(&mut c, &rig.env(), v, START + k);
        c
    }

    #[test]
    fn it_fills_its_length_and_never_leaves_its_extent() {
        let ext = VisitorKind::Swordfish.extent();
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            for i in 0..12 {
                for ltr in [true, false] {
                    // Every way the cells can lie under it.
                    let pos = V2::new(200.0 + f64::from(i) * 0.13, 150.0 + f64::from(i) * 0.17);
                    let mut c = rig.canvas();
                    draw(&mut c, &rig.env(), pos, ltr);
                    let cells = drawn(&c);
                    for &(x, y) in &cells {
                        let (dx, dy) = (rig.frame.col_x(x) - pos.x, rig.frame.row_y(y) - pos.y);
                        assert!(dx.abs() <= ext.half_w && dy >= -ext.up && dy <= ext.down, "ppm {ppm} {i}: ({dx:.1}, {dy:.1}) mm outside {ext:?}");
                    }
                    let (x0, x1) = (cells.iter().map(|p| p.0).min().unwrap(), cells.iter().map(|p| p.0).max().unwrap());
                    assert!(f64::from(x1 - x0 + 1) * rig.frame.kx > 140.0, "ppm {ppm} {i}: too short");
                    assert!((x0..=x1).all(|x| cells.iter().any(|p| p.0 == x)), "ppm {ppm} {i}: the bill or the tail breaks up");
                }
            }
        }
    }

    #[test]
    fn right_to_left_is_the_mirror_image_and_the_bill_leads() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            // The canvas is symmetric about its centre.
            let pos = V2::new(rig.frame.ox + f64::from(rig.frame.w) * rig.frame.kx / 2.0, 150.0);
            let (mut a, mut b) = (rig.canvas(), rig.canvas());
            draw(&mut a, &rig.env(), pos, true);
            draw(&mut b, &rig.env(), pos, false);
            for y in 0..a.h {
                for x in 0..a.w {
                    assert_eq!(a.get(x, y), b.get(a.w - 1 - x, y), "ppm {ppm} cell ({x},{y})");
                }
            }
            let ahead = |s: f64| drawn(&a).iter().filter(|p| ((rig.frame.col_x(p.0) - pos.x) - s).abs() <= rig.frame.kx / 2.0).count();
            assert!(ahead(68.0) == 1 && ahead(-68.0) >= 2, "ppm {ppm}: the bill is one cell, the tail two tips");
        }
    }

    #[test]
    fn bubbles_appear_behind_the_tail_in_the_order_of_travel() {
        let rig = Rig::new(EXT, 600.0, 300.0);
        for ltr in [true, false] {
            let v = visit(ltr);
            let dir = if ltr { 1.0 } else { -1.0 };
            let mut before: Option<f64> = None;
            for k in 0..=27 {
                let tail = dir * visitor_at(&v, &rig.terrain, START + k).unwrap().x - 75.0;
                let front = drawn(&line_at(&rig, &v, k)).iter().map(|p| dir * rig.frame.col_x(p.0)).max_by(f64::total_cmp);
                if let Some(x) = front {
                    assert!(x <= tail + rig.frame.kx / 2.0, "ltr {ltr} step {k}: a bubble at {x:.1}, the tail at {tail:.1}");
                    assert!(x > tail - 60.0, "ltr {ltr} step {k}: the line ends at {x:.1}, far behind the tail at {tail:.1}");
                    assert!(before.is_none_or(|b| x >= b), "ltr {ltr} step {k}: the front went back");
                }
                before = front.or(before);
            }
            assert!(before.is_some(), "ltr {ltr}: no bubbles");
        }
    }

    #[test]
    fn the_line_fades_and_thins_out_to_nothing() {
        let rig = Rig::new(EXT, 600.0, 300.0);
        for ltr in [true, false] {
            let v = visit(ltr);
            // On black, the brightness of a cell is how white its bubble is.
            let light = |k: u64| {
                let c = line_at(&rig, &v, k);
                drawn(&c).iter().map(|&(x, y)| u64::from(c.get(x, y) & 255)).sum::<u64>()
            };
            let count = |k: u64| drawn(&line_at(&rig, &v, k)).len();
            assert!(count(27) > 40, "ltr {ltr}: {} bubbles", count(27));
            for k in (27..67).step_by(5) {
                assert!(light(k + 5) < light(k), "ltr {ltr}: no fainter {} steps in", k + 5);
            }
            assert!(count(60) < count(40) && count(68) > 0, "ltr {ltr}: {} then {} then {}", count(40), count(60), count(68));
            assert_eq!(v.steps(&rig.terrain), 72);
            assert_eq!(count(72), 0, "ltr {ltr}: bubbles left at the end");
            let mut c = rig.canvas();
            line(&mut c, &rig.env(), &v, START - 1);
            assert!(drawn(&c).is_empty(), "ltr {ltr}: bubbles before the start");
        }
    }

    #[test]
    fn bubbles_rise() {
        let rig = Rig::new(EXT, 600.0, 300.0);
        let mean = |k: u64| {
            let cells = drawn(&line_at(&rig, &visit(true), k));
            cells.iter().map(|p| rig.frame.row_y(p.1)).sum::<f64>() / cells.len() as f64
        };
        assert!(mean(27) - mean(50) > 2.0, "{:.1} then {:.1}", mean(27), mean(50));
    }

    #[test]
    fn bad_positions_draw_nothing() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        for pos in [V2::new(-9000.0, 100.0), V2::new(9000.0, 100.0), V2::new(200.0, -9000.0), V2::new(200.0, 9000.0), V2::new(f64::NAN, 100.0), V2::new(200.0, f64::NAN), V2::new(200.0, f64::INFINITY), V2::new(1.0e300, 1.0e300)] {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), pos, true);
            assert!(drawn(&c).is_empty(), "{pos:?}");
        }
        for y in [f64::NAN, f64::INFINITY, -9000.0, 9000.0, 1.0e300] {
            let c = line_at(&rig, &Visit { y, ..visit(true) }, 20);
            assert!(drawn(&c).is_empty(), "line at {y}");
        }
    }
}
