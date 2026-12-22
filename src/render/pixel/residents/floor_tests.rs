//! Render tests for the floor walkers: flounder, hermit crab, octopus (phase 03).
use super::tests::{edited, forced_sim, incremental_equals_full_with};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::sim::residents::acts::{glide_steps, PUFF_STEPS};
use crate::sim::residents::Move;
use crate::sim::{ResidentKind, State};
use crate::world::World;

/// Docked seed 10 holds all three when forced (`fishlock residents --fixture docked --seed 10 --resident flounder
/// --resident hermit --resident octopus`): the octopus in the chest, with a crawl, and a hermit that swaps.
const SEED: u64 = 10;
const ALL: [ResidentKind; 3] = [ResidentKind::Flounder, ResidentKind::Octopus, ResidentKind::Hermit];

/// Cells that change on each screen when `kind` is taken out of `on`.
fn changed(world: &World, on: &State, kind: ResidentKind) -> Vec<Vec<(i32, i32)>> {
    let off = edited(on, |s| match kind {
        ResidentKind::Flounder => s.residents.flounder = None,
        ResidentKind::Hermit => s.residents.hermit = None,
        _ => s.residents.octopus = None,
    });
    (0..world.screens.len()).map(|i| differing(&canvas(world, i, on, 12.0), &canvas(world, i, &off, 12.0))).collect()
}

/// Every changed cell lies within `reach` columns of `x` (mm), from `up` rows over the ground to 3 under it, on the one
/// screen whose canvas holds the ground row there. Returns how many cells changed on that screen.
fn only_near(world: &World, on: &State, kind: ResidentKind, x: f64, reach: i32, up: i32) -> usize {
    let mut own = 0;
    for (i, diff) in changed(world, on, kind).into_iter().enumerate() {
        let (cx, g, h, w) = with_env(on, &vp_of(world, i), |c, e| (e.col_round(x), e.ground_row(e.col_round(x)), c.h, c.w));
        if !(0..h).contains(&g) || !(0..w).contains(&cx) {
            assert!(diff.is_empty(), "{kind:?} screen {i} step {}: {} cells of a ghost", on.local_step, diff.len());
            continue;
        }
        for &(px, py) in &diff {
            assert!((px - cx).abs() <= reach && (g - up..=g + 3).contains(&py), "{kind:?} screen {i} step {}: ({px},{py}) away from ({cx},{g})", on.local_step);
        }
        own += diff.len();
    }
    own
}

/// Incremental frames equal full redraws through `ranges` on every screen that sees `x`.
fn incremental_near(world: &World, x: f64, ranges: &[(u64, u64)]) {
    let n = incremental_equals_full_with(world, 12.0, ranges, |e| e.sees(x, 10.0), &|s| forced_sim(world, SEED, s, &ALL));
    assert!(n >= ranges.len(), "no screen shows x {x}");
}

#[test]
fn the_flounder_shows_only_eyes_until_it_glides() {
    let world = world_of("docked");
    let first = forced_sim(&world, SEED, 0, &ALL).state;
    let f = first.scene.residents.flounder.clone().expect("a flounder");
    let m = f.moves[0];
    let (mut buried, mut glide) = (0, 0);
    for step in [m.start_step - 1, m.start_step + 30, m.start_step + 45, m.start_step + 300] {
        let on = forced_sim(&world, SEED, step, &ALL).state;
        let p = f.at(step).unwrap();
        if p.gliding {
            // 45 steps in, the first puff has settled and the second has not burst: only the body, up to 18 mm high.
            let n = if step == m.start_step + 45 { only_near(&world, &on, ResidentKind::Flounder, p.x, 13, 20) } else { changed(&world, &on, ResidentKind::Flounder).iter().map(Vec::len).sum() };
            assert!(n >= 40, "step {step}: {n} cells of a gliding flounder");
            glide += 1;
        } else {
            let n = only_near(&world, &on, ResidentKind::Flounder, p.x, 5, 2);
            assert!((1..=16).contains(&n), "step {step}: {n} cells show of a buried flounder");
            buried += 1;
        }
    }
    assert_eq!((buried, glide), (2, 2));
}

#[test]
fn incremental_equals_full_through_a_glide() {
    let world = world_of("docked");
    let f = forced_sim(&world, SEED, 0, &ALL).state.scene.residents.flounder.clone().expect("a flounder");
    let s = f.moves[0].start_step;
    let n = glide_steps(f.spots[f.moves[0].to as usize] - f.spots[f.moves[0].from as usize]);
    // Frames are compared where a range ends: in the first puff, mid-glide, in the second puff, and after it all.
    incremental_near(&world, f.spots[0], &[(s - 3, s + 20), (s - 3, s + n / 2), (s - 3, s + n + 20), (s - 3, s + n + 2 * PUFF_STEPS)]);
}

