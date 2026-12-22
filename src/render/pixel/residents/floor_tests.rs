//! Render tests for the floor walkers: flounder, hermit crab, octopus (phase 03).
use super::hermit::{self, SHELLS, SOFT};
use super::octopus::{self, gaze, tones, ARM_TIP, HOLE_HEAD, OWN};
use super::tests::{edited, forced_sim, incremental_equals_full_with};
use crate::calendar::Window;
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::ground::{ROCK, SAND};
use crate::render::pixel::light::{hex, pack};
use crate::render::pixel::plants::tests::{drawn as inked, vp_of, with_env, world_of};
use crate::render::pixel::plants::Env;
use crate::render::pixel::props::{anchor, chest, place, wreck};
use crate::sim::residents::acts::{glide_steps, Coat, PUFF_STEPS};
use crate::sim::residents::{den_point, Den, Hermit, Leg, Move, Octopus};
use crate::sim::{ResidentKind, State, SEGMENT_STEPS, STEP_HZ};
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
fn incremental_near(world: &World, seed: u64, x: f64, ranges: &[(u64, u64)]) {
    let n = incremental_equals_full_with(world, 12.0, ranges, |e| e.sees(x, 10.0), &|s| forced_sim(world, seed, s, &ALL));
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
    incremental_near(&world, SEED, f.spots[0], &[(s - 3, s + 20), (s - 3, s + n / 2), (s - 3, s + n + 20), (s - 3, s + n + 2 * PUFF_STEPS)]);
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
    incremental_near(&world, SEED, h.spare_x, &ranges);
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

/// What one of the walkers' draw calls leaves on a blank canvas of the screen that holds it, as (x, y, colour).
fn ink(world: &World, on: &State, draw: fn(&mut Canvas, &Env, &State)) -> Vec<(i32, i32, u32)> {
    let own = any_ink(world, on, draw);
    assert!(!own.is_empty(), "step {}: drawn on no screen", on.local_step);
    own
}

/// `ink`, or nothing while it is all hidden.
fn any_ink(world: &World, on: &State, draw: fn(&mut Canvas, &Env, &State)) -> Vec<(i32, i32, u32)> {
    let each = (0..world.screens.len()).map(|i| {
        with_env(on, &vp_of(world, i), |c, e| {
            draw(c, e, on);
            inked(c).into_iter().map(|(x, y)| (x, y, c.get(x, y))).collect::<Vec<_>>()
        })
    });
    let mut own: Vec<_> = each.filter(|cells| !cells.is_empty()).collect();
    assert!(own.len() <= 1, "step {}: drawn on {} screens", on.local_step, own.len());
    own.pop().unwrap_or_default()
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
            let empty = ink(&world, &at(lying), hermit::shells);
            let on = at(worn);
            let of_shell: Vec<_> = with_env(&on, &vp_of(&world, screen_of(&world, &on)), |_, e| {
                ink(&world, &on, hermit::crab).into_iter().filter(|c| SHELLS[kind].iter().any(|&t| c.2 == lit(e, c.1, t))).collect()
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
    let to_right = ink(&world, &right, hermit::crab);
    assert!(to_right.iter().map(|c| c.0 - cx).max() > to_right.iter().map(|c| cx - c.0).max(), "its claw is not ahead of it");
    let mut mirrored: Vec<_> = to_right.into_iter().map(|c| (2 * cx - c.0, c.1, c.2)).collect();
    let mut to_left = ink(&world, &left, hermit::crab);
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
        ink(&world, &on, hermit::crab).into_iter().map(|c| (c.0 - cx, c.1 - g)).collect::<Vec<_>>()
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
    assert_eq!(ink(&world, &at(right), hermit::shells), ink(&world, &at(left), hermit::shells));
}

/// A shell stands one row into the sand, lying empty or worn.
#[test]
fn a_shell_sinks_one_row_into_the_sand() {
    let world = world_of("docked");
    let (first, h, _) = hermit_plan(&world);
    let pose = h.at(0).expect("a pose");
    let (spare, _) = pose.lying[0].expect("a spare shell");
    for (x, kind, draw) in [(spare, 1, hermit::shells as fn(&mut Canvas, &Env, &State)), (pose.x, 0, hermit::crab)] {
        let ink = ink(&world, &first, draw);
        let i = (0..world.screens.len()).find(|&i| with_env(&first, &vp_of(&world, i), |c, e| (0..c.w).contains(&e.col_round(x)) && (0..c.h).contains(&e.ground_row(e.col_round(x))))).expect("a screen");
        with_env(&first, &vp_of(&world, i), |c, e| {
            let g = e.ground_row(e.col_round(x));
            assert!(g + 1 < c.h, "no row under the ground at x {x}");
            let lowest = ink.iter().filter(|p| SHELLS[kind].iter().any(|&t| p.2 == lit(e, p.1, t))).map(|p| p.1).max();
            assert_eq!(lowest, Some(g + 1), "shell {kind} at x {x}");
        });
    }
}

/// Docked seed 14: the octopus in the wreck, with a crawl. In seed 10 it lives in the chest.
const WRECK_SEED: u64 = 14;

/// The scene of `seed` with the octopus forced into it, and its plan.
fn octopus_plan(world: &World, seed: u64) -> (State, Octopus) {
    let first = forced_sim(world, seed, 0, &[ResidentKind::Octopus]).state;
    let o = first.scene.residents.octopus.clone().expect("an octopus");
    (first, o)
}

/// The same scene at another step: the octopus's cells come from its plan and the step only.
fn at_step(first: &State, step: u64) -> State {
    let mut on = first.clone();
    on.local_step = step;
    on
}

/// `ink`'s cells of `on`, each of them drawn by the octopus's `peek` in the den piece's own cells (x right, y down of its
/// anchor, flipped back).
fn in_the_den(world: &World, on: &State, i: usize) -> Vec<(i32, i32, u32)> {
    let p = on.scene.pieces[i];
    let cells = ink(world, on, octopus::peek);
    let k = (0..world.screens.len()).find(|&k| with_env(on, &vp_of(world, k), |c, e| e.sees(p.x, 0.0) && (0..c.h).contains(&anchor(e.f, e.terrain, &p).1))).expect("a screen");
    with_env(on, &vp_of(world, k), |_, e| {
        let (ax, ay) = anchor(e.f, e.terrain, &p);
        let x_of = |x: i32| (-60..60).find(|&lx| place(ax, ay, p.flip, (lx, 0)).0 == x).expect("a cell by the piece");
        cells.iter().map(|&(x, y, col)| (x_of(x), y - ay, unlit(e, y, col))).collect()
    })
}

/// Which of the octopus's flat colours is `col` on row `y`; 0 for any other.
fn unlit(e: &Env, y: i32, col: u32) -> u32 {
    let flat = [octopus::EYE, octopus::PUPIL].into_iter().chain(OWN).chain(octopus::DIM);
    flat.into_iter().find(|&f| lit(e, y, f) == col).unwrap_or(0)
}

/// The cells of `ink` in one flat colour, sorted.
fn of(ink: &[(i32, i32, u32)], col: u32) -> Vec<(i32, i32)> {
    let mut v: Vec<_> = ink.iter().filter(|c| c.2 == col).map(|c| (c.0, c.1)).collect();
    v.sort_unstable();
    v
}

/// A step of the peek `w` well inside it when its eyes are open and look `side`.
fn looking(first: &State, w: &Window, side: i32) -> u64 {
    (w.start_step + 60..w.end_step - 60).find(|&s| gaze(w, first.scene_seed, s) == (side, false)).expect("a look")
}

fn den_index(den: Den) -> usize {
    let (Den::Wreck(i) | Den::Chest(i)) = den;
    i
}

#[test]
fn the_octopus_crawls_near_its_plan_and_only_during_its_crawl() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let c = o.crawl.expect("a crawl");
        let (start, end) = (c.legs[0].start_step, c.legs[6].end_step);
        for (step, least, most) in [(start - 1, 0, 0), (start, 0, 11), (start + 60, 25, 99), (c.legs[2].start_step + 30, 25, 99), (c.legs[4].start_step + 30, 10, 99), (end - 1, 0, 11), (end, 0, 0)] {
            let x = c.at(step).map_or(c.exit.x, |a| a.pos.x);
            let n = only_near(&world, &at_step(&first, step), ResidentKind::Octopus, x, 6, 32);
            assert!((least..=most).contains(&n), "seed {seed} step {step}: {n} cells");
        }
    }
}

/// Out of its den, and back into it, its arms come before its head, from under the lid or the hole's upper rim: nothing of
/// it is ever over them.
#[test]
fn it_pours_out_of_its_den_arms_first_from_under_the_lid_or_the_rim() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let (c, p) = (o.crawl.clone().expect("a crawl"), first.scene.pieces[den_index(o.den)]);
        let (start, end) = (c.legs[0].start_step, c.legs[6].end_step);
        let crawl_ink = |step: u64| any_ink(&world, &at_step(&first, step), octopus::crawl);
        let k = (0..world.screens.len()).find(|&k| with_env(&first, &vp_of(&world, k), |cv, e| e.sees(p.x, 0.0) && (0..cv.h).contains(&anchor(e.f, e.terrain, &p).1))).expect("a screen");
        with_env(&first, &vp_of(&world, k), |_, e| {
            let (ax, ay) = anchor(e.f, e.terrain, &p);
            // The cells it must stay under, per column.
            let mut cover: Vec<(i32, i32)> = Vec::new();
            match o.den {
                Den::Chest(_) => chest::lid(0, &mut |x, y, _| cover.push(place(ax, ay, p.flip, (x, y)))),
                Den::Wreck(_) => cover.extend(wreck::hole().iter().map(|&(x, y)| place(ax, ay, p.flip, (x, y - 1))).filter(|r| !wreck::hole().iter().any(|&h| place(ax, ay, p.flip, h) == *r))),
            }
            let eye = |cells: &[(i32, i32, u32)]| cells.iter().any(|&(_, y, col)| unlit(e, y, col) == octopus::EYE);
            let mut sizes = Vec::new();
            for step in (start..start + 150).step_by(6).chain((end - 150..end).step_by(6)) {
                let cells = crawl_ink(step);
                let over: Vec<_> = cells.iter().filter(|c| cover.contains(&(c.0, c.1))).collect();
                assert!(over.is_empty(), "seed {seed} step {step}: {over:?} over the lid or the rim");
                sizes.push(cells.len());
            }
            assert!(!eye(&crawl_ink(start + 6)) && !eye(&crawl_ink(end - 7)), "seed {seed}: its head comes before its arms");
            assert!(eye(&crawl_ink(start + 120)) && eye(&crawl_ink(end - 120)), "seed {seed}: no eyes once it is out");
            assert!(sizes[0] < 12 && sizes[24] >= 60, "seed {seed}: {sizes:?}");
        });
    }
}

