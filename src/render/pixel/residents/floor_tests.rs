//! Render tests for the floor walkers: flounder, hermit crab, octopus (phase 03).
use super::hermit::{self, SHELLS, SOFT};
use super::tests::{edited, forced_sim, incremental_equals_full_with};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::light::{hex, pack};
use crate::render::pixel::plants::tests::{drawn as inked, vp_of, with_env, world_of};
use crate::render::pixel::plants::Env;
use crate::sim::residents::acts::{glide_steps, PUFF_STEPS};
use crate::sim::residents::{Hermit, Leg, Move};
use crate::sim::{ResidentKind, State, STEP_HZ};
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

/// Docked seed 10 at step 0 with its hermit's plan and the step it starts to swap shells.
fn hermit_plan(world: &World) -> (State, Hermit, u64) {
    let first = forced_sim(world, SEED, 0, &ALL).state;
    let h = first.scene.residents.hermit.clone().expect("a hermit");
    let swap = h.swap.expect("a swap");
    (first, h, swap)
}

#[test]
fn the_hermit_and_its_shells_stay_on_their_floor() {
    let world = world_of("docked");
    let (_, h, swap) = hermit_plan(&world);
    for step in [3000, swap + 15, swap + 60, swap + 100, swap + 150, swap + 400] {
        let on = forced_sim(&world, SEED, step, &ALL).state;
        let reach = ((h.x1 - h.x0) / 2.0 / 1.35) as i32 + 6;
        let n = only_near(&world, &on, ResidentKind::Hermit, (h.x0 + h.x1) / 2.0, reach, 16);
        assert!(n >= 25, "step {step}: only {n} cells of a hermit and a shell");
    }
}

/// Frames are compared where a range ends: walking either way (both leg frames), out of its shell, just in the new one,
/// walking back past the old one, and after it all.
#[test]
fn incremental_equals_full_on_a_walk_and_through_a_shell_swap() {
    let world = world_of("docked");
    let (_, h, swap) = hermit_plan(&world);
    let mut ranges: Vec<(u64, u64)> = Vec::new();
    for dir in [-1.0, 1.0] {
        let s = (100..swap).find(|&s| (s - 20..s + 20).all(|k| h.at(k).is_some_and(|a| a.walking && a.dir == dir))).expect("a walk");
        ranges.extend([(s - 20, s), (s - 20, s + STEP_HZ / 4)]);
    }
    ranges.extend([60, 95, 150, 190].map(|k| (swap - 10, swap + k)));
    incremental_near(&world, h.spare_x, &ranges);
}

/// How many cells of `on`'s screens show each base tone (`tones[1]`) of shell 0, shell 1 and the soft body within 3
/// columns of `x`, of those that the hermit changes.
fn tones_at(world: &World, on: &State, x: f64) -> [usize; 3] {
    let mut n = [0; 3];
    for (i, cells) in changed(world, on, ResidentKind::Hermit).into_iter().enumerate() {
        let shown = canvas(world, i, on, 12.0);
        with_env(on, &vp_of(world, i), |_, e| {
            let cx = e.col_round(x);
            for (px, py) in cells.into_iter().filter(|c| (c.0 - cx).abs() <= 3) {
                for (n, tones) in n.iter_mut().zip([SHELLS[0], SHELLS[1], SOFT]) {
                    *n += usize::from(shown.get(px, py) == lit(e, py, tones[1]));
                }
            }
        });
    }
    n
}

/// A sprite colour as `put` leaves it on row `y`.
fn lit(e: &Env, y: i32, col: u32) -> u32 {
    pack(e.light.lit(hex(col), e.f.t(e.f.row_y(y)), 0.0))
}

