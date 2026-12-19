//! Render tests for the chest lid and the bubble ring (phase 02).
use super::lid::{bubble_secs, open};
use super::tests::incremental_equals_full_with;
use crate::calendar::{LocalClock, Window};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::render::pixel::props::anchor;
use crate::sim::{Picks, ResidentKind, Scene, Sim, State, SEGMENT_STEPS};
use crate::world::World;
use std::sync::Arc;

/// Docked seed 1 holds both when they are forced (`fishlock residents --fixture docked --seed 1 --resident lid
/// --resident ring`): lid piece 2, burps from 383.6 s; ring vent 1, rings from 492.5 s.
const SEED: u64 = 1;

fn forced(world: &World, seed: u64, step: u64) -> Sim {
    let picks = Picks { force: vec![ResidentKind::Lid, ResidentKind::Ring], ..Picks::default() };
    Sim::with_residents(world.clone(), seed, step, LocalClock::none(), picks)
}

/// `state` with its scene edited.
fn edited(state: &State, edit: impl FnOnce(&mut Scene)) -> State {
    let mut s = state.clone();
    let mut scene = (*s.scene).clone();
    edit(&mut scene);
    s.scene = Arc::new(scene);
    s
}

#[test]
fn the_lid_opens_one_then_two_rows_and_shuts_after_1_8_s() {
    let b = [Window { start_step: 1000, end_step: 1390 }];
    let at = |s| open(&b, s);
    let steps = [999, 1000, 1008, 1009, 1044, 1045, 1053, 1054, 1389, 1390];
    assert_eq!(steps.map(at), [0, 1, 1, 2, 2, 1, 1, 0, 0, 0]);
    assert_eq!(bubble_secs(&b, 1023), None);
    assert_eq!(bubble_secs(&b, 1024), Some(0.0));
    assert!(bubble_secs(&b, 1389).is_some_and(|t| (t - 365.0 / 30.0).abs() < 1e-9));
    assert_eq!(bubble_secs(&b, 1390), None);
}

/// Seeds 1-8 forced: 5, 30, 90 and 300 steps into the first burp the lid (and later its bubble) changes cells only
/// over the chest and above it, and only on a screen whose canvas holds the chest's ground row; before and after the
/// window nothing changes. On docked every chest of seeds 1-8 is on the laptop, and the external above it `sees` the
/// chest's x: at 300 steps (10 s) an unguarded bubble would have risen onto it (measured by the plan review).
#[test]
fn the_lid_and_its_bubble_draw_only_over_the_chest_on_its_own_screen() {
    let world = world_of("docked");
    let (mut opened, mut bubbles) = (0, 0);
    for seed in 1..=8u64 {
        let first = forced(&world, seed, 0).state;
        let Some(lid) = first.scene.residents.lid.clone() else { continue };
        let p = first.scene.pieces[lid.piece];
        let b = lid.burps[0];
        for step in [b.start_step - 1, b.start_step + 5, b.start_step + 30, b.start_step + 90, b.start_step + 300, b.end_step] {
            let on = forced(&world, seed, step).state;
            let off = edited(&on, |s| s.residents.lid = None);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let (ax, ay, h, sees) = with_env(&on, &vp, |c, e| {
                    let (ax, ay) = anchor(e.f, e.terrain, &p);
                    (ax, ay, c.h, e.sees(p.x, 0.0))
                });
                let diff = differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &off, 12.0));
                let k = step as i64 - b.start_step as i64;
                if !(0..h).contains(&ay) || k < 0 || step >= b.end_step {
                    assert!(diff.is_empty(), "seed {seed} screen {i} k {k}: {} cells changed", diff.len());
                    continue;
                }
                // The lid is 22 cells wide round the anchor; the bubble rises over the crack's middle, a cell either way.
                for &(x, y) in &diff {
                    assert!((x - ax).abs() <= 16 && y <= ay + 1, "seed {seed} screen {i} k {k}: ({x},{y}) away from the chest at ({ax},{ay})");
                }
                if sees && k < 54 {
                    assert!(diff.len() >= 10, "seed {seed} screen {i} k {k}: only {} cells changed", diff.len());
                    opened += 1;
                }
                if k == 90 {
                    assert!(diff.iter().all(|&(_, y)| y < ay - 20), "seed {seed} screen {i}: the lid is shut at 3 s, only the bubble may show");
                    bubbles += usize::from(!diff.is_empty());
                }
            }
        }
    }
    assert!(opened >= 8 && bubbles >= 3, "lid open on {opened} screen-steps, bubble seen {bubbles} times");
}

#[test]
fn eleven_eleven_wins_on_the_chest() {
    let world = world_of("docked");
    let first = forced(&world, SEED, 0).state;
    let b = first.scene.residents.lid.as_ref().expect("a lid").burps[0];
    let on = forced(&world, SEED, b.start_step + 30).state;
    let whole = vec![Window { start_step: 0, end_step: SEGMENT_STEPS }];
    let (mut plain, mut minute) = (0, 0);
    for i in 0..world.screens.len() {
        let no_lid = edited(&on, |s| s.residents.lid = None);
        plain += differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &no_lid, 12.0)).len();
        let e_on = edited(&on, |s| s.events.elevens = whole.clone());
        let e_off = edited(&no_lid, |s| s.events.elevens = whole.clone());
        minute += differing(&canvas(&world, i, &e_on, 12.0), &canvas(&world, i, &e_off, 12.0)).len();
    }
    assert!(plain > 0, "the burp draws without 11:11");
    assert_eq!(minute, 0, "the burp draws during 11:11");
}

#[test]
fn incremental_equals_full_through_a_burp() {
    let world = world_of("docked");
    let start = |s| forced(&world, SEED, s);
    let first = start(0).state;
    let lid = first.scene.residents.lid.clone().expect("a lid");
    let (b, p) = (lid.burps[0], first.scene.pieces[lid.piece]);
    // The lid's four changes and the bubble leaving; the bubble near the window's end and the end itself.
    let ranges = [(b.start_step - 3, b.start_step + 60), (b.end_step - 30, b.end_step + 3)];
    let n = incremental_equals_full_with(&world, 12.0, &ranges, |e| e.sees(p.x, p.footprint().0 / 2.0 + 10.0), &start);
    assert!(n >= ranges.len(), "no screen shows the chest");
}