/// Two open eyes in the den, 2 x 2 with a dark pupil, over the whole peek and only then.
#[test]
fn the_octopus_peeks_with_two_eyes_from_the_chest_and_from_the_wreck() {
    let world = world_of("docked");
    for (seed, chest) in [(SEED, true), (WRECK_SEED, false)] {
        let (first, o) = octopus_plan(&world, seed);
        assert_eq!(matches!(o.den, Den::Chest(_)), chest);
        let (i, w) = (den_index(o.den), o.peeks[0]);
        let on = at_step(&first, looking(&first, &w, 0));
        let cells = in_the_den(&world, &on, i);
        let (whites, pupils) = (of(&cells, octopus::EYE), of(&cells, octopus::PUPIL));
        assert_eq!((whites.len(), pupils.len()), (6, 2), "seed {seed}: {cells:?}");
        assert_eq!((pupils[1].0 - pupils[0].0, pupils[1].1), (4, pupils[0].1), "seed {seed}");
        assert!(of(&cells, octopus::DIM[1]).len() >= 12, "seed {seed}: no head round the eyes");
        let x = first.scene.pieces[i].x;
        assert!(only_near(&world, &on, ResidentKind::Octopus, x, 18, 40) >= 20);
        for step in [w.start_step - 1, w.end_step] {
            assert_eq!(only_near(&world, &at_step(&first, step), ResidentKind::Octopus, x, 0, 0), 0, "seed {seed}: drawn outside the peek");
        }
    }
}

