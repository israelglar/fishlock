//! The manta ray visitor, seen from slightly above and the side. Like the whale it can lie across a
//! bezel and over screens whose art pixels differ, so nothing here is a sprite: the wings are a sheet
//! in body coordinates (`s` mm ahead of the centre, `w` mm towards the viewer), and every canvas column
//! finds from its own mm x which rows that sheet covers. It swims in front of rocks.

use crate::geom::V2;
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::light::{hex, Rgb};
use crate::render::pixel::plants::Env;
use crate::sim::VisitorKind;
use std::f64::consts::TAU;

/// Back shades, dark to light: the far wing, the near side, the lit edges, which close the
/// outline in deep water at night, when the back is as dark as the water.
const BACK: [u32; 3] = [0x0c1522, 0x182638, 0x6484a4];
/// Belly shades: in shadow, and plain. The shoulder patches are the plain one.
const BELLY: [u32; 2] = [0x8ea6ba, 0xdce8ee];
const EYE: u32 = 0xf4f0d0;

/// Seconds of one wing beat.
const BEAT: f64 = 3.0;
/// How far the tips trail the roots, rad; and how far the back edge trails the front, rad per mm.
const LAG: f64 = 1.3;
const TWIST: f64 = 0.012;
/// Half the wing span, the swing of a tip, and the share of it by which a wing beats higher than it sinks.
const SPAN: f64 = 46.0;
const SWING: f64 = 24.0;
const RAISE: f64 = 0.5;
/// The view: a mm towards the viewer goes `NEAR` down the screen and `SLANT` back along it, a mm of height
/// goes `UP` up it, and everything grows by `GROW` per mm towards the viewer.
const NEAR: f64 = 0.42;
const SLANT: f64 = 0.2;
const UP: f64 = 0.85;
const GROW: f64 = 0.004;
/// The sheet is cut into strips this wide, mm.
const STRIP: f64 = 1.0;
/// Thinner than this a part could fall between two rows: a cell is up to 1.48 mm.
const THIN: f64 = 1.6;
/// Body ends: snout and tail root; the tail and head fins go on from there.
const SNOUT: f64 = 34.0;
const RUMP: f64 = -18.0;
const TAIL: f64 = 52.0;
const HORN: f64 = 12.0;
/// How far to each side of the middle the head fins sit.
const HORN_W: f64 = 9.0;

/// Height of the wing sheet over the swim line at (`s`, `w`), mm: a wave that runs out along both wings.
fn lift(s: f64, w: f64, t: f64) -> f64 {
    let q = w.abs() / SPAN;
    SWING * q.powf(1.5) * ((TAU * t / BEAT - LAG * q + TWIST * s).sin() + RAISE)
}

/// Back and front edge of the sheet at `w`: a blunt head, then a wing swept back to a point.
fn edges(w: f64) -> (f64, f64) {
    let q = (w.abs() / SPAN).min(1.0);
    let front = if w.abs() < HORN_W + 2.0 { SNOUT - 0.02 * w * w } else { 34.0 - 40.0 * q.powf(1.6) };
    (RUMP + 9.0 * (q * std::f64::consts::PI).sin() + 6.0 * q, front)
}

/// Thickness of the body over the sheet at (`s`, `w`), mm; 0 out on the wings.
fn hump(s: f64, w: f64) -> f64 {
    let along = ((s - RUMP) / (SNOUT - RUMP)).clamp(0.0, 1.0);
    7.0 * (1.0 - (w / 14.0).powi(2)).max(0.0) * (along * (1.35 - along) * 2.2).min(1.0)
}

/// Colour of the back at (`s`, `w`).
fn back(s: f64, w: f64) -> Rgb {
    let (rear, front) = edges(w);
    let a = w.abs();
    // The pale shoulder patches that lie behind the head on both sides.
    let patch = (9.0..22.0).contains(&a) && (0.0..7.0).contains(&(front - 5.0 - s - 0.25 * (a - 9.0)));
    hex(if patch {
        BELLY[0]
    } else if front - s < 2.4 || (a > HORN_W && s - rear < 2.0) {
        BACK[2]
    } else {
        BACK[usize::from(w > -5.0)]
    })
}