/// `on` with the flounder's plan replaced: these spots, and one glide from the first to the second at `start`, if any.
fn replanned(on: &State, spots: [f64; 2], start: Option<u64>) -> State {
    edited(on, |s| {
        let f = s.residents.flounder.as_mut().expect("a flounder");
        f.spots = spots.to_vec();
        f.moves = start.map(|start_step| Move { start_step, from: 0, to: 1 }).into_iter().collect();
    })
}

/// The screen that shows the flounder's changed cells, with those cells.
fn drawn(world: &World, on: &State) -> (usize, Vec<(i32, i32)>) {
    let mut own: Vec<_> = changed(world, on, ResidentKind::Flounder).into_iter().enumerate().filter(|d| !d.1.is_empty()).collect();
    assert_eq!(own.len(), 1, "step {}: the flounder is on {} screens", on.local_step, own.len());
    own.remove(0)
}

/// Sand flies where it lifts off and where it settles: cells well outside the body's (or the eyes') columns.
#[test]
fn a_puff_of_sand_bursts_at_lift_off_and_at_landing() {
    let world = world_of("docked");
    let f = forced_sim(&world, SEED, 0, &ALL).state.scene.residents.flounder.clone().expect("a flounder");
    let m = f.moves[0];
    let n = glide_steps(f.spots[usize::from(m.to)] - f.spots[usize::from(m.from)]);
    // The body reaches from 13 columns behind its spot to 8 ahead; the buried eyes only 5 ahead.
    for (step, behind, ahead) in [(m.start_step + 12, 13, 8), (m.start_step + n + 12, 0, 5)] {
        let on = forced_sim(&world, SEED, step, &ALL).state;
        let p = f.at(step).expect("a pose");
        let (i, cells) = drawn(&world, &on);
        let cx = with_env(&on, &vp_of(&world, i), |_, e| e.col_round(p.x));
        let outside = cells.iter().map(|c| (c.0 - cx) * p.dir as i32).filter(|&dx| dx < -behind || dx > ahead).count();
        assert!(outside >= 5, "step {step}: {outside} grains of sand beside the flounder");
    }
}

/// On a slope each eye stands on the higher ground of its own two columns: its top is one row over that.
#[test]
fn each_buried_eye_sits_on_its_own_ground_on_a_slope() {
    let world = world_of("docked");
    let first = forced_sim(&world, SEED, 0, &ALL).state;
    let f = first.scene.residents.flounder.clone().expect("a flounder");
    let vp = (0..world.screens.len()).map(|i| vp_of(&world, i)).find(|vp| with_env(&first, vp, |_, e| e.sees(f.spots[0], 0.0))).expect("a screen");
    // The eyes' columns, ahead of the spot (it faces right).
    const EYES: [[i32; 2]; 2] = [[1, 2], [4, 5]];
    // The nearest column to a spot of its own where neither eye's ground row is the spot's, nor the other eye's.
    let (x, cx, feet) = with_env(&first, &vp, |_, e| {
        let near = f.spots.iter().flat_map(|&s| (0..80).map(move |d| s + f64::from(if d % 2 == 0 { d / 2 } else { -d / 2 })));
        near.map(|x| {
            let cx = e.col_round(x);
            (x, cx, EYES.map(|eye| eye.map(|dx| e.ground_row(cx + dx)).into_iter().min().unwrap_or(0)))
        })
        .find(|&(_, cx, feet)| feet[0] != feet[1] && feet.iter().all(|&g| g != e.ground_row(cx)))
        .expect("a slope by a spot")
    });
    let on = replanned(&first, [x, x], None);
    let (_, cells) = drawn(&world, &on);
    for (eye, foot) in EYES.into_iter().zip(feet) {
        let top = cells.iter().filter(|c| eye.contains(&(c.0 - cx))).map(|c| c.1).min();
        assert_eq!(top, Some(foot - 1), "eye at columns {eye:?} of x {x}: {cells:?}");
    }
}