#[test]
fn eleven_eleven_hides_the_peek_in_the_chest_only() {
    let world = world_of("docked");
    for (seed, chest) in [(SEED, true), (WRECK_SEED, false)] {
        let (first, o) = octopus_plan(&world, seed);
        let on = at_step(&first, looking(&first, &o.peeks[0], 0));
        let minute = edited(&on, |s| s.events.elevens = vec![Window { start_step: 0, end_step: SEGMENT_STEPS }]);
        let n = only_near(&world, &minute, ResidentKind::Octopus, first.scene.pieces[den_index(o.den)].x, 18, 40);
        assert_eq!(n == 0, chest, "seed {seed}: {n} cells during 11:11");
    }
}

/// The head comes up a row every 5 steps and sinks the same way, and the chest's lid starts and ends one row up.
#[test]
fn the_head_rises_into_the_peek_and_sinks_out_of_it() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let (i, w) = (den_index(o.den), o.peeks[0]);
        let top = |step: u64| {
            let cells = in_the_den(&world, &at_step(&first, step), i);
            let head = cells.iter().filter(|c| octopus::DIM.contains(&c.2) || [octopus::EYE, octopus::PUPIL].contains(&c.2));
            head.map(|c| c.1).min().expect("a head")
        };
        let base = top(w.start_step);
        // The chest's raised lid hides the last of its crown.
        let highest = if matches!(o.den, Den::Chest(_)) { 3 } else { 4 };
        for k in 0..30u64 {
            let up = (k / 5).min(highest) as i32;
            assert_eq!((top(w.start_step + k), top(w.end_step - 1 - k)), (base - up, base - up), "seed {seed}, {k} steps from an end");
        }
        if let Den::Chest(_) = o.den {
            let p = first.scene.pieces[i];
            let lid_top = |step: u64| in_the_den(&world, &at_step(&first, step), i).iter().map(|c| c.1).min();
            let mut shut = i32::MAX;
            chest::lid(0, &mut |_, y, _| shut = shut.min(y));
            let raised = [w.start_step, w.start_step + 8, w.start_step + 9, w.end_step - 10, w.end_step - 9, w.end_step - 1].map(|s| lid_top(s).map(|y| shut - y));
            assert_eq!(raised, [1, 1, 2, 2, 1, 1].map(Some), "the lid of {p:?}");
        }
    }
}