/// The spare lies alone until the swap; then the crab runs over with its soft body out, both shells empty; then it wears
/// the spare and the old shell stays where it left it.
#[test]
fn the_swap_shows_both_shells_and_the_soft_body() {
    let world = world_of("docked");
    let (_, h, swap) = hermit_plan(&world);
    let (spare, _) = h.at(0).and_then(|a| a.lying[0]).expect("a spare shell");
    let look = |step: u64, x: f64| tones_at(&world, &forced_sim(&world, SEED, step, &ALL).state, x);
    let before = swap - 30 * STEP_HZ;
    assert!((h.at(before).expect("a pose").x - h.spare_x).abs() > 12.0, "it is already at the spare shell");
    assert_eq!(look(before, h.spare_x), [0; 3], "an old shell before the swap");
    let [tan, violet, soft] = look(before, spare);
    assert!(tan == 0 && violet >= 10 && soft == 0, "the spare before the swap: {:?}", [tan, violet, soft]);
    // It walks in its tan shell.
    let [tan, violet, soft] = look(before, h.at(before).expect("a pose").x);
    assert!(tan >= 6 && violet == 0 && soft == 0, "worn before the swap: {:?}", [tan, violet, soft]);
    // Halfway across: the soft body between two empty shells.
    let mid = swap + 2 * STEP_HZ;
    let [tan, _, _] = look(mid, h.spare_x);
    let [_, violet, _] = look(mid, spare);
    let [_, _, soft] = look(mid, h.at(mid).expect("a pose").x);
    assert!(tan >= 5 && violet >= 5 && soft >= 8, "halfway: tan {tan}, violet {violet}, soft {soft}");
    // Long after: the tan shell lies there empty, nothing where the spare was, and it walks in the violet one.
    let after = (swap + 6 * STEP_HZ..).find(|&s| h.at(s).is_none_or(|a| (a.x - h.spare_x).abs() > 20.0)).expect("it walks off");
    let [tan, violet, soft] = look(after, h.spare_x);
    assert!(tan >= 10 && violet == 0 && soft == 0, "the old shell after the swap: {:?}", [tan, violet, soft]);
    assert_eq!(look(after, spare), [0; 3], "the spare is still there after the swap");
    let [tan, violet, soft] = look(after, h.at(after).expect("a pose").x);
    assert!(tan == 0 && violet >= 6 && soft == 0, "worn after the swap: {:?}", [tan, violet, soft]);
}

/// What one of the hermit's draw calls leaves on a blank canvas of the screen that holds it, as (x, y, colour).
fn hermit_ink(world: &World, on: &State, draw: fn(&mut Canvas, &Env, &State)) -> Vec<(i32, i32, u32)> {
    let each = (0..world.screens.len()).map(|i| {
        with_env(on, &vp_of(world, i), |c, e| {
            draw(c, e, on);
            inked(c).into_iter().map(|(x, y)| (x, y, c.get(x, y))).collect::<Vec<_>>()
        })
    });
    let mut own: Vec<_> = each.filter(|cells| !cells.is_empty()).collect();
    assert_eq!(own.len(), 1, "step {}: the hermit is on {} screens", on.local_step, own.len());
    own.remove(0)
}

/// It leaves its shell, and finds the new one, just as it wears them: no shell turns round or jumps in the swap,
/// whichever end of the range the spare lies at.
#[test]
fn an_empty_shell_lies_as_the_hermit_wears_it() {
    let world = world_of("docked");
    let (first, h, swap) = hermit_plan(&world);
    for x0 in [h.x0, h.spare_x - (h.x1 - h.spare_x)] {
        let at = |step: u64| {
            let mut on = edited(&first, |s| {
                let r = s.residents.hermit.as_mut().expect("a hermit");
                (r.x0, r.x1) = (x0, x0 + 70.0);
            });
            on.local_step = step;
            on
        };
        let away = at(0).scene.residents.hermit.as_ref().expect("a hermit").away();
        assert_eq!(away, if x0 == h.x0 { 1.0 } else { -1.0 });
        // (worn, lying): the old shell just before and after it slips out, the new one just after and before it slips in.
        for (worn, lying, kind) in [(swap + 29, swap + 30, 0), (swap + 90, swap + 89, 1)] {
            let empty = hermit_ink(&world, &at(lying), hermit::shells);
            let on = at(worn);
            let of_shell: Vec<_> = with_env(&on, &vp_of(&world, screen_of(&world, &on)), |_, e| {
                hermit_ink(&world, &on, hermit::crab).into_iter().filter(|c| SHELLS[kind].iter().any(|&t| c.2 == lit(e, c.1, t))).collect()
            });
            assert!(of_shell.len() >= 20, "shell {kind}: {} cells worn", of_shell.len());
            assert!(of_shell.iter().all(|c| empty.contains(c)), "away {away}: shell {kind} is not where, or as, it is worn");
        }
    }
}

/// The screen whose canvas holds the ground under the hermit.
fn screen_of(world: &World, on: &State) -> usize {
    let x = on.scene.residents.hermit.as_ref().and_then(|h| h.at(on.local_step)).expect("a pose").x;
    (0..world.screens.len()).find(|&i| with_env(on, &vp_of(world, i), |c, e| (0..c.w).contains(&e.col_round(x)) && (0..c.h).contains(&e.ground_row(e.col_round(x))))).expect("a screen")
}

/// `first` with a hermit that only walks from `a` to `b` (mm), at `step`.
fn walking(first: &State, a: f64, b: f64, step: u64) -> State {
    let mut on = edited(first, |s| {
        let h = s.residents.hermit.as_mut().expect("a hermit");
        let at = |x: f64| crate::geom::V2::new(x, h.legs[0].from.y);
        h.legs = vec![Leg::walk(0, at(a), at(b), 3.0), Leg::pause(200, at(b), 10_000)];
        h.swap = None;
    });
    on.local_step = step;
    on
}

