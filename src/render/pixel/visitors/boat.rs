//! The boat seen from below: its hull, the anchor on its chain and the sand it raises. The hull is drawn like the
//! whale, per canvas cell from its mm, so it lines up on both sides of a bezel; the anchor is a whole-cell sprite hung
//! above its lowest row. All of it is a function of `BoatAt`: at anchor nothing changes once the sand has settled.

use super::swordfish::edge;
use crate::geom::V2;
use crate::noise::{lerp, n2};
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::render::pixel::residents::puff;
use crate::rng::mix;
use crate::sim::{boat_at, Visit, VisitorKind};
use std::f64::consts::TAU;

/// The planking, the seams between the planks, the bilge under its turn, keel and rudder, the keel's lit edge.
const PLANK: u32 = 0x1c3350;
const SEAM: u32 = 0x0f1f36;
const BILGE: u32 = 0x12243d;
const KEEL: u32 = 0x0a1526;
const RIM: u32 = 0x34557a;
/// The propeller's blades, lit and in shade, and its hub.
const BRONZE: [u32; 2] = [0xc08a48, 0x7a5430];
/// The foam at the waterline, and its lower edge.
const FOAM: [u32; 2] = [0xf4fcff, 0xa8d4e4];

/// Everything below is in mm: `s` along the hull from its middle, positive towards the bow, `y` down from the surface.
/// Either end of the hull, and its lowest point.
const HALF: f64 = 80.0;
const DEEP: f64 = 45.0;
/// The bottom edge of the planking, (s, y) from the stern to the bow: it sweeps up over the propeller, and the stem
/// falls steeply enough to hide where the chain comes out.
const BOTTOM: [(f64, f64); 13] = [
    (-HALF, 6.0), (-78.0, 13.0), (-66.0, 16.5), (-52.0, 21.0), (-38.0, 27.5), (-20.0, 32.5), (5.0, 35.0),
    (30.0, 34.5), (48.0, 31.5), (62.0, 26.0), (71.0, 19.5), (77.0, 11.0), (HALF, 0.0),
];
/// The keel's lower edge, from its heel by the propeller to where it runs into the stem.
const KEEL_LINE: [(f64, f64); 4] = [(HEEL, 43.0), (20.0, 41.5), (46.0, 37.0), (62.0, 26.0)];
const HEEL: f64 = -42.0;
/// The rudder's front edge; the shoe under the propeller runs from the heel to it.
const RUDDER: f64 = -63.0;
/// Middle of the propeller, and the length of a blade.
const PROP: (f64, f64) = (-54.0, 31.5);
const BLADE: f64 = 10.0;
/// Mm the boat covers in a turn of its propeller.
const PITCH: f64 = 120.0;
/// Where the seams run, in shares of the planking's depth.
const SEAMS: [f64; 3] = [0.42, 0.62, 0.8];
/// The foam reaches from `FOAM_Y.0` to `FOAM_Y.1` mm under the surface; the screens start at 8.
const FOAM_Y: (f64, f64) = (8.0, 15.0);
/// `noise` lane of the foam.
const FOAM_NOISE: i32 = 7411;

/// The propeller's colour at (s, y): three blades seen from the side, so each is as long as its upright part.
fn propeller(s: f64, y: f64, turn: f64) -> Option<u32> {
    let (ds, dy) = (s - PROP.0, y - PROP.1);
    if (-4.0..=HEEL - PROP.0).contains(&ds) && dy.abs() <= 1.5 {
        return Some(KEEL);
    }
    (0..3).find_map(|i| {
        let (sin, cos) = (TAU * (turn + f64::from(i) / 3.0)).sin_cos();
        let along = dy / (BLADE * cos);
        // Wide towards the tip, and twisted: a blade on the near side leans the other way.
        let blade = (0.0..=1.0).contains(&along) && (ds - 2.0 * sin * along).abs() <= 1.0 + 2.2 * (along * (2.0 - along)).sqrt();
        blade.then_some(BRONZE[usize::from(sin < 0.0)])
    })
}