#[test]
fn the_gaze_shifts_every_6_to_12_s_with_a_blink() {
    for (start, seed) in [(600u64, 1u64), (5005, 2), (31_337, 3)] {
        let w = Window { start_step: start, end_step: start + 90 * STEP_HZ };
        let look = |s: u64| gaze(&w, seed, s);
        let shifts: Vec<u64> = (start + 1..w.end_step).filter(|&s| look(s).0 != look(s - 1).0).collect();
        assert!((start..w.end_step).all(|s| (0..=1).contains(&look(s).0)));
        assert!(shifts.len() >= 7 && shifts[0] - start >= 6 * STEP_HZ, "{shifts:?}");
        assert!(shifts.windows(2).all(|p| (6 * STEP_HZ..=12 * STEP_HZ).contains(&(p[1] - p[0]))), "{shifts:?}");
        // Shut for the 5 steps up to each shift, open else (the last blink may lead to a shift past the peek's end).
        for s in start..w.end_step - 5 {
            assert_eq!(look(s).1, shifts.iter().any(|&at| s < at && s + 5 >= at), "step {s} of {shifts:?}");
        }
    }
    let w = Window { start_step: 600, end_step: 600 + 90 * STEP_HZ };
    assert!((600..w.end_step).any(|s| gaze(&w, 1, s) != gaze(&w, 2, s)), "two scenes blink together");
}