/// Draws the manta whose centre is `pos` (mm), `t` seconds into its crossing.
pub(super) fn draw(c: &mut Canvas, e: &Env, pos: V2, t: f64, left_to_right: bool) {
    let half = VisitorKind::Manta.extent().half_w;
    if !(pos.x.is_finite() && pos.y.is_finite() && t.is_finite()) || !e.sees(pos.x, half) {
        return;
    }
    let f = e.f;
    let dir = if left_to_right { 1.0 } else { -1.0 };
    // Rows of column `cx` whose centres lie from `y0` to `y1` mm below the swim line.
    let fill = |c: &mut Canvas, cx: i32, y0: f64, y1: f64, col: Rgb| {
        for cy in f.first_row(pos.y + y0).max(0)..f.first_row(pos.y + y1).min(f.h) {
            e.pl(c, f64::from(cx), f64::from(cy), col);
        }
    };
    let (first, last) = (f.u(pos.x - half).floor().max(0.0) as i32, f.u(pos.x + half).ceil().min(f64::from(f.w)) as i32);
    for cx in first..last {
        let x = dir * (f.col_x(cx) - pos.x);
        tail(x, t, |y0, y1, col| fill(c, cx, y0, y1, col));
        horn(x, -HORN_W, |y0, y1, col| fill(c, cx, y0, y1, col));
        sheet(x, t, |y0, y1, col| fill(c, cx, y0, y1, col));
        horn(x, HORN_W, |y0, y1, col| fill(c, cx, y0, y1, col));
    }
    // The eye, one cell at the root of the near head fin.
    let (ex, ey) = (f.u(pos.x + dir * 32.0), f.first_row(pos.y + 1.0));
    e.pl(c, ex, f64::from(ey), hex(EYE));
}

/// The wings and the body in the column `x` mm ahead of the centre, strip by strip from the far tip to the near.
fn sheet(x: f64, t: f64, mut fill: impl FnMut(f64, f64, Rgb)) {
    let at = |w: f64| {
        let grow = 1.0 + GROW * w;
        ((x + SLANT * w) / grow, grow)
    };
    let top = |w: f64| {
        let (s, grow) = at(w);
        grow * (NEAR * w - UP * (lift(s, w, t) + hump(s, w)))
    };
    for i in 0..(2.0 * SPAN / STRIP) as i32 {
        let w = -SPAN + f64::from(i) * STRIP;
        let mid = w + STRIP / 2.0;
        let s = at(mid).0;
        let (rear, front) = edges(mid);
        if !(rear..=front).contains(&s) {
            continue;
        }
        let (y0, y1) = (top(w), top(w + STRIP));
        let under = THIN + 0.7 * hump(s, mid);
        if mid > 0.0 && y1 < y0 {
            // The near wing is raised past the line of sight: this is its underside.
            fill(y1, y0 + THIN, hex(BELLY[usize::from(front - s > 3.0 && s - rear > 4.0)]));
        } else {
            fill(y0.min(y1), y0.max(y1), back(s, mid));
            // What the next strip leaves uncovered is the belly's edge; the far wing's is in its shade.
            fill(y0.max(y1), y0.max(y1) + under, if mid > 0.0 { hex(BELLY[1]) } else { back(s, mid) });
        }
    }
}

/// The head fin at `w`, curling down ahead of the snout.
fn horn(x: f64, w: f64, mut fill: impl FnMut(f64, f64, Rgb)) {
    let u = (x + SLANT * w - SNOUT + 5.0) / (HORN + 5.0);
    if (0.0..=1.0).contains(&u) {
        let y = NEAR * w - 2.5 + 5.0 * u * u;
        let thick = 5.0 - 2.5 * u;
        fill(y - thick / 2.0, y + thick / 2.0, hex(BACK[usize::from(w > 0.0)]));
        fill(y - thick / 2.0, y - thick / 2.0 + THIN, hex(BACK[2]));
    }
}