/// The colour of the cell whose centre is (s, y), if the boat covers it; `x` is where the boat is, `ky` the height of
/// a cell.
fn shade(s: f64, y: f64, x: f64, ky: f64) -> Option<u32> {
    if y < 0.0 {
        return None;
    }
    let bottom = edge(&BOTTOM, s);
    if y < bottom {
        // The foam tears as the boat goes, and stands when it stands.
        let torn = lerp(FOAM_Y.0, FOAM_Y.1, n2(s / 5.0, x / 14.0, FOAM_NOISE));
        if y < torn {
            return Some(FOAM[usize::from(y >= torn - ky)]);
        }
        let share = y / bottom;
        return Some(if y >= bottom - ky {
            KEEL
        } else if SEAMS.iter().any(|q| (0.0..ky).contains(&(y - q * bottom))) {
            SEAM
        } else if share > SEAMS[1] {
            BILGE
        } else {
            PLANK
        });
    }
    let keel = edge(&KEEL_LINE, s);
    if y < keel {
        return Some(if y >= keel - ky { RIM } else { KEEL });
    }
    if (43.0 - ky..DEEP).contains(&y) && (RUDDER - 8.0..=HEEL).contains(&s) {
        return Some(KEEL);
    }
    // The rudder, wider at its foot.
    if y < DEEP && (lerp(-69.0, -76.0, (y - 12.0) / 30.0)..=RUDDER).contains(&s) {
        return Some(if s > RUDDER - 1.5 { RIM } else { KEEL });
    }
    propeller(s, y, x / PITCH)
}

/// The hull with its middle at `x` (mm).
fn hull(c: &mut Canvas, e: &Env, x: f64, left_to_right: bool) {
    let f = e.f;
    if !e.sees(x, HALF) {
        return;
    }
    let dir = if left_to_right { 1.0 } else { -1.0 };
    let (x0, x1) = (e.col_round(x - HALF) - 1, e.col_round(x + HALF) + 1);
    for cy in f.first_row(f.surface).max(0)..f.first_row(f.surface + DEEP).min(c.h) {
        for cx in x0.max(0)..=x1.min(c.w - 1) {
            if let Some(col) = shade(dir * (f.col_x(cx) - x), f.row_y(cy) - f.surface, x, f.ky) {
                e.pl_hex(c, f64::from(cx), f64::from(cy), col);
            }
        }
    }
}

/// The anchor: ring, stock, shank, and two arms with their flukes.
const ANCHOR: [&str; 13] = [
    "....lll....",
    "....l.b....",
    "....lbb....",
    ".lllllbbbb.",
    "....lbd....",
    "....lbd....",
    "....lbd....",
    ".l..lbd..b.",
    "lll.lbd.bbb",
    ".lb.lbd.bd.",
    ".lbblbdbbd.",
    "..lbbbbbd..",
    "....bbd....",
];
/// The first column of the sprite, and of the chain, from the cell right of the anchor's column.
const LEFT: i32 = -5;
const CHAIN_LEFT: i32 = -1;
/// The chain's rows, counted up from the ring: a link seen flat, then one on its edge.
const LINKS: [&str; 5] = ["lb", "lb", "lb", "dd", "dd"];
/// Rows of the lying anchor that the sand can hide.
const SUNK: i32 = 2;

fn iron(ch: u8) -> Option<u32> {
    Some(match ch {
        b'd' => 0x465260,
        b'b' => 0x8492a0,
        b'l' => 0xdce8f0,
        _ => return None,
    })
}

/// The anchor whose lowest point is `at`, lying or not, on its chain from the surface.
fn anchor(c: &mut Canvas, e: &Env, at: V2, lying: bool) {
    if !at.y.is_finite() || !e.sees(at.x, VisitorKind::Boat.extent().half_w) {
        return;
    }
    let (ax, bottom) = (e.col_round(at.x), e.f.first_row(at.y));
    let ring = bottom - (ANCHOR.len() as i32 - 1);
    for y in e.f.first_row(e.f.surface).max(0)..ring.min(c.h) {
        let link = LINKS[((ring - 1 - y) as usize) % LINKS.len()];
        for (x, col) in (ax + CHAIN_LEFT..).zip(link.bytes().filter_map(iron)) {
            e.pl_hex(c, f64::from(x), f64::from(y), col);
        }
    }
    for (row, line) in ANCHOR.iter().enumerate() {
        let y = ring + row as i32;
        for (x, ch) in (ax + LEFT..).zip(line.bytes()) {
            let hidden = lying && y > bottom - SUNK && y >= e.ground_row(x);
            if let Some(col) = iron(ch).filter(|_| !hidden) {
                e.pl_hex(c, f64::from(x), f64::from(y), col);
            }
        }
    }
}

