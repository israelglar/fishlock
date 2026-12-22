//! The animals and air of the tank, ported from the mockup's eel, crab, bubble and far-fish blocks:
//! garden eels, the crab, rising bubbles and shoals of tiny far fish. Eels and far fish follow the
//! 10 Hz plant clock; the crab moves at the sim's 30 Hz, bubbles at 15 Hz.

use super::canvas::{round_half_up, Canvas};
use super::frame::PX;
use super::light::{hex, mix, mul, Rgb};
use super::lag;
use super::plants::Env;
use crate::rng::{mix as mix_seed, Rng};
use crate::sim::{Bubble, Crab, Eel, PieceKind, Scene, DT, RISE_BASE, RISE_PER_SIZE};
use crate::terrain::Terrain;

const EEL_SINK: i32 = 1;
const CRAB_SINK: i32 = 1;
/// Where the crab's feet stand when its range lies in front of a wreck, in art rows under the
/// ground line: the hull is drawn up to 11 rows under it (`props::SINK` and the keel), so the
/// crab walks on the foreground sand below the keel instead of hanging on the planks.
const CRAB_SINK_AT_WRECK: i32 = 12;
/// Lanes of the far fish's own RNG.
const FAR_LANE: u64 = 0xFA20_0001;
/// One shoal per this much tank width (two per 800 mm), at least one, mm.
const SHOAL_EVERY_MM: f64 = 400.0;
const MAX_SHOALS: usize = 40;
const SHOAL_SIZE: (u64, u64) = (12, 14);
/// A shoal spreads this far, mm.
const SHOAL_W: f64 = 90.0;
const SHOAL_H: f64 = 39.0;
/// Far fish swim this fast, mm/s (5.5 art px), each shoal 0.85..1.15 of it and either way.
const FAR_SPEED: f64 = 5.5 * PX;
/// The tank's width plus this much (both sides) is the stretch a shoal wraps over, mm.
const WRAP_MARGIN: f64 = 45.0;
/// Far fish swim in the upper part of the shallowest water: this share of its depth.
const FAR_DEPTH: (f64, f64) = (0.2, 0.5);

/// Eel colours in stripes of two rows: [front, back] of the pale stripe, then of the dark one.
const EEL: [[u32; 2]; 2] = [[0xf4e2b0, 0xcdb27c], [0xe09a4a, 0xb06a30]];
const EEL_TIP: u32 = 0xf4e2b0;
const EYE: [f32; 3] = [12.0, 12.0, 20.0];

pub(super) fn eels(c: &mut Canvas, e: &Env, eels: &[Eel]) {
    for eel in eels.iter().filter(|g| e.sees(g.x, 6.0 * PX)) {
        let ax = e.col_round(eel.x);
        let ay = e.ground_row(ax) + EEL_SINK;
        let full = eel.height / PX;
        let h = round_half_up(full * eel.out).max(0.0) as i32;
        for i in 0..h {
            let stripe = usize::from(i % 4 >= 2);
            let x = f64::from(ax) + (e.t * 1.2 + eel.phase + f64::from(i) * 0.2).sin() * 1.6 * f64::from(i) / full;
            let y = f64::from(ay - i);
            e.pl_hex(c, x, y, EEL[stripe][0]);
            e.pl_hex(c, x + 1.0, y, EEL[stripe][1]);
            if i > h - 3 && h > 4 {
                e.pl_hex(c, x + 2.0, y, EEL_TIP);
                if i == h - 1 {
                    e.pl(c, x + 1.0, y, EYE);
                }
            }
        }
    }
}

/// Rows under the ground line the crab walks at: the same for its whole range, so it never jumps
/// while it walks.
fn crab_sink(scene: &Scene) -> i32 {
    let Some((lo, hi)) = scene.crab else { return CRAB_SINK };
    let wreck = scene.pieces.iter().any(|p| p.kind == PieceKind::Wreck && p.span().0 < hi && p.span().1 > lo);
    if wreck { CRAB_SINK_AT_WRECK } else { CRAB_SINK }
}