/// It comes up out of the sand and goes back into it: low at both ends of the glide, and nothing of it under the ground.
#[test]
fn the_body_rises_out_of_the_sand_and_sinks_back_into_it() {
    let world = world_of("docked");
    let f = forced_sim(&world, SEED, 0, &ALL).state.scene.residents.flounder.clone().expect("a flounder");
    let m = f.moves[0];
    let n = glide_steps(f.spots[usize::from(m.to)] - f.spots[usize::from(m.from)]);
    // The first and last steps of the glide, where it is deepest, and a few on each side of them.
    for k in [0, 1, 2, 3, n - 4, n - 3, n - 2, n - 1] {
        let on = forced_sim(&world, SEED, m.start_step + k, &ALL).state;
        let p = f.at(m.start_step + k).expect("a pose");
        let (i, cells) = drawn(&world, &on);
        with_env(&on, &vp_of(&world, i), |_, e| {
            let g = e.ground_row(e.col_round(p.x));
            // The second row of its eyes, the lowest that the ground does not clip.
            let eyes = g - (p.up / e.f.ky).round() as i32;
            let under: Vec<_> = cells.iter().filter(|c| c.1 > e.ground_row(c.0) && c.1 > eyes).collect();
            assert!(under.is_empty(), "glide step {k}: {under:?} under the ground");
            // Whole, its eyes would stand 8 rows up; the sand of the puff flies no higher than 6 as it bursts.
            if k == 0 || k == n - 1 {
                let top = cells.iter().map(|c| c.1).min().unwrap_or(g);
                assert!(g - top <= 6, "glide step {k}: {} rows out of the sand", g - top);
            }
        });
    }
}

/// Going left it is the right-going flounder in a mirror: halfway, both are over the same column at the same height.
#[test]
fn a_glide_to_the_left_is_drawn_mirrored() {
    let world = world_of("docked");
    let first = forced_sim(&world, SEED, 0, &ALL).state;
    let f = first.scene.residents.flounder.clone().expect("a flounder");
    let (a, b) = (f.spots[0].min(f.spots[1]), f.spots[0].max(f.spots[1]));
    let (start, n) = (f.moves[0].start_step, glide_steps(b - a));
    assert!(n % 2 == 0 && n / 2 >= PUFF_STEPS, "{n} steps: no halfway frame without the puff");
    let on = forced_sim(&world, SEED, start + n / 2, &ALL).state;
    let (right, left) = (replanned(&on, [a, b], Some(start)), replanned(&on, [b, a], Some(start)));
    let (i, to_right) = drawn(&world, &right);
    let (j, mut to_left) = drawn(&world, &left);
    let cx = with_env(&on, &vp_of(&world, i), |_, e| e.col_round((a + b) / 2.0));
    let mut mirrored: Vec<_> = to_right.iter().map(|c| (2 * cx - c.0, c.1)).collect();
    mirrored.sort_unstable();
    to_left.sort_unstable();
    assert_eq!((j, to_left), (i, mirrored));
}

/// While it glides no eyes stay in the sand: not at the spot it left, and not on the floor under it.
#[test]
fn the_buried_eyes_leave_the_sand_with_the_flounder() {
    let world = world_of("docked");
    let first = forced_sim(&world, SEED, 0, &ALL).state;
    let f = first.scene.residents.flounder.clone().expect("a flounder");
    let start = f.moves[0].start_step;
    let eyes = changed(&world, &forced_sim(&world, SEED, start - 1, &ALL).state, ResidentKind::Flounder);
    assert!(eyes.iter().any(|d| !d.is_empty()), "no eyes before the glide");
    // The first puff has settled, the middle of the arc, the last step before it lands.
    let n = glide_steps(f.spots[1] - f.spots[0]);
    for step in [start + PUFF_STEPS, start + n / 2, start + n - 1] {
        let on = forced_sim(&world, SEED, step, &ALL).state;
        let p = f.at(step).expect("a pose");
        assert!(p.gliding && (p.x - f.spots[0]).abs() > 25.0, "step {step}: not away from the spot");
        for (i, now) in changed(&world, &on, ResidentKind::Flounder).iter().enumerate() {
            let left: Vec<_> = now.iter().filter(|c| eyes[i].contains(c)).collect();
            assert!(left.is_empty(), "screen {i} step {step}: {left:?} of the buried eyes stayed at the old spot");
            if p.up > 10.0 {
                let floor: Vec<_> = with_env(&on, &vp_of(&world, i), |_, e| now.iter().filter(|c| c.1 > e.ground_row(c.0) - 3).collect());
                assert!(floor.is_empty(), "screen {i} step {step}: {floor:?} on the sand under a flounder {:.0} mm up", p.up);
            }
        }
    }
}
