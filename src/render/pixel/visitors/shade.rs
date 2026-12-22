//! What the boat does to the light under it: the shafts go out in a band that leans as they do, and the water in it
//! is a little darker. The strength depends only on the row, so between two frames only the band's edges change.

use crate::render::pixel::backdrop::SHAFT_LEAN;
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::{boat_at, Visit, VisitorKind};

/// No shade from this far under the surface, mm.
const DEPTH: f64 = 300.0;
/// How much darker the water is right under the hull.
const DARK: f64 = 0.1;
/// Width over which each edge of the band goes from nothing to all, mm.
const EDGE: f64 = 10.0;

/// Shades `c`, which holds only the backdrop yet; `plain` is the same backdrop without its shafts. Nothing for a
/// visit of another kind.
pub(super) fn draw(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64, plain: &Canvas) {
    let Some(at) = boat_at(visit, e.terrain, local_step) else { return };
    let f = e.f;
    let half = VisitorKind::Boat.extent().half_w;
    let reach = half + EDGE / 2.0;
    for cy in 0..f.first_row(f.surface + DEPTH).min(c.h) {
        let ry = f.row_y(cy) - f.surface;
        let down = ry.max(0.0) / DEPTH;
        // The shafts stay out for the first half of the way; the dark fades evenly, or it would look like a slab.
        let (out, dark) = (1.0 - down * down, DARK * (1.0 - down));
        let mid = at.x + SHAFT_LEAN * ry;
        for cx in e.col_round(mid - reach).max(0)..=e.col_round(mid + reach).min(c.w - 1) {
            let a = ((reach - (f.col_x(cx) - mid).abs()) / EDGE).clamp(0.0, 1.0);
            c.shade_far(cx, cy, plain, out * a, dark * a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::light::hex;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::Detail;

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const WATER: u32 = 0x5080a0;
    const SHAFT: u32 = 0xa0c0c0;

    fn visit(left_to_right: bool) -> Visit {
        Visit { kind: VisitorKind::Boat, start_step: 0, y: 0.0, left_to_right, bob: 0.0, detail: Detail::Boat { anchor: None } }
    }

    fn filled(rig: &Rig, col: u32) -> Canvas {
        let mut c = rig.canvas();
        for y in 0..c.h {
            for x in 0..c.w {
                c.put(x, y, hex(col));
            }
        }
        c
    }

    /// The step at which the boat is nearest to `x`.
    fn step_at(rig: &Rig, v: &Visit, x: f64) -> u64 {
        let off = |k: u64| (boat_at(v, &rig.terrain, k).unwrap().x - x).abs();
        (0..=v.steps(&rig.terrain)).filter(|&k| boat_at(v, &rig.terrain, k).is_some()).min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap()
    }

    /// A tank full of light, over water without any, shaded at `step`.
    fn shaded(rig: &Rig, v: &Visit, step: u64) -> Canvas {
        let mut c = filled(rig, SHAFT);
        draw(&mut c, &rig.env(), v, step, &filled(rig, WATER));
        c
    }

    #[test]
    fn deep_rows_and_near_cells_never_change() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 600.0, 400.0);
            let v = visit(true);
            let mut c = filled(&rig, SHAFT);
            let near = |x: i32, y: i32| (x + y) % 3 == 0;
            for y in 0..c.h {
                for x in (0..c.w).filter(|&x| near(x, y)) {
                    c.put_near(x, y, hex(SHAFT));
                }
            }
            draw(&mut c, &rig.env(), &v, step_at(&rig, &v, 250.0), &filled(&rig, WATER));
            let mut changed = 0;
            for y in 0..c.h {
                let deep = rig.frame.row_y(y) - rig.frame.surface >= 300.0;
                for x in 0..c.w {
                    if near(x, y) || deep {
                        assert_eq!(c.get(x, y), SHAFT, "ppm {ppm} cell ({x},{y})");
                    }
                    changed += usize::from(c.get(x, y) != SHAFT);
                }
            }
            assert!(changed > 5_000, "ppm {ppm}: {changed} cells shaded");
        }
    }

    #[test]
    fn the_band_is_as_wide_as_the_hull_and_leans_right_both_ways() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 600.0, 400.0);
            for ltr in [true, false] {
                let v = visit(ltr);
                let step = step_at(&rig, &v, 250.0);
                let at = boat_at(&v, &rig.terrain, step).unwrap().x;
                let c = shaded(&rig, &v, step);
                for depth in [20.0, 100.0, 200.0] {
                    let y = rig.frame.first_row(rig.frame.surface + depth);
                    let xs: Vec<f64> = (0..c.w).filter(|&x| c.get(x, y) != SHAFT).map(|x| rig.frame.col_x(x)).collect();
                    let (a, b) = (xs[0], xs[xs.len() - 1]);
                    let mid = at + 0.42 * depth;
                    assert!(((a + b) / 2.0 - mid).abs() < 2.5, "ppm {ppm} ltr {ltr} depth {depth}: middle {:.1}, not {mid:.1}", (a + b) / 2.0);
                    assert!((b - a - 160.0).abs() < 14.0, "ppm {ppm} ltr {ltr} depth {depth}: {:.1} mm wide", b - a);
                }
            }
        }
    }

    /// A shaft right under the boat, over the same water: near the surface it cannot be told from it any more.
    #[test]
    fn a_shaft_is_gone_under_the_hull() {
        let rig = Rig::new(EXT, 600.0, 400.0);
        let v = visit(true);
        let plain = filled(&rig, WATER);
        let mut c = plain.clone();
        let (on, off) = (rig.env().col_round(250.0), rig.env().col_round(280.0));
        for y in 0..c.h {
            c.put(on, y, hex(SHAFT));
        }
        draw(&mut c, &rig.env(), &v, step_at(&rig, &v, 250.0), &plain);
        let red = |x: i32, y: i32| c.get(x, y) >> 16;
        for y in 0..rig.frame.first_row(rig.frame.surface + 50.0) {
            assert!(red(on, y).abs_diff(red(off, y)) <= 3, "row {y}: the shaft is {:x}, the water {:x}", c.get(on, y), c.get(off, y));
            assert!(red(off, y) < WATER >> 16, "row {y}: the water is not darker");
        }
    }

    #[test]
    fn a_step_changes_only_the_edges() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 600.0, 400.0);
            for ltr in [true, false] {
                let v = visit(ltr);
                let step = step_at(&rig, &v, 250.0);
                let x_at = |k: u64| boat_at(&v, &rig.terrain, k).unwrap().x;
                let (a, b) = (shaded(&rig, &v, step), shaded(&rig, &v, step + 1));
                let mut changed = 0;
                for y in 0..a.h {
                    let mid = x_at(step) + 0.42 * (rig.frame.row_y(y) - rig.frame.surface);
                    for x in (0..a.w).filter(|&x| a.get(x, y) != b.get(x, y)) {
                        let off = ((rig.frame.col_x(x) - mid).abs() - 80.0).abs();
                        assert!(off < 8.0, "ppm {ppm} ltr {ltr} cell ({x},{y}): {off:.1} mm from an edge");
                        changed += 1;
                    }
                }
                assert!(changed > 0, "ppm {ppm} ltr {ltr}: the band stands still");
            }
        }
    }
}
