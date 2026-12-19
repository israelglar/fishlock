//! Render tests for the chest lid and the bubble ring (phase 02).
use super::lid::{bubble_secs, bubble_y, open};
use super::ring::{at, cells, width};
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

#[test]
fn the_ring_widens_from_6_to_10_cells_and_pops_at_the_top_or_the_end() {
    assert_eq!([0.0, 0.33, 0.34, 0.67, 1.0, 2.0].map(width), [6, 6, 8, 10, 10, 10]);
    // 25 mm/s from 500 mm with the pop at 400 mm: 4 s to the top.
    assert_eq!(at(500.0, 400.0, 0.0, 12.0), Some((500.0, 6)));
    assert!(at(500.0, 400.0, 3.9, 12.0).is_some_and(|(y, w)| (y - 402.5).abs() < 1e-9 && w == 10));
    assert_eq!(at(500.0, 400.0, 4.1, 12.0), None);
    // A tall screen: the window's end comes first (12 s, 300 mm), and the widening is spread over that rise.
    assert!(at(1000.0, 100.0, 6.0, 12.0).is_some_and(|(_, w)| w == 8));
    assert_eq!(at(1000.0, 100.0, 12.0, 12.0), None);
}

#[test]
fn the_ring_is_a_flat_oval_outline() {
    for w in [6, 8, 10] {
        let c = cells(w);
        assert_eq!(c.len() as i32, 2 * (w - 2) + 2, "width {w}");
        assert_eq!((c.iter().map(|p| p.0).min(), c.iter().map(|p| p.0).max()), (Some(0), Some(w - 1)));
        assert_eq!((c.iter().map(|p| p.1).min(), c.iter().map(|p| p.1).max()), (Some(0), Some(2)));
        assert!(!c.iter().any(|p| p.1 == 1 && p.0 > 0 && p.0 < w - 1), "width {w}: the middle is open");
        assert!(c.iter().all(|p| (p.1 == 0) == (p.2 < 0.5)), "width {w}: the far arc is the faint one");
    }
}

/// Seeds 1-8 forced: through the first ring it changes cells only in its vent's column, rising, and only on the
/// screen whose canvas holds the vent's ground row; before and after the window nothing changes.
#[test]
fn the_ring_rises_over_its_vent_on_its_own_screen_only() {
    let world = world_of("docked");
    let mut seen = 0;
    for seed in 1..=8u64 {
        let first = forced(&world, seed, 0).state;
        let Some(ring) = first.scene.residents.ring.clone() else { continue };
        let v = first.scene.vents[ring.vent];
        let w = ring.rings[0];
        let mut bottoms = Vec::new();
        for step in [w.start_step - 1, w.start_step, w.start_step + 30, w.start_step + 60, w.start_step + 90, w.start_step + 270, w.end_step] {
            let on = forced(&world, seed, step).state;
            let off = edited(&on, |s| s.residents.ring = None);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let (cx, g, h) = with_env(&on, &vp, |c, e| (e.col_round(v), e.ground_row(e.col_round(v)), c.h));
                let diff = differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &off, 12.0));
                if !(0..h).contains(&g) || !w.contains(step) {
                    assert!(diff.is_empty(), "seed {seed} screen {i} step {step}: {} cells changed", diff.len());
                    continue;
                }
                for &(x, y) in &diff {
                    assert!((x - cx).abs() <= 6 && y <= g, "seed {seed} screen {i}: ({x},{y}) away from the vent at ({cx},{g})");
                }
                if let Some(b) = diff.iter().map(|p| p.1).max() {
                    bottoms.push(b);
                }
            }
        }
        assert!(bottoms.windows(2).all(|p| p[1] < p[0]), "seed {seed}: the ring does not rise: {bottoms:?}");
        seen += usize::from(bottoms.len() >= 3);
    }
    assert!(seen >= 4, "a rising ring in {seen} of 8 seeds");
}

#[test]
fn incremental_equals_full_through_a_ring() {
    let world = world_of("docked");
    let start = |s| forced(&world, SEED, s);
    let first = start(0).state;
    let ring = first.scene.residents.ring.clone().expect("a ring");
    let (r, v) = (ring.rings[0], first.scene.vents[ring.vent]);
    let ranges = [(r.start_step - 3, r.start_step + 40), (r.end_step - 30, r.end_step + 3)];
    let n = incremental_equals_full_with(&world, 12.0, &ranges, |e| e.sees(v, 20.0), &start);
    assert!(n >= ranges.len(), "no screen shows the vent");
}

#[test]
fn the_lid_bubble_rises_like_a_size_3_bubble_and_pops_at_the_top() {
    // 52.5 mm/s (30 + 3 x 7.5) from 300 mm with the pop at 200 mm: just under 1.905 s.
    assert_eq!(bubble_y(300.0, 200.0, 0.0), Some(300.0));
    assert!(bubble_y(300.0, 200.0, 1.0).is_some_and(|y| (y - 247.5).abs() < 1e-9));
    assert!(bubble_y(300.0, 200.0, 1.9).is_some());
    assert_eq!(bubble_y(300.0, 200.0, 1.91), None);
}