/// The crab: a 11 x 5 body with eyes, claws and two legs a side that alternate while it walks.
pub(super) fn crab(c: &mut Canvas, e: &Env, crab: &Crab, scene: &Scene, time: f64, hat: bool) {
    if !e.sees(crab.x, 9.0 * PX) {
        return;
    }
    let pal = [0x8c2a20, 0xd84a30, 0xff8a5a].map(hex);
    let ax = e.col_round(crab.x);
    let g = e.ground_row(ax);
    // `sees` checks x only: on a screen above the one whose floor this is, the crab is not here.
    if g >= c.h {
        return;
    }
    // The clamp is for the wreck case: its lower sand may lie just under this canvas.
    let ay = (g + crab_sink(scene)).min(c.h - 1);
    let l = if crab.walking { (time * 8.0).floor() as i64 & 1 } else { 0 };
    let (x, y) = (f64::from(ax), f64::from(ay));
    for i in -5..=5 {
        let rows = 5 - if i32::abs(i) > 3 { 2 } else { 0 };
        for j in 0..rows {
            let tone = if j > 2 { 2 } else if j < 1 { 0 } else { 1 };
            e.pl(c, x + f64::from(i), y - 2.0 - f64::from(j), pal[tone]);
        }
    }
    for d in [-1.0, 1.0] {
        for k in 0..3_i64 {
            let kf = k as f64;
            e.pl(c, x + d * (5.0 + kf), y - 2.0 + ((k + l) & 1) as f64, pal[0]);
            e.pl(c, x + d * (4.0 + kf), y - 1.0 + ((k + l + 1) & 1) as f64, pal[0]);
        }
        e.pl(c, x + d * 7.0, y - 5.0, pal[1]);
        e.pl(c, x + d * 8.0, y - 6.0, pal[2]);
        e.pl(c, x + d * 8.0, y - 7.0, pal[1]);
        e.pl(c, x + d * 6.0, y - 7.0, pal[2]);
        e.pl(c, x + d * 7.0, y - 8.0, pal[2]);
        e.pl(c, x + d * 2.0, y - 7.0, [250.0, 250.0, 240.0]);
        e.pl(c, x + d * 2.0, y - 8.0, [15.0, 15.0, 20.0]);
    }
    if hat {
        // The tip trails behind the crab, as a cap does on something walking.
        let t = if crab.dir < 0.0 { 1.0 } else { -1.0 };
        for (dx, dy, white) in HAT {
            e.pl_hex(c, x + t * dx, y + dy, if white { HAT_WHITE } else { HAT_RED });
        }
    }
}

const HAT_RED: u32 = 0xd02030;
const HAT_WHITE: u32 = 0xf4f4f0;
/// (dx, dy, white?) from the foot anchor: brim between the eyes, cone, drooping tip with a pompom.
const HAT: [(f64, f64, bool); 10] = [
    (-1.0, -7.0, true),
    (0.0, -7.0, true),
    (1.0, -7.0, true),
    (-1.0, -8.0, false),
    (0.0, -8.0, false),
    (1.0, -8.0, false),
    (0.0, -9.0, false),
    (1.0, -9.0, false),
    (2.0, -10.0, false),
    (3.0, -10.0, true),
];

/// How far a bubble's cells are mixed from the water towards white.
pub(super) const BUBBLE_MIX: f64 = 0.62;

/// A bubble's colour at canvas row `cy`: the water there mixed towards white by `k`.
pub(super) fn bubble_colour(e: &Env, cy: i32, k: f64) -> Rgb {
    mix(e.light.water(e.f.t(e.f.row_y(cy))), [235.0, 250.0, 255.0], k)
}

