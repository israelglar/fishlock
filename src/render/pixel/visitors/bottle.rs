//! The message in a bottle (spec 2.3): green glass with a cork, a rolled paper tied with a red ribbon inside. It rocks
//! down from the surface and stays on the sand. A whole-cell sprite hung above its lowest row.

use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::ground::SAND;
use crate::render::pixel::plants::Env;
use crate::sim::{BottleAt, VisitorKind};

/// The level bottle, its cork to the right.
const BOTTLE: [&str; 6] = [
    ".llllllllll.....",
    "lgwwwgggggggl...",
    "gppppprppppgglck",
    "gqqqqqrqqqqgggck",
    "dgggggggggggd...",
    ".dddddddddd.....",
];
/// Its two bottom rows once it lies: the sand has drifted up against both ends (`S` bright, `s` in its shade) and
/// covers all of the last row but the middle.
const LAPPED: [&str; 2] = [".SSgggggggggsS..", "....ddddddd....."];
/// Tilted, it steps one row down every this many columns.
const STEP: i32 = 4;
/// The first column of the sprite from its middle one.
const LEFT: i32 = -8;

fn colour(ch: u8) -> Option<u32> {
    Some(match ch {
        b'd' => 0x14482e,
        b'g' => 0x2f8a50,
        b'l' => 0x9ce8a4,
        b'w' => 0xf0fff0,
        b'p' => 0xfffae0,
        b'q' => 0xf0d49c,
        b'r' => 0xd83838,
        b'c' => 0xf0b070,
        b'k' => 0xb87840,
        b's' => SAND[4],
        b'S' => SAND[5],
        _ => return None,
    })
}