/// Hull, chain, anchor and sand; nothing for a visit of another kind.
pub(super) fn draw(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64, scene_seed: u64) {
    let Some(at) = boat_at(visit, e.terrain, local_step) else { return };
    if let Some(pos) = at.anchor {
        anchor(c, e, pos, at.landed.is_some());
        if let Some(k) = at.landed {
            puff(c, e, pos.x, k, mix(mix(scene_seed, visit.kind as u64), visit.start_step));
        }
    }
    hull(c, e, at.x, visit.left_to_right);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::plants::tests::drawn;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::residents::acts::PUFF_STEPS;
    use crate::sim::{Anchor, Detail};

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const STAY: u64 = 300;
    /// The anchor's column.
    const AX: f64 = 250.0;

    fn rig(ppm: f64) -> Rig {
        Rig::new(ppm, 400.0, 300.0)
    }

    fn visit(anchored: bool, left_to_right: bool) -> Visit {
        let anchor = anchored.then_some(Anchor { x: AX, stay: STAY });
        Visit { kind: VisitorKind::Boat, start_step: 100, y: -8.0, bob: 0.0, left_to_right, detail: Detail::Boat { anchor } }
    }

    fn shot(rig: &Rig, v: &Visit, step: u64) -> Canvas {
        let mut c = rig.canvas();
        draw(&mut c, &rig.env(), v, step, 3);
        c
    }

    fn hull_at(rig: &Rig, x: f64, ltr: bool) -> Canvas {
        let mut c = rig.canvas();
        hull(&mut c, &rig.env(), x, ltr);
        c
    }

    /// The step at which the visit's anchor lands.
    fn landing(rig: &Rig, v: &Visit) -> u64 {
        (0..5000).find(|&k| boat_at(v, &rig.terrain, k).is_some_and(|b| b.landed.is_some())).expect("it lands")
    }

    #[test]
    fn the_hull_fills_its_length_and_depth_and_stays_inside_its_extent() {
        let ext = VisitorKind::Boat.extent();
        for ppm in [EXT, LAP] {
            let rig = rig(ppm);
            for i in 0..12 {
                for ltr in [true, false] {
                    let x = 200.0 + f64::from(i) * 0.13;
                    let at: Vec<_> = drawn(&hull_at(&rig, x, ltr)).iter().map(|p| (rig.frame.col_x(p.0) - x, rig.frame.row_y(p.1) - rig.frame.surface)).collect();
                    assert!(at.iter().all(|p| p.0.abs() <= ext.half_w && p.1 <= ext.down), "ppm {ppm} {i}: outside {ext:?}");
                    let (a, b) = at.iter().fold((0.0f64, 0.0f64), |m, p| (m.0.min(p.0), m.1.max(p.0)));
                    let low = at.iter().map(|p| p.1).fold(0.0, f64::max);
                    assert!(b - a > 150.0 && low > ext.down - 2.0, "ppm {ppm} {i}: {a:.1}..{b:.1} mm, {low:.1} deep");
                }
            }
        }
    }

    #[test]
    fn right_to_left_is_the_mirror_image_and_the_rudder_trails() {
        for ppm in [EXT, LAP] {
            let rig = rig(ppm);
            // The canvas is symmetric about its centre.
            let x = rig.frame.ox + f64::from(rig.frame.w) * rig.frame.kx / 2.0;
            let (a, b) = (hull_at(&rig, x, true), hull_at(&rig, x, false));
            for cy in 0..a.h {
                for cx in 0..a.w {
                    assert_eq!(a.get(cx, cy), b.get(a.w - 1 - cx, cy), "ppm {ppm} cell ({cx},{cy})");
                }
            }
            let low = |ahead: bool| drawn(&a).iter().filter(|p| (rig.frame.col_x(p.0) - x).abs() > 65.0 && (rig.frame.col_x(p.0) > x) == ahead).map(|p| rig.frame.row_y(p.1)).fold(0.0, f64::max);
            assert!(low(false) > low(true) + 10.0, "ppm {ppm}: the rudder is not at the stern");
        }
    }

    /// The boat lies across the bezel between screens whose cells differ.
    #[test]
    fn both_densities_draw_the_same_outline_in_mm() {
        let (a, b) = (rig(EXT), rig(LAP));
        for ltr in [true, false] {
            let mm = |r: &Rig| drawn(&hull_at(r, 200.0, ltr)).iter().map(|p| (r.frame.col_x(p.0), r.frame.row_y(p.1))).collect::<Vec<_>>();
            let (pa, pb) = (mm(&a), mm(&b));
            let (kx, ky) = (a.frame.kx.max(b.frame.kx), a.frame.ky.max(b.frame.ky));
            for (from, to) in [(&pa, &pb), (&pb, &pa)] {
                for p in from {
                    assert!(to.iter().any(|q| (p.0 - q.0).abs() <= kx && (p.1 - q.1).abs() <= ky), "ltr {ltr}: only one density covers {p:?}");
                }
            }
        }
    }

    #[test]
    fn at_anchor_nothing_changes_once_the_sand_has_settled() {
        for ppm in [EXT, LAP] {
            let rig = rig(ppm);
            for ltr in [true, false] {
                let v = visit(true, ltr);
                let land = landing(&rig, &v);
                let still = shot(&rig, &v, land + PUFF_STEPS);
                assert!(!shot(&rig, &v, land + 10).diff(&still).is_empty(), "ppm {ppm} ltr {ltr}: no sand");
                assert!(still.diff(&shot(&rig, &v, land + STAY - 1)).is_empty(), "ppm {ppm} ltr {ltr}: it moves at anchor");
            }
        }
    }

    #[test]
    fn the_chain_runs_unbroken_from_the_hull_to_the_anchor() {
        for ppm in [EXT, LAP] {
            let rig = rig(ppm);
            let ax = rig.env().col_round(AX);
            for ltr in [true, false] {
                let v = visit(true, ltr);
                let land = landing(&rig, &v);
                for step in [land - 60, land - 31, land + PUFF_STEPS] {
                    let c = shot(&rig, &v, step);
                    let ring = rig.frame.first_row(boat_at(&v, &rig.terrain, step).unwrap().anchor.unwrap().y) - 12;
                    assert!(ring > 40, "step {step}: the ring at row {ring} is not clear of the hull");
                    for y in 0..ring {
                        assert!(c.get(ax - 1, y) != 0 && c.get(ax, y) != 0, "ppm {ppm} ltr {ltr} step {step}: a gap at row {y}");
                    }
                    let wide = |y: i32| (0..c.w).filter(|&x| c.get(x, y) != 0).count();
                    assert_eq!((wide(ring - 1), wide(ring + 3)), (2, 9), "ppm {ppm} ltr {ltr} step {step}: chain, then the stock");
                }
            }
        }
    }

    /// Docked's external above the laptop shares its columns: it shows the chain of an anchor on the laptop's floor.
    #[test]
    fn a_canvas_that_ends_above_the_floor_shows_chain_but_no_anchor_and_no_sand() {
        let mut rig = rig(EXT);
        let v = visit(true, true);
        let land = landing(&rig, &v);
        rig.frame.h = 100;
        let ax = rig.env().col_round(AX);
        for step in [land, land + 10, land + PUFF_STEPS] {
            let c = shot(&rig, &v, step);
            for y in 40..c.h {
                let row: Vec<i32> = (0..c.w).filter(|&x| c.get(x, y) != 0).collect();
                assert_eq!(row, [ax - 1, ax], "step {step} row {y}");
            }
        }
    }

    #[test]
    fn a_boat_without_an_anchor_draws_only_its_hull() {
        let rig = rig(EXT);
        let v = visit(false, true);
        for step in (100..600).step_by(50) {
            let x = boat_at(&v, &rig.terrain, step).unwrap().x;
            assert!(shot(&rig, &v, step).diff(&hull_at(&rig, x, true)).is_empty(), "step {step}");
        }
    }

    #[test]
    fn bad_positions_draw_nothing() {
        let rig = rig(EXT);
        for x in [-9000.0, 9000.0, f64::NAN, f64::INFINITY, 1.0e300] {
            assert!(drawn(&hull_at(&rig, x, true)).is_empty(), "hull at {x}");
        }
        for (x, y) in [(-9000.0, 100.0), (9000.0, 100.0), (f64::NAN, 100.0), (AX, f64::NAN), (AX, f64::INFINITY), (AX, -9000.0), (1.0e300, 1.0e300)] {
            let mut c = rig.canvas();
            anchor(&mut c, &rig.env(), V2::new(x, y), true);
            assert!(drawn(&c).is_empty(), "anchor at ({x}, {y})");
        }
    }
}