/// Its head turns a cell with its gaze, and a blink shuts both eyes.
#[test]
fn the_head_follows_the_gaze_and_the_eyes_shut_in_a_blink() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let (i, w) = (den_index(o.den), o.peeks[0]);
        let eyes = |step: u64| of(&in_the_den(&world, &at_step(&first, step), i), octopus::EYE);
        let shifted: Vec<_> = eyes(looking(&first, &w, 0)).into_iter().map(|c| (c.0 + 1, c.1)).collect();
        assert_eq!(eyes(looking(&first, &w, 1)), shifted, "seed {seed}");
        let blink = (w.start_step + 60..w.end_step - 60).find(|&s| gaze(&w, first.scene_seed, s).1).expect("a blink");
        let cells = in_the_den(&world, &at_step(&first, blink), i);
        assert!(of(&cells, octopus::EYE).is_empty() && of(&cells, octopus::PUPIL).is_empty(), "seed {seed}: open eyes in a blink");
        assert!(of(&cells, octopus::DIM[0]).len() >= 8, "seed {seed}: no lids over the eyes");
    }
}

/// The head lies in the hull's hole at either gaze, the arm tip starts in it and hangs over its rim, and the sim's den
/// point (which knows nothing of the drawing) is the hole's middle.
#[test]
fn the_wrecks_den_is_the_hole_the_hull_draws() {
    let hole = wreck::hole();
    assert_eq!(hole.len(), 234);
    for (dx, dy) in (1..=8).flat_map(|dx| (-2..=0).map(move |dy| (dx, dy))) {
        assert!(hole.contains(&(HOLE_HEAD.0 + dx, HOLE_HEAD.1 + dy)), "head cell {dx},{dy} is not in the hole");
    }
    for tip in ARM_TIP {
        assert!(hole.contains(&tip[0].0) && !hole.contains(&tip[6].0), "the arm tip curls over the rim");
    }
    let world = world_of("docked");
    let (first, o) = octopus_plan(&world, WRECK_SEED);
    for side in 0..=1 {
        let on = at_step(&first, looking(&first, &o.peeks[0], side));
        let tip: Vec<_> = of(&in_the_den(&world, &on, den_index(o.den)), OWN[1]);
        let mut want: Vec<_> = ARM_TIP[side as usize].iter().filter(|t| t.1 == OWN[1]).map(|t| t.0).collect();
        want.sort_unstable();
        assert_eq!(tip, want, "the arm tip, looking {side}");
    }
    let (den, p) = (den_point(&first.scene, &first.terrain, o.den).expect("a den"), first.scene.pieces[den_index(o.den)]);
    let k = (0..world.screens.len()).find(|&k| world.screens[k].visible.contains_x(p.x) && world.screens[k].visible.bottom() > den.y).expect("a screen");
    let (dx, dy) = with_env(&first, &vp_of(&world, k), |_, e| {
        let (ax, ay) = anchor(e.f, e.terrain, &p);
        (e.col_round(den.x) - ax, e.f.first_row(den.y) - ay)
    });
    let n = hole.len() as f64;
    let mid = hole.iter().fold((0.0, 0.0), |a, c| (a.0 + f64::from(c.0) / n, a.1 + f64::from(c.1) / n));
    let side = if p.flip { -1.0 } else { 1.0 };
    assert!((f64::from(dx) - side * mid.0).abs() <= 2.0 && (f64::from(dy) - mid.1).abs() <= 2.0, "den ({dx},{dy}), hole {mid:?}");
}