/// The tail: as long as the body, a whip that follows the beat a little.
fn tail(x: f64, t: f64, mut fill: impl FnMut(f64, f64, Rgb)) {
    let u = (RUMP + 4.0 - x) / (TAIL + 4.0);
    if (0.0..=1.0).contains(&u) {
        let y = -2.0 + 5.0 * u + 3.0 * u * (TAU * t / BEAT - 2.0 - 2.0 * u).sin();
        let thick = (4.5 * (1.0 - 2.0 * u)).max(THIN);
        fill(y - thick / 2.0, y + thick / 2.0, hex(BACK[1]));
        fill(y - thick / 2.0, y - thick / 2.0 + THIN, hex(BACK[2]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    /// `n` moments spread over one beat.
    fn beat(n: i32) -> impl Iterator<Item = f64> {
        (0..n).map(move |k| BEAT * f64::from(k) / f64::from(n))
    }

    #[test]
    fn it_is_about_130_mm_long_with_a_tail_as_long_as_its_body() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            let mut rows = std::collections::BTreeSet::new();
            for t in beat(5) {
                let cells = drawn(&shot(&rig, MID, t, true));
                let x = |c: i32| rig.frame.col_x(c) - MID.x;
                let (x0, x1) = (cells.iter().map(|p| p.0).min().unwrap(), cells.iter().map(|p| p.0).max().unwrap());
                assert!((110.0..=140.0).contains(&(x(x1) - x(x0))), "ppm {ppm} t {t}: {} mm long", x(x1) - x(x0));
                rows.extend(cells.iter().map(|p| p.1));
                // Behind the wings only the thin tail is left, without a gap.
                for cx in (x0..=x1).filter(|&cx| x(cx) < -40.0) {
                    let rows = cells.iter().filter(|p| p.0 == cx).count();
                    assert!((1..=3).contains(&rows), "ppm {ppm} t {t}: {rows} rows of tail at {}", x(cx));
                }
            }
            let swept = f64::from(rows.last().unwrap() - rows.first().unwrap() + 1) * rig.frame.ky;
            assert!((60.0..=84.0).contains(&swept), "ppm {ppm}: the beat sweeps {swept} mm");
        }
    }

    #[test]
    fn right_to_left_is_the_mirror_image() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            // The canvas is symmetric about its centre; put the manta there.
            let pos = V2::new(rig.frame.ox + f64::from(rig.frame.w) * rig.frame.kx / 2.0, 150.0);
            for t in beat(5) {
                let (a, b) = (shot(&rig, pos, t, true), shot(&rig, pos, t, false));
                for (x, y) in (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))) {
                    assert_eq!(a.get(x, y), b.get(a.w - 1 - x, y), "ppm {ppm} t {t} cell ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn it_never_leaves_its_extent() {
        let ext = VisitorKind::Manta.extent();
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            for t in beat(40) {
                for ltr in [true, false] {
                    for (x, y) in drawn(&shot(&rig, MID, t, ltr)) {
                        let (dx, dy) = (rig.frame.col_x(x) - MID.x, rig.frame.row_y(y) - MID.y);
                        // One cell inside the sides: there `draw` stops looking, so a part that got there would be cut off.
                        assert!(dx.abs() < ext.half_w - 1.5 && dy >= -ext.up && dy <= ext.down, "ppm {ppm} t {t} ltr {ltr}: ({dx:.1}, {dy:.1}) mm");
                    }
                }
            }
        }
    }

    #[test]
    fn both_wings_beat_together_and_the_tips_move_most_and_last() {
        // When, in a beat, the sheet is highest at `w`, and how far it travels there.
        let peak = |w: f64| {
            let (mut best, mut low) = ((0.0, f64::MIN), f64::MAX);
            for t in beat(300) {
                let z = lift(0.0, w, t);
                low = low.min(z);
                if z > best.1 {
                    best = (t, z);
                }
            }
            (best.0, best.1 - low)
        };
        let at = [0.25, 0.5, 0.75, 1.0].map(|q| peak(q * SPAN));
        assert!(at.windows(2).all(|p| p[1].0 > p[0].0 + 0.05 && p[1].1 > p[0].1 * 1.3), "peak time and travel from root to tip: {at:?}");
        assert_eq!(peak(-SPAN), peak(SPAN));
        assert!(lift(0.0, 0.0, 0.7).abs() < 1.0e-9, "the body does not flap");

        // On the canvas: the drawn top over the far tip travels, the snout's hardly does.
        let rig = Rig::new(EXT, 400.0, 300.0);
        let travel = |x: f64| {
            let cx = rig.frame.u(MID.x + x) as i32;
            let tops: Vec<i32> = beat(20).map(|t| drawn(&shot(&rig, MID, t, true)).iter().filter(|p| p.0 == cx).map(|p| p.1).min().unwrap()).collect();
            tops.iter().max().unwrap() - tops.iter().min().unwrap()
        };
        let (tip, snout) = (travel(3.0), travel(32.0));
        assert!(tip >= 12 && snout <= 3, "far tip {tip} rows, snout {snout}");
    }

    #[test]
    fn both_art_sizes_show_the_same_silhouette() {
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
    }

    #[test]
    fn it_swims_in_front_of_rocks() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        let mut c = rig.canvas();
        for y in 0..c.h {
            for x in 0..c.w {
                c.put_near(x, y, hex(0x336699));
            }
        }
        draw(&mut c, &rig.env(), MID, 1.0, true);
        let open = shot(&rig, MID, 1.0, true);
        for (x, y) in drawn(&open) {
            assert_eq!(c.get(x, y), open.get(x, y), "rock hides cell ({x},{y})");
        }
    }

    #[test]
    fn bad_positions_draw_nothing() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        // The last two are just above and below the screen: its edge rows must stay empty.
        for (x, y) in [(-9000.0, 100.0), (9000.0, 100.0), (f64::NAN, 100.0), (100.0, f64::INFINITY), (1.0e300, 1.0e300), (200.0, -60.0), (200.0, 360.0)] {
            assert!(drawn(&shot(&rig, V2::new(x, y), 1.0, true)).is_empty(), "({x}, {y})");
        }
        assert!(drawn(&shot(&rig, MID, f64::NAN, true)).is_empty(), "NaN time");
    }
}