/// One bubble with its top-left cell at (`cx`, `cy`): size 1 one cell, 2 a 2 x 2 with a bright corner, 3 and up a
/// 4 x 4 ring with a bright middle cell.
pub(super) fn bubble_cells(c: &mut Canvas, e: &Env, cx: i32, cy: i32, size: u8) {
    const RING: [(i32, i32); 8] = [(1, 0), (2, 0), (0, 1), (0, 2), (3, 1), (3, 2), (1, 3), (2, 3)];
    let col = bubble_colour(e, cy, BUBBLE_MIX);
    let hi = [255.0, 255.0, 255.0];
    match size {
        1 => c.put(cx, cy, col),
        2 => {
            c.put(cx, cy, hi);
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                c.put(cx + dx, cy + dy, col);
            }
        }
        _ => {
            for (dx, dy) in RING {
                c.put(cx + dx, cy + dy, col);
            }
            c.put(cx + 1, cy + 1, hi);
        }
    }
}

/// Which steps a bubble moves on (see `lag`): a random half of them each way.
fn bubble_key(b: &Bubble) -> u64 {
    u64::from(b.phase >= std::f64::consts::PI)
}

/// Bubbles: 1 cell, 2 x 2 with a highlight, or a 4 x 4 ring with a highlight, in the water colour
/// of their row mixed with white. They wobble sideways by their phase, and are drawn as `lag` says at `step`.
pub(super) fn bubbles(c: &mut Canvas, e: &Env, bubbles: &[Bubble], step: u64) {
    let f = e.f;
    for b in bubbles {
        if !e.sees(b.pos.x, 8.0 * PX) {
            continue;
        }
        let lag = lag(step, bubble_key(b));
        let time = step.saturating_sub(lag) as f64 * DT;
        let y = b.pos.y + (RISE_BASE + RISE_PER_SIZE * f64::from(b.size)) * (lag as f64 * DT);
        let cx = round_half_up(f.u(b.pos.x) + (time * 3.0 + b.phase).sin() * 2.0).clamp(-1.0e6, 1.0e6) as i32;
        let cy = round_half_up((y - f.oy) / f.ky).clamp(-1.0e6, 1.0e6) as i32;
        if cy < -4 || cy > c.h + 4 {
            continue;
        }
        bubble_cells(c, e, cx, cy, b.size);
    }
}

/// A shoal of far fish: a loose cluster that drifts over the tank and wraps round.
#[derive(Clone, Debug)]
pub struct Shoal {
    /// Where the cluster's left edge is at time 0, mm; `dir` is its way, 1 or -1.
    x0: f64,
    dir: f64,
    speed: f64,
    y: f64,
    /// Each fish: offset in x and y, mm, and the phase of its bob.
    fish: Vec<(f64, f64, f64)>,
}

/// The shoals of a scene, from its seed alone: two per 800 mm of tank width (at least one), at
/// mid-water depths of the shallowest non-deep zone so they are always above the sea floor.
pub fn shoals(terrain: &Terrain, scene_seed: u64) -> Vec<Shoal> {
    let width = terrain.x_max - terrain.x_min;
    let zones = terrain.zones();
    let shallow = zones.iter().filter(|z| !z.deep).map(|z| z.depth).fold(f64::INFINITY, f64::min);
    let any = zones.iter().map(|z| z.depth).fold(f64::INFINITY, f64::min);
    let depth = if shallow.is_finite() { shallow } else { any };
    if !(width > 0.0 && width.is_finite() && depth.is_finite() && depth > 0.0) {
        return Vec::new();
    }
    let n = ((width / SHOAL_EVERY_MM).round().max(1.0) as usize).min(MAX_SHOALS);
    let mut rng = Rng::new(mix_seed(scene_seed, FAR_LANE));
    (0..n)
        .map(|i| {
            let spread_y = SHOAL_H.min(depth * 0.25);
            let count = SHOAL_SIZE.0 + rng.next_u64() % (SHOAL_SIZE.1 - SHOAL_SIZE.0 + 1);
            Shoal {
                x0: terrain.x_min + rng.range(0.0, width),
                dir: if i % 2 == 0 { 1.0 } else { -1.0 },
                speed: FAR_SPEED * rng.range(0.85, 1.15),
                y: terrain.surface + depth * rng.range(FAR_DEPTH.0, FAR_DEPTH.1),
                fish: (0..count).map(|_| (rng.range(0.0, SHOAL_W), rng.range(0.0, spread_y), rng.range(0.0, std::f64::consts::TAU))).collect(),
            }
        })
        .collect()
}