/// What `crawl` draws at `step` as (column from its own, row from the ground, colour).
fn crawler(world: &World, on: &State) -> Vec<(i32, i32, u32)> {
    let p = on.scene.residents.octopus.as_ref().and_then(|o| o.crawl.as_ref()).and_then(|k| k.at(on.local_step)).expect("a pose");
    let k = (0..world.screens.len()).find(|&k| with_env(on, &vp_of(world, k), |c, e| (0..c.w).contains(&e.col_round(p.pos.x)) && (0..c.h).contains(&e.ground_row(e.col_round(p.pos.x))))).expect("a screen");
    let cx = with_env(on, &vp_of(world, k), |_, e| e.col_round(p.pos.x));
    with_env(on, &vp_of(world, k), |_, e| ink(world, on, octopus::crawl).into_iter().map(|c| (c.0 - cx, c.1 - e.ground_row(cx), c.2)).collect())
}

/// Its own colour by the den, the sand's on the sand, the rock's at the rock, and back; a third of the way in between.
#[test]
fn its_coat_turns_to_the_sands_and_the_rocks() {
    let from = |palette: &[u32], coat| tones(coat).iter().all(|&t| palette.iter().any(|&p| hex(p) == t));
    assert!(from(&SAND, Coat::Sand) && from(&ROCK, Coat::Rock) && from(&OWN, Coat::Own), "a coat of other colours");
    let world = world_of("docked");
    let (first, o) = octopus_plan(&world, SEED);
    let c = o.crawl.expect("a crawl");
    let [down, _, over, rest, back, _, up] = c.legs.as_slice() else { panic!("seven legs") };
    let steps = [
        (down.end_step + 1, Coat::Own),
        ((over.start_step + 60).midpoint(over.end_step - 60), Coat::Sand),
        (rest.start_step + 30, Coat::Rock),
        ((back.start_step + 110).midpoint(back.end_step), Coat::Sand),
        (up.start_step, Coat::Own),
    ];
    let body = |step: u64, tones: [crate::render::pixel::light::Rgb; 3]| {
        let on = at_step(&first, step);
        let x = c.at(step).expect("a pose").pos.x;
        let k = (0..world.screens.len()).find(|&k| with_env(&on, &vp_of(&world, k), |cv, e| e.sees(x, 0.0) && (0..cv.h).contains(&e.ground_row(e.col_round(x))))).expect("a screen");
        with_env(&on, &vp_of(&world, k), |_, e| {
            let cells = ink(&world, &on, octopus::crawl);
            tones.map(|t| cells.iter().filter(|c| c.2 == pack(e.light.lit(t, e.f.t(e.f.row_y(c.1)), 0.0))).count())
        })
    };
    for (step, coat) in steps {
        let n = body(step, tones(coat));
        assert!(n[0] >= 4 && n[1] >= 25 && n[2] >= 5, "step {step}: {n:?} cells of {coat:?}");
    }
    let third = [0, 1, 2].map(|i| crate::render::pixel::light::mix(tones(Coat::Own)[i], tones(Coat::Sand)[i], 1.0 / 3.0));
    assert!(body(over.start_step + 5, third)[1] >= 25, "no blend on the way to the sand's colour");
}