/// Walking left it is the right-walking hermit in a mirror, shell behind and claw ahead.
#[test]
fn a_hermit_walking_left_is_drawn_mirrored() {
    let world = world_of("docked");
    let (first, h, _) = hermit_plan(&world);
    let (a, b) = (h.x0 + 10.0, h.x0 + 30.0);
    let (right, left) = (walking(&first, a, b, 100), walking(&first, b, a, 100));
    let cx = with_env(&right, &vp_of(&world, screen_of(&world, &right)), |_, e| e.col_round((a + b) / 2.0));
    let to_right = hermit_ink(&world, &right, hermit::crab);
    assert!(to_right.iter().map(|c| c.0 - cx).max() > to_right.iter().map(|c| cx - c.0).max(), "its claw is not ahead of it");
    let mut mirrored: Vec<_> = to_right.into_iter().map(|c| (2 * cx - c.0, c.1, c.2)).collect();
    let mut to_left = hermit_ink(&world, &left, hermit::crab);
    mirrored.sort_unstable();
    to_left.sort_unstable();
    assert_eq!(to_left, mirrored);
}

/// The legs swap frames every quarter second while it walks and rest while it stands.
#[test]
fn the_hermits_legs_step_only_while_it_walks() {
    let world = world_of("docked");
    let (first, h, _) = hermit_plan(&world);
    let half = STEP_HZ / 4;
    // Its cells from its own column, so that moving along does not count as stepping.
    let pose = |step: u64| {
        let on = walking(&first, h.x0 + 10.0, h.x0 + 30.0, step);
        let x = on.scene.residents.hermit.as_ref().and_then(|h| h.at(step)).expect("a pose").x;
        let (cx, g) = with_env(&on, &vp_of(&world, screen_of(&world, &on)), |_, e| (e.col_round(x), e.ground_row(e.col_round(x))));
        hermit_ink(&world, &on, hermit::crab).into_iter().map(|c| (c.0 - cx, c.1 - g)).collect::<Vec<_>>()
    };
    let start = 10 * half;
    assert_eq!(pose(start), pose(start + half - 1), "a frame lasts {half} steps");
    assert_ne!(pose(start), pose(start + half), "its legs do not step");
    assert_eq!(pose(start), pose(start + 2 * half), "two frames");
    assert_eq!(pose(1000 * half), pose(1001 * half), "it steps on the spot");
}

/// The empty shells lie as they were left, whichever way the crab walks past them afterwards.
#[test]
fn the_empty_shells_do_not_turn_with_the_crab() {
    let world = world_of("docked");
    let (first, h, _) = hermit_plan(&world);
    let (a, b) = (h.x0 + 10.0, h.x0 + 30.0);
    // Long after a swap, on the way there and on the way back.
    let at = |step: u64| {
        let mut on = edited(&first, |s| {
            let r = s.residents.hermit.as_mut().expect("a hermit");
            let p = |x: f64| crate::geom::V2::new(x, r.legs[0].from.y);
            let there = Leg::walk(0, p(a), p(b), 3.0);
            r.legs = vec![there, Leg::walk(there.end_step, p(b), p(a), 3.0)];
            r.swap = Some(0);
        });
        on.local_step = step;
        on
    };
    let plan = at(0).scene.residents.hermit.clone().expect("a hermit");
    let (right, left) = (plan.legs[0].end_step - 1, plan.legs[1].end_step - 1);
    for (step, dir) in [(right, 1.0), (left, -1.0)] {
        let p = plan.at(step).expect("a pose");
        assert!(p.walking && p.dir == dir && p.wears == Some(1), "step {step}: {p:?}");
    }
    assert_eq!(hermit_ink(&world, &at(right), hermit::shells), hermit_ink(&world, &at(left), hermit::shells));
}

/// A shell stands one row into the sand, lying empty or worn.
#[test]
fn a_shell_sinks_one_row_into_the_sand() {
    let world = world_of("docked");
    let (first, h, _) = hermit_plan(&world);
    let pose = h.at(0).expect("a pose");
    let (spare, _) = pose.lying[0].expect("a spare shell");
    for (x, kind, draw) in [(spare, 1, hermit::shells as fn(&mut Canvas, &Env, &State)), (pose.x, 0, hermit::crab)] {
        let ink = hermit_ink(&world, &first, draw);
        let i = (0..world.screens.len()).find(|&i| with_env(&first, &vp_of(&world, i), |c, e| (0..c.w).contains(&e.col_round(x)) && (0..c.h).contains(&e.ground_row(e.col_round(x))))).expect("a screen");
        with_env(&first, &vp_of(&world, i), |c, e| {
            let g = e.ground_row(e.col_round(x));
            assert!(g + 1 < c.h, "no row under the ground at x {x}");
            let lowest = ink.iter().filter(|p| SHELLS[kind].iter().any(|&t| p.2 == lit(e, p.1, t))).map(|p| p.1).max();
            assert_eq!(lowest, Some(g + 1), "shell {kind} at x {x}");
        });
    }
}