/// Far fish: tiny silhouettes in 0.6 of the water colour that pass behind everything near.
pub(super) fn far_fish(c: &mut Canvas, e: &Env, shoals: &[Shoal]) {
    const BODY: [(i32, i32); 9] = [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (2, -1), (3, -1), (-1, -1), (-1, 1)];
    let (t, lo) = (e.t, e.terrain.x_min - WRAP_MARGIN);
    let span = e.terrain.x_max - e.terrain.x_min + 2.0 * WRAP_MARGIN;
    for s in shoals {
        for &(dx, dy, ph) in &s.fish {
            let x = lo + (s.x0 + dx + s.dir * s.speed * t - lo).rem_euclid(span);
            if !e.sees(x, 6.0 * PX) {
                continue;
            }
            let y = s.y + dy + (t * 0.5 + ph).sin() * 3.0 * PX;
            let cy = ((y - e.f.oy) / e.f.ky).floor().clamp(-1.0e6, 1.0e6) as i32;
            if cy < -1 || cy > c.h {
                continue;
            }
            let col = mul(e.light.water(e.f.t(e.f.row_y(cy))), 0.6);
            let cx = e.col_round(x);
            for (ox, oy) in BODY {
                let ox = if s.dir > 0.0 { ox } else { 4 - ox };
                c.put_far(cx + ox, cy + oy, col);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::plants::tests::{drawn, vp_of, with_env, world_of};
    use super::*;
    use crate::sim::Sim;

    fn bbox(cells: &[(i32, i32)]) -> (i32, i32) {
        let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap());
        let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
        (x1 - x0 + 1, y1 - y0 + 1)
    }

    #[test]
    fn bubbles_are_one_two_by_two_and_four_by_four_cells() {
        let world = world_of("docked");
        let sim = Sim::new(world.clone(), 3, 0);
        let vp = vp_of(&world, 0);
        let (x, y) = (vp.screen.visible.x + 100.0, vp.screen.visible.y + 100.0);
        for (size, dims, cells) in [(1u8, (1, 1), 1), (2, (2, 2), 4), (3, (4, 4), 9)] {
            let b = Bubble { pos: crate::geom::V2::new(x, y), size, phase: 0.0 };
            with_env(&sim.state, &vp, |c, e| {
                bubbles(c, e, &[b], 0);
                let d = drawn(c);
                assert_eq!((bbox(&d), d.len()), (dims, cells), "size {size}");
            });
        }
    }

    /// Cells of `b` alone at the sim's step.
    fn bubble_at(sim: &Sim, vp: &crate::render::Viewport, b: &Bubble) -> Vec<(i32, i32)> {
        with_env(&sim.state, vp, |c, e| {
            bubbles(c, e, std::slice::from_ref(b), sim.state.local_step);
            drawn(c)
        })
    }

    /// Moved by the sim, two bubbles of different keys take turns: neither changes on a step it lags on.
    #[test]
    fn bubbles_move_every_other_step_and_take_turns() {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let v = vp.screen.visible;
        for size in 1..=3 {
            let mut sim = Sim::new(world.clone(), 3, 0);
            // No vents: only these two bubbles.
            sim.state.scene = std::sync::Arc::new(Scene::default());
            sim.state.bubbles = [1.0, 4.0].map(|phase| Bubble { pos: crate::geom::V2::new(v.x + 100.0, v.y + 200.0), size, phase }).to_vec();
            let mut before: Vec<_> = sim.state.bubbles.iter().map(|b| bubble_at(&sim, &vp, b)).collect();
            let mut moves = [0; 2];
            for step in 1..=60u64 {
                sim.advance_to(step);
                for (k, b) in sim.state.bubbles.iter().enumerate() {
                    let now = bubble_at(&sim, &vp, b);
                    if now != before[k] {
                        assert_eq!(step % 2, k as u64, "size {size}: bubble {k} changed on step {step}");
                        moves[k] += 1;
                    }
                    before[k] = now;
                }
            }
            assert!(moves.iter().all(|&n| n >= 20), "size {size}: {moves:?} moves in 60 steps");
        }
    }

    #[test]
    fn about_half_the_bubbles_of_a_scene_move_on_each_step() {
        let world = world_of("docked");
        let mut keys = [0usize; 2];
        for seed in 1..=8 {
            for b in &Sim::new(world.clone(), seed, 900).state.bubbles {
                keys[bubble_key(b) as usize] += 1;
            }
        }
        let share = keys[1] as f64 / (keys[0] + keys[1]) as f64;
        assert!((0.4..=0.6).contains(&share), "{keys:?}");
    }

    #[test]
    fn an_eel_shows_its_length_times_out() {
        let world = world_of("docked");
        let sim = Sim::new(world.clone(), 3, 0);
        let eel = |out: f64| Eel { x: sim.state.scene.eels.first().copied().unwrap_or(500.0), base_y: 0.0, height: 20.0 * PX, out, phase: 0.0 };
        let vp = vp_of(&world, 0);
        let vp = if sim.state.scene.eels.first().is_some_and(|&x| vp.screen.visible.contains_x(x)) { vp } else { vp_of(&world, 1) };
        let rows = |out: f64| {
            with_env(&sim.state, &vp, |c, e| {
                eels(c, e, &[eel(out)]);
                let d = drawn(c);
                (d.iter().map(|p| p.1).max().unwrap() - d.iter().map(|p| p.1).min().unwrap() + 1) as f64
            })
        };
        assert_eq!((rows(1.0), rows(0.5), rows(0.12)), (20.0, 10.0, 2.0));
    }

    #[test]
    fn the_crab_stands_on_the_ground_and_only_walks_when_it_moves() {
        let world = world_of("docked");
        let sim = Sim::new(world.clone(), 3, 0);
        let vp = vp_of(&world, 0);
        let x = vp.screen.visible.x + vp.screen.visible.w / 2.0;
        let still = Crab { x, dir: 1.0, walking: false };
        with_env(&sim.state, &vp, |c, e| {
            crab(c, e, &still, &sim.state.scene, 0.0, false);
            let g = e.ground_row(e.col_round(x));
            let low = drawn(c).iter().map(|p| p.1).max().unwrap();
            assert!(low >= g && low <= g + 2, "lowest {low}, ground {g}");
            let a = c.clone();
            let mut c2 = Canvas::new(c.w, c.h);
            crab(&mut c2, e, &still, &sim.state.scene, 0.2, false);
            assert_eq!(drawn(&a), drawn(&c2), "a standing crab must not move its legs");
            let mut c3 = Canvas::new(c.w, c.h);
            crab(&mut c3, e, &Crab { walking: true, ..still.clone() }, &sim.state.scene, 0.0, false);
            let mut c4 = Canvas::new(c.w, c.h);
            crab(&mut c4, e, &Crab { walking: true, ..still.clone() }, &sim.state.scene, 0.13, false);
            assert_ne!(drawn(&c3).iter().map(|&(x, y)| (x, y, c3.get(x, y))).collect::<Vec<_>>(), drawn(&c4).iter().map(|&(x, y)| (x, y, c4.get(x, y))).collect::<Vec<_>>());
        });
    }

    #[test]
    fn the_hat_sits_on_the_crab() {
        let mut checked = 0;
        for name in ["docked", "below-one", "stacked"] {
            let world = world_of(name);
            for seed in 0..50 {
                let state = Sim::new(world.clone(), seed, 0).state;
                let Some(crab_now) = state.crab.clone() else { continue };
                for i in 0..world.screens.len() {
                    let vp = vp_of(&world, i);
                    with_env(&state, &vp, |c, e| {
                        let ax = e.col_round(crab_now.x);
                        if !e.sees(crab_now.x, 9.0 * PX) || e.ground_row(ax) >= c.h || e.ground_row(ax) < 0 {
                            return;
                        }
                        let ay = (e.ground_row(ax) + crab_sink(&state.scene)).min(c.h - 1);
                        let mut bare = Canvas::new(c.w, c.h);
                        crab(&mut bare, e, &crab_now, &state.scene, 0.0, false);
                        crab(c, e, &crab_now, &state.scene, 0.0, true);
                        let diff: Vec<(i32, i32)> = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != bare.get(x, y)).collect();
                        assert!(diff.len() >= 8, "{name}[{i}] seed {seed}: hat drew {} cells", diff.len());
                        for (x, y) in diff {
                            assert!((ax - 4..=ax + 4).contains(&x) && (ay - 11..=ay - 6).contains(&y), "{name}[{i}] seed {seed}: hat cell ({x},{y}), crab foot ({ax},{ay})");
                        }
                        checked += 1;
                    });
                }
            }
        }
        assert!(checked >= 5, "crabs checked: {checked}");
    }

    /// `e.sees()` checks only x, so a screen above the one whose floor the crab walks on must not
    /// pull the crab up to its own bottom row: it draws nothing where its ground is below the canvas.
    #[test]
    fn the_crab_is_drawn_only_on_the_screen_that_reaches_its_ground() {
        let (mut own, mut above) = (0, 0);
        for name in ["docked", "below-one", "stacked"] {
            let world = world_of(name);
            for seed in 0..40 {
                let state = Sim::new(world.clone(), seed, 0).state;
                let Some(crab_now) = state.crab.clone() else { continue };
                for i in 0..world.screens.len() {
                    let vp = vp_of(&world, i);
                    with_env(&state, &vp, |c, e| {
                        if !e.sees(crab_now.x, 9.0 * PX) {
                            return;
                        }
                        let g = e.ground_row(e.col_round(crab_now.x));
                        crab(c, e, &crab_now, &state.scene, 0.0, false);
                        let n = drawn(c).len();
                        if g >= c.h {
                            assert_eq!(n, 0, "{name}[{i}] seed {seed}: ghost crab on a screen whose ground is row {g} of {}", c.h);
                            above += 1;
                        } else if g >= 0 {
                            assert!(n > 0, "{name}[{i}] seed {seed}: crab missing from its own screen");
                            own += 1;
                        }
                    });
                }
            }
        }
        assert!(own >= 10 && above >= 5, "crabs checked: own {own}, above {above}");
    }

    /// The wreck's hull is drawn 11 art rows under the ground line, so a crab in front of it on the
    /// ordinary sand row would hang on its planks: it walks on the foreground sand, its feet at or
    /// below the hull's lowest row where it is, whole on the canvas.
    #[test]
    fn a_crab_in_front_of_the_wreck_walks_below_the_hull() {
        use super::super::backdrop::{build_with, Paint};
        use crate::sim::{PieceKind, Scene};
        let paint = Paint { stars: false, ..Paint::ALL };
        let bare = Paint { props: false, stars: false, ..Paint::ALL };
        let mut checked = 0;
        for name in ["mobile", "wide-only"] {
            let world = world_of(name);
            for seed in 0..60 {
                let state = Sim::new(world.clone(), seed, 0).state;
                let (Some((lo, hi)), Some(wreck)) = (state.scene.crab, state.scene.pieces.iter().find(|p| p.kind == PieceKind::Wreck)) else { continue };
                let (wa, wb) = wreck.span();
                if !(lo < wb && hi > wa) {
                    continue;
                }
                let only_wreck = Scene { pieces: vec![*wreck], ..Scene::default() };
                for i in (0..world.screens.len()).filter(|&i| !world.screens[i].mirror && world.screens[i].visible.contains_x((lo + hi) / 2.0)) {
                    let vp = vp_of(&world, i);
                    let art = super::super::backdrop::art_px(&vp);
                    let light = crate::render::pixel::light::Light::at(12.0);
                    let (with, without) = (build_with(&state.terrain, &only_wreck, state.scene_seed, &vp, art, &light, paint), build_with(&state.terrain, &only_wreck, state.scene_seed, &vp, art, &light, bare));
                    let hull: Vec<(i32, i32)> = (0..with.h).flat_map(|y| (0..with.w).map(move |x| (x, y))).filter(|&(x, y)| with.get(x, y) != without.get(x, y)).collect();
                    for x in [lo + 12.0, (lo + hi) / 2.0, hi - 12.0] {
                        let c = Crab { x, dir: 1.0, walking: false };
                        with_env(&state, &vp, |cv, e| {
                            super::crab(cv, e, &c, &state.scene, 0.0, false);
                            let d = drawn(cv);
                            let (low, top) = (d.iter().map(|p| p.1).max().unwrap(), d.iter().map(|p| p.1).min().unwrap());
                            let col = e.col_round(x);
                            let hull_low = hull.iter().filter(|p| (p.0 - col).abs() <= 8).map(|p| p.1).max();
                            let ctx = format!("{name}[{i}] seed {seed} x {x:.0}: crab rows {top}..{low}, hull lowest {hull_low:?}, canvas {}", cv.h);
                            if let Some(h) = hull_low {
                                assert!(low >= h, "{ctx}: crab hangs on the hull");
                            }
                            assert!(low < cv.h && top >= 0 && low - top == 8, "{ctx}: crab cut by the canvas");
                            checked += 1;
                        });
                    }
                }
            }
        }
        assert!(checked >= 10, "only {checked} crabs in front of a wreck");
    }

    #[test]
    fn far_fish_never_cover_near_cells_and_do_show_where_it_is_open() {
        let world = world_of("docked");
        let sim = Sim::new(world.clone(), 3, 0);
        let shoals = shoals(&sim.state.terrain, sim.state.scene_seed);
        assert!(!shoals.is_empty());
        let vp = vp_of(&world, 0);
        let mut open = 0;
        let mut st = sim.state.clone();
        for step in (0..18_000).step_by(900) {
            st.local_step = step;
            with_env(&st, &vp, |c, e| {
                let mut free = c.clone();
                far_fish(&mut free, e, &shoals);
                open += drawn(&free).len();
                for y in 0..c.h {
                    for x in 0..c.w {
                        if (x / 3 + y / 3) % 2 == 0 {
                            c.put_near(x, y, [1.0, 2.0, 3.0]);
                        }
                    }
                }
                far_fish(c, e, &shoals);
                for y in 0..c.h {
                    for x in 0..c.w {
                        if c.is_near(x, y) {
                            assert_eq!(c.get(x, y), 0x010203, "far fish drew over near cell ({x},{y})");
                        }
                    }
                }
            });
        }
        assert!(open > 100, "far fish never in view: {open}");
    }

    #[test]
    fn shoals_follow_the_tank_width_and_the_seed_and_drift_both_ways() {
        let world = world_of("docked");
        let t = &Sim::new(world.clone(), 3, 0).state.terrain;
        let width = t.x_max - t.x_min;
        let s = shoals(t, 9);
        assert_eq!(s.len(), ((width / 400.0).round() as usize).max(1));
        assert!(s.iter().all(|s| (12..=14).contains(&s.fish.len())));
        assert!(s.iter().any(|s| s.dir > 0.0) && s.iter().any(|s| s.dir < 0.0));
        assert_eq!(format!("{s:?}"), format!("{:?}", shoals(t, 9)));
        assert_ne!(format!("{s:?}"), format!("{:?}", shoals(t, 10)));
        let narrow = crate::sim::testkit::sized_world(300.0, 100.0, 1000);
        assert_eq!(shoals(&Terrain::new(&narrow, 1), 1).len(), 1, "a narrow tank still has a shoal");
    }
}