/// Its arms wave through four frames of 6 steps while it crawls, its head does not, and at the rock it holds still.
#[test]
fn its_arms_wave_only_while_it_crawls() {
    let world = world_of("docked");
    let (first, o) = octopus_plan(&world, SEED);
    let c = o.crawl.expect("a crawl");
    let pose = |step: u64| crawler(&world, &at_step(&first, step)).into_iter().map(|c| (c.0, c.1)).collect::<Vec<_>>();
    let start = (c.legs[2].start_step + 100).next_multiple_of(24);
    let frames = [0, 6, 12, 18].map(|k| pose(start + k));
    for i in 0..4 {
        assert_eq!(frames[i], pose(start + 6 * i as u64 + 5), "frame {i} lasts 6 steps");
        assert!((0..i).all(|j| frames[i] != frames[j]), "frame {i} repeats");
        let head = |f: &[(i32, i32)]| f.iter().copied().filter(|c| c.1 < -2).collect::<Vec<_>>();
        assert_eq!(head(&frames[i]), head(&frames[0]), "its head moves in frame {i}");
    }
    assert_eq!(frames[0], pose(start + 24), "four frames");
    let rest = c.legs[3].start_step + 60;
    assert!((1..24).all(|k| pose(rest) == pose(rest + k)), "it waves on the spot");
}

/// Crawling left it is the right-crawling octopus in a mirror, its eyes ahead of it; its arms stand one row into the sand.
#[test]
fn an_octopus_crawling_left_is_drawn_mirrored() {
    let world = world_of("docked");
    let (first, o) = octopus_plan(&world, SEED);
    let c = o.crawl.expect("a crawl");
    // The same place, frame and coat both ways: swap the ends of the leg to the rock.
    let leg = c.legs[2];
    let step = leg.start_step.midpoint(leg.end_step);
    let to = |dir: f64| {
        at_step(&edited(&first, |s| {
            let legs = &mut s.residents.octopus.as_mut().and_then(|o| o.crawl.as_mut()).expect("a crawl").legs;
            if (leg.to.x - leg.from.x) * dir < 0.0 {
                (legs[2].from, legs[2].to) = (leg.to, leg.from);
            }
        }), step)
    };
    let (right, mut left) = (crawler(&world, &to(1.0)), crawler(&world, &to(-1.0)));
    let mut mirrored: Vec<_> = right.iter().map(|c| (-c.0, c.1, c.2)).collect();
    mirrored.sort_unstable();
    left.sort_unstable();
    assert_eq!(left, mirrored);
    assert_eq!(right.iter().map(|c| c.1).max(), Some(1), "its arms on the sand");
    // Its mantle leans back: at the top it lies behind its middle.
    let top = right.iter().map(|c| c.1).min().expect("a mantle");
    assert!(right.iter().filter(|c| c.1 == top).all(|c| c.0 < 0), "it leans forward");
}

/// Frames are compared where a range ends: the head half up and up, a blink, after a shift, sinking and gone; coming out
/// of the den, over the sand in either direction, in each blend, at the rock, going back in and gone.
#[test]
fn incremental_equals_full_through_a_peek_and_a_crawl() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let (c, w) = (o.crawl.clone().expect("a crawl"), o.peeks[0]);
        let shift = (w.start_step + 1..).find(|&s| gaze(&w, first.scene_seed, s).0 == 1).expect("a shift");
        let (out, home) = (c.legs[0].start_step, c.legs[6].end_step);
        let den = [(w.start_step - 3, w.start_step + 7), (w.start_step - 3, w.start_step + 40), (shift - 10, shift - 2), (shift - 10, shift + 2), (w.end_step - 30, w.end_step - 8), (w.end_step - 30, w.end_step + 2)];
        incremental_near(&world, seed, c.exit.x, &den);
        incremental_near(&world, seed, c.exit.x, &[(out - 3, out + 20), (out - 3, out + 60), (home - 60, home - 20), (home - 60, home + 3)]);
        let (over, back) = (c.legs[2], c.legs[4]);
        incremental_near(&world, seed, c.target_x, &[(over.start_step - 10, over.start_step + 25), (over.end_step - 60, over.end_step - 45), (over.end_step - 60, over.end_step + 10), (back.start_step - 5, back.start_step + 90)]);
    }
}

