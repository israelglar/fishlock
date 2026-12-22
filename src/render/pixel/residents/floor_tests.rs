//! Render tests for the floor walkers: flounder, hermit crab, octopus (phase 03).
use super::tests::{edited, forced_sim, incremental_equals_full_with};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::sim::residents::acts::{glide_steps, PUFF_STEPS};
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
    incremental_near(&world, f.spots[0], &[(s - 3, s + 130)]);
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