/// Draws the bottle whose lowest point, on its middle column, is `at.pos`. The cork points right with
/// `left_to_right`; tilt 1 lowers the right end, tilt -1 the left one, so it glides down the way it sways.
pub(super) fn draw(c: &mut Canvas, e: &Env, at: &BottleAt, left_to_right: bool) {
    if !at.pos.y.is_finite() || !e.sees(at.pos.x, VisitorKind::Bottle.extent().half_w) {
        return;
    }
    let (ax, bottom) = (e.col_round(at.pos.x), e.f.first_row(at.pos.y));
    let dir = if left_to_right { 1 } else { -1 };
    // Rows the cork end hangs below the other one, in steps.
    let slope = i32::from(at.tilt.signum()) * dir;
    let cells = || {
        BOTTLE.iter().enumerate().flat_map(move |(row, line)| {
            let line = if at.lying { row.checked_sub(BOTTLE.len() - LAPPED.len()).map_or(*line, |k| LAPPED[k]) } else { *line };
            line.bytes().enumerate().filter_map(move |(col, ch)| {
                let col = col as i32;
                Some((col, row as i32 + slope * (col / STEP), colour(ch)?))
            })
        })
    };
    let low = if at.lying { BOTTLE.len() as i32 - 1 } else { cells().map(|(_, row, _)| row).max().unwrap_or(0) };
    for (col, row, hex) in cells() {
        e.pl_hex(c, f64::from(ax + dir * (LEFT + col)), f64::from(bottom - low + row), hex);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::V2;
    use crate::render::pixel::light::{hex, pack};
    use crate::render::pixel::plants::tests::drawn;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::{bottle_at, Detail, Visit};

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const AT: V2 = V2 { x: 100.0, y: 80.0 };
    /// Sinking at each tilt, then lying.
    const POSES: [(i8, bool); 4] = [(-1, false), (0, false), (1, false), (0, true)];

    fn shot(rig: &Rig, pos: V2, (tilt, lying): (i8, bool), ltr: bool) -> Canvas {
        let mut c = rig.canvas();
        draw(&mut c, &rig.env(), &BottleAt { pos, tilt, lying }, ltr);
        c
    }

    /// (first, last) of the columns and of the rows drawn.
    fn bounds(c: &Canvas) -> ((i32, i32), (i32, i32)) {
        let cells = drawn(c);
        let span = |v: Vec<i32>| (*v.iter().min().unwrap(), *v.iter().max().unwrap());
        (span(cells.iter().map(|p| p.0).collect()), span(cells.iter().map(|p| p.1).collect()))
    }

    #[test]
    fn it_is_16_cells_long_on_its_lowest_point_and_inside_its_extent() {
        let ext = VisitorKind::Bottle.extent();
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 200.0, 150.0);
            for (tilt, lying) in POSES {
                for ltr in [true, false] {
                    let c = shot(&rig, AT, (tilt, lying), ltr);
                    let ((x0, x1), (y0, y1)) = bounds(&c);
                    assert_eq!(x1 - x0 + 1, 16, "ppm {ppm} tilt {tilt}");
                    assert_eq!(y1 - y0 + 1, if tilt == 0 { 6 } else { 8 }, "ppm {ppm} tilt {tilt}");
                    assert_eq!(y1, rig.frame.first_row(AT.y), "ppm {ppm} tilt {tilt}: its lowest row");
                    for (x, y) in drawn(&c) {
                        let (dx, dy) = (rig.frame.col_x(x) - AT.x, rig.frame.row_y(y) - AT.y);
                        assert!(dx.abs() <= ext.half_w && dy >= -ext.up && dy <= ext.down, "({dx:.1}, {dy:.1}) mm outside {ext:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_three_tilts_differ_and_tilt_1_lowers_the_right_end() {
        let rig = Rig::new(EXT, 200.0, 150.0);
        let mean_row = |c: &Canvas, right: bool| {
            let ax = rig.env().col_round(AT.x);
            let rows: Vec<i32> = drawn(c).into_iter().filter(|p| (p.0 > ax) == right).map(|p| p.1).collect();
            f64::from(rows.iter().sum::<i32>()) / rows.len() as f64
        };
        for ltr in [true, false] {
            let drop = [-1, 0, 1].map(|tilt| {
                let c = shot(&rig, AT, (tilt, false), ltr);
                mean_row(&c, true) - mean_row(&c, false)
            });
            assert!(drop[0] < -1.0 && drop[1].abs() < 0.5 && drop[2] > 1.0, "ltr {ltr}: {drop:?}");
        }
    }

    #[test]
    fn left_is_the_exact_mirror_of_right_about_the_anchor_cell() {
        let rig = Rig::new(EXT, 200.0, 150.0);
        let ax = rig.env().col_round(AT.x);
        for (tilt, lying) in POSES {
            let (a, b) = (shot(&rig, AT, (tilt, lying), true), shot(&rig, AT, (-tilt, lying), false));
            assert!(!drawn(&a).is_empty());
            for y in 0..a.h {
                for x in 0..a.w {
                    assert_eq!(a.get(x, y), b.get(2 * ax - x, y), "tilt {tilt} cell ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn paper_and_cork_show_in_every_pose_and_the_cork_leads() {
        let rig = Rig::new(LAP, 200.0, 150.0);
        let ax = rig.env().col_round(AT.x);
        for pose in POSES {
            for ltr in [true, false] {
                let c = shot(&rig, AT, pose, ltr);
                let of = |ch: u8| {
                    let col = hex(colour(ch).unwrap());
                    let lit = |y: i32| pack(rig.light.lit(col, rig.frame.t(rig.frame.row_y(y)), 0.0));
                    drawn(&c).into_iter().filter(|&(x, y)| c.get(x, y) == lit(y)).collect::<Vec<_>>()
                };
                assert!(of(b'p').len() + of(b'q').len() >= 12, "{pose:?}: paper");
                let cork = [of(b'c'), of(b'k')].concat();
                assert!(cork.len() >= 4 && cork.iter().all(|p| (p.0 > ax) == ltr), "{pose:?} ltr {ltr}: cork {cork:?}");
            }
        }
    }

    #[test]
    fn lying_it_changes_no_pixel_and_landing_moves_it_a_row_at_most() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 200.0, 150.0);
            let visit = Visit {
                kind: VisitorKind::Bottle,
                start_step: 0,
                y: rig.terrain.surface,
                bob: 0.0,
                left_to_right: true,
                detail: Detail::Bottle { x: AT.x },
            };
            let at = |k: u64| bottle_at(&visit, &rig.terrain, k).unwrap();
            let land = (0..5000).find(|&k| at(k).lying).expect("it lands");
            let frame = |k: u64| {
                let mut c = rig.canvas();
                draw(&mut c, &rig.env(), &at(k), true);
                c
            };
            assert!(frame(land).diff(&frame(land + 777)).is_empty(), "ppm {ppm}: it moves while lying");
            let ((_, a), (_, b)) = (bounds(&frame(land - 1)), bounds(&frame(land)));
            assert!((a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1, "ppm {ppm}: rows {a:?} then {b:?}");
        }
    }

    /// Docked's external above the laptop shares its columns: a bottle on the laptop's floor is not on it.
    #[test]
    fn below_the_canvas_far_off_or_not_a_number_draws_nothing() {
        let rig = Rig::new(EXT, 200.0, 150.0);
        for (x, y) in [(100.0, 170.0), (100.0, 400.0), (-9000.0, 80.0), (9000.0, 80.0), (f64::NAN, 80.0), (100.0, f64::NAN), (100.0, f64::NEG_INFINITY), (1.0e300, 1.0e300)] {
            for pose in POSES {
                assert!(drawn(&shot(&rig, V2::new(x, y), pose, true)).is_empty(), "({x}, {y})");
            }
        }
    }
}