/// Under the raised lid the chest is dark down to the gold, so the head looks out of it and not of open water.
#[test]
fn the_chest_is_dark_between_the_gold_and_the_raised_lid() {
    let world = world_of("docked");
    let (first, o) = octopus_plan(&world, SEED);
    let step = looking(&first, &o.peeks[0], 0);
    let cells = in_the_den(&world, &at_step(&first, step), den_index(o.den));
    let mouth = chest::mouth(2);
    assert!(mouth.len() >= 60 && mouth.iter().all(|m| cells.iter().any(|c| (c.0, c.1) == *m)), "{} cells", mouth.len());
    for (x, y) in chest::glint_spots().into_iter().filter(|g| mouth.iter().any(|m| m.0 == g.0)) {
        assert!(!mouth.contains(&(x, y)) && mouth.contains(&(x, y - 1)), "the dark does not end on the gold at ({x},{y})");
    }
    chest::lid(2, &mut |x, y, _| assert!(!mouth.contains(&(x, y)), "dark on the lid at ({x},{y})"));
}

/// In a flipped piece the peek is the same in the piece's own cells: it stays in the hole and in the chest.
#[test]
fn the_peek_turns_with_its_piece() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let i = den_index(o.den);
        let on = at_step(&first, looking(&first, &o.peeks[0], 1));
        let turned = edited(&on, |s| s.pieces[i].flip = !s.pieces[i].flip);
        let look = |s: &State| {
            let mut v = in_the_den(&world, s, i);
            v.sort_unstable();
            v
        };
        assert_eq!(look(&on), look(&turned), "seed {seed}");
        assert_ne!(ink(&world, &on, octopus::peek), ink(&world, &turned, octopus::peek), "seed {seed}: it does not turn");
    }
}

/// On a canvas that ends just above its ground row it draws nothing: no head without its floor on the screen above.
#[test]
fn no_part_of_the_octopus_shows_on_a_screen_that_ends_above_its_floor() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let (first, o) = octopus_plan(&world, seed);
        let (c, p) = (o.crawl.clone().expect("a crawl"), first.scene.pieces[den_index(o.den)]);
        let (peek, crawl) = (looking(&first, &o.peeks[0], 0), c.legs[2].start_step.midpoint(c.legs[2].end_step));
        let x = c.at(crawl).expect("a pose").pos.x;
        let draws = [(peek, p.x, octopus::peek as fn(&mut Canvas, &Env, &State)), (crawl, x, octopus::crawl)];
        for (step, x, draw) in draws {
            let on = at_step(&first, step);
            let k = (0..world.screens.len()).find(|&k| with_env(&on, &vp_of(&world, k), |c, e| (0..c.w).contains(&e.col_round(x)) && (0..c.h).contains(&e.ground_row(e.col_round(x))))).expect("a screen");
            let cells = with_env(&on, &vp_of(&world, k), |full, e| {
                let end = if step == peek { anchor(e.f, e.terrain, &p).1 } else { e.ground_row(e.col_round(x)) };
                [end, end + 1].map(|h| {
                    let mut c = Canvas::new(full.w, h);
                    draw(&mut c, e, &on);
                    inked(&c).len()
                })
            });
            assert!(cells[0] == 0 && cells[1] > 0, "seed {seed} step {step}: {cells:?} cells");
        }
    }
}

#[test]
fn the_octopus_ducks_before_a_diver_opens_the_chest_and_comes_up_after() {
    let w = Window { start_step: 1000, end_step: 1900 };
    let at = |step| super::octopus::from_end(&w, Some((1300, 1480)), step);
    let steps = [1000, 1010, 1290, 1299, 1300, 1480, 1481, 1491, 1899];
    assert_eq!(steps.map(at), [Some(0), Some(10), Some(9), Some(0), None, None, Some(0), Some(10), Some(0)]);
    // Without a diver only its own ends count.
    assert_eq!([1000, 1300, 1899].map(|s| super::octopus::from_end(&w, None, s)), [Some(0), Some(300), Some(0)]);
}
