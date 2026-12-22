use super::ghost::level;
use super::seahorses::rows;
use super::starfish::spot;
use super::*;
use crate::calendar::{LocalClock, Window};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::render::pixel::plants::{stem, KELP_REACH};
use crate::render::pixel::props::{anchor, place, top_run, wreck};
use crate::render::pixel::PixelRenderer;
use crate::render::{Framebuffer, Renderer};
use crate::sim::{Picks, ResidentKind, Residents, Scene, Sim, STEP_HZ};
use crate::world::World;
use std::sync::Arc;

/// Seed 1 on `docked` holds all three drawn kinds when they are forced (`fishlock residents --fixture docked --seed 1
/// --resident starfish --resident seahorses --resident ghost`): ghost windows 357.3-384.5 s, 919.1-943.6 s, 1576.4-1604.3 s.
const SEED: u64 = 1;

const NIGHT: f64 = 23.0;

fn drawn_kinds() -> Picks {
    Picks { force: vec![ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost], ..Picks::default() }
}

fn sim_at(world: &World, step: u64) -> Sim {
    Sim::with_residents(world.clone(), SEED, step, LocalClock::none(), drawn_kinds())
}

/// The scene of `seed` at `step` with `kinds` forced into it.
pub(super) fn forced_sim(world: &World, seed: u64, step: u64, kinds: &[ResidentKind]) -> Sim {
    Sim::with_residents(world.clone(), seed, step, LocalClock::none(), Picks { force: kinds.to_vec(), ..Picks::default() })
}

/// `state` with its scene edited.
pub(in crate::render::pixel) fn edited(state: &State, edit: impl FnOnce(&mut Scene)) -> State {
    let mut s = state.clone();
    let mut scene = (*s.scene).clone();
    edit(&mut scene);
    s.scene = Arc::new(scene);
    s
}

#[test]
fn the_ghost_light_fades_in_flickers_once_and_fades_out() {
    let w = Window { start_step: 1000, end_step: 1600 };
    let glows = [w];
    assert_eq!(level(&glows, 999), 0.0);
    assert_eq!(level(&glows, 1600), 0.0);
    let thirds = |s: u64| (level(&glows, s) * 3.0).round() as i32;
    assert_eq!([thirds(1000), thirds(1014), thirds(1015), thirds(1029), thirds(1030)], [1, 1, 2, 2, 3]);
    assert_eq!([thirds(1599), thirds(1585), thirds(1584), thirds(1570), thirds(1569)], [1, 1, 2, 2, 3]);
    let dark: Vec<u64> = (1030..1570).filter(|&s| level(&glows, s) == 0.0).collect();
    assert_eq!(dark.len(), 3, "one flicker of 3 steps: {dark:?}");
    assert!(dark.windows(2).all(|p| p[1] == p[0] + 1));
    assert!(dark[0] >= 1000 + 600 * 40 / 100 && dark[2] < 1000 + 600 * 71 / 100, "{dark:?}");
    // Every level is 0, 1/3, 2/3 or 1, and it changes 8 times over the window.
    let changes = (999..1601).collect::<Vec<u64>>().windows(2).filter(|p| level(&glows, p[0]) != level(&glows, p[1])).count();
    assert_eq!(changes, 8);
}

#[test]
fn the_ghost_porthole_is_a_whole_glass_in_the_hulls_middle() {
    let cells = wreck::glass().get(GHOST_PORTHOLE).cloned().unwrap_or_default();
    assert!(cells.len() >= 12, "porthole {GHOST_PORTHOLE} has {} glass cells", cells.len());
    let n = cells.len() as i32;
    let (sx, sy) = cells.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1));
    // Local cells: x from the footprint's centre, y up from the anchor row. The hull's middle half, above the sand.
    assert!((sx / n).abs() <= 60 && sy / n < -10, "centroid ({}, {})", sx / n, sy / n);
}

#[test]
fn the_ghost_draws_at_night_and_nothing_by_day_or_during_eleven_eleven() {
    let world = world_of("docked");
    let on = sim_at(&world, 370 * STEP_HZ).state;
    let p = on.scene.pieces[on.scene.residents.ghost.as_ref().expect("a ghost").piece];
    let mut no_ghost = on.clone();
    let mut scene = (*no_ghost.scene).clone();
    scene.residents.ghost = None;
    no_ghost.scene = Arc::new(scene.clone());
    let mut elevens = on.clone();
    scene.residents.ghost = on.scene.residents.ghost.clone();
    scene.events.elevens = vec![Window { start_step: 0, end_step: crate::sim::SEGMENT_STEPS }];
    elevens.scene = Arc::new(scene.clone());
    scene.residents.ghost = None;
    let mut elevens_no_ghost = on.clone();
    elevens_no_ghost.scene = Arc::new(scene);
    let mut wreck_screens = 0;
    for i in 0..world.screens.len() {
        assert!(differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &no_ghost, 12.0)).is_empty(), "screen {i}: a ghost by day");
        assert!(differing(&canvas(&world, i, &elevens, NIGHT), &canvas(&world, i, &elevens_no_ghost, NIGHT)).is_empty(), "screen {i}: a ghost at 11:11");
        // The same step at night, no 11:11: the ghost draws on the wreck's screen (so the two checks above can fail).
        if with_env(&on, &vp_of(&world, i), |_, e| e.sees(p.x, p.footprint().0 / 2.0 + 10.0)) {
            wreck_screens += 1;
            assert!(!differing(&canvas(&world, i, &on, NIGHT), &canvas(&world, i, &no_ghost, NIGHT)).is_empty(), "screen {i}: no ghost at night");
        }
    }
    assert_eq!(wreck_screens, 1, "the wreck is on one screen");
}

/// Incremental frames equal a full redraw where `range`s start and end, on every screen `sees` says shows the resident.
fn incremental_equals_full(world: &World, hour: f64, ranges: &[(u64, u64)], sees: impl Fn(&Env) -> bool) -> usize {
    incremental_equals_full_with(world, hour, ranges, sees, &|s| sim_at(world, s))
}

/// The same check for any sim factory `start(step)`.
pub(super) fn incremental_equals_full_with(world: &World, hour: f64, ranges: &[(u64, u64)], sees: impl Fn(&Env) -> bool, start: &dyn Fn(u64) -> Sim) -> usize {
    let first = start(0);
    let mut checked = 0;
    for i in 0..world.screens.len() {
        let vp = vp_of(world, i);
        if !with_env(&first.state, &vp, |_, e| sees(e)) {
            continue;
        }
        let mut inc = PixelRenderer::default();
        inc.prepare(world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        for &(a, b) in ranges {
            let mut sim = start(a);
            for step in a..b {
                sim.advance_to(step);
                inc.draw(&sim.state, hour, &mut fb);
            }
            let mut fresh = PixelRenderer::default();
            fresh.prepare(world, &vp);
            let mut fb2 = Framebuffer::new(vp.w, vp.h);
            fresh.draw(&sim.state, hour, &mut fb2);
            assert!(fb == fb2, "screen {i}: incremental != full at step {}", b - 1);
            checked += 1;
        }
    }
    checked
}

#[test]
fn incremental_equals_full_through_the_ghost_light() {
    let world = world_of("docked");
    let first = sim_at(&world, 0);
    let ghost = first.state.scene.residents.ghost.clone().expect("a ghost");
    let w = ghost.glows[0];
    let flicker = (w.start_step..w.end_step).find(|&s| s > w.start_step + 45 && level(&ghost.glows, s) == 0.0).expect("a flicker");
    let p = first.state.scene.pieces[ghost.piece];
    let ranges = [(w.start_step - 3, w.start_step + 50), (flicker - 3, flicker + 6), (w.end_step - 50, w.end_step + 3)];
    assert_eq!(incremental_equals_full(&world, NIGHT, &ranges, |e| e.sees(p.x, p.footprint().0 / 2.0 + 10.0)), 3, "the wreck is on one screen");
}

fn without_residents(state: &State) -> State {
    let mut s = state.clone();
    let mut scene = (*s.scene).clone();
    scene.residents = Residents::default();
    s.scene = Arc::new(scene);
    s
}

#[test]
fn the_starfish_spot_stays_on_the_crown_and_crosses_it_once() {
    for n in 1..40usize {
        let run: Vec<(i32, i32)> = (0..n as i32).map(|x| (x, 0)).collect();
        for from_left in [false, true] {
            let ks: Vec<usize> = (0..=100).map(|p| spot(&run, f64::from(p) / 100.0, from_left).unwrap()).collect();
            let (lo, hi) = if n >= 7 { (3, n - 4) } else { (n / 2, n / 2) };
            assert!(ks.iter().all(|&k| (lo..=hi).contains(&k)), "n {n}: {ks:?}");
            assert_eq!((ks[0], ks[100]), if from_left { (lo, hi) } else { (hi, lo) }, "n {n}");
            assert!(ks.windows(2).all(|p| if from_left { p[1] >= p[0] } else { p[1] <= p[0] }), "n {n}");
        }
    }
    assert_eq!(spot(&[], 0.5, true), None);
}

#[test]
fn seahorse_heads_turn_one_at_a_time() {
    let turns = [Window { start_step: 10, end_step: 20 }, Window { start_step: 40, end_step: 50 }];
    let turned = |step, k| rows(&turns, step, k)[1] != rows(&[], step, k)[1];
    assert!(turned(10, 0) && !turned(10, 1));
    assert!(!turned(45, 0) && turned(45, 1));
    assert!(!turned(25, 0) && !turned(25, 1) && !turned(20, 0));
}

#[test]
fn residents_draw_only_near_themselves_and_on_their_own_screen() {
    let world = world_of("docked");
    // 370 s: inside the first ghost window.
    let on = sim_at(&world, 370 * STEP_HZ).state;
    let off = without_residents(&on);
    let r = &on.scene.residents;
    let (Some(star), Some(sea), Some(ghost)) = (r.starfish, r.seahorses.as_ref(), r.ghost.as_ref()) else { panic!("seed {SEED}: {:?}", r.kinds()) };
    assert!(super::ghost::level(&ghost.glows, on.local_step) > 0.0);
    let mut seen = [0usize; 3];
    for i in 0..world.screens.len() {
        let diff = differing(&canvas(&world, i, &on, NIGHT), &canvas(&world, i, &off, NIGHT));
        // Where each resident may draw on this screen, in canvas cells.
        let boxes = with_env(&on, &vp_of(&world, i), |_, e| {
            let mut out = Vec::new();
            if let Some(b) = on.scene.boulders.get(star.boulder).filter(|b| e.sees(b.x, b.rx + 10.0)) {
                let run = top_run(e.f, e.terrain, b);
                let (x0, x1) = (run.iter().map(|c| c.0).min().unwrap_or(0), run.iter().map(|c| c.0).max().unwrap_or(0));
                let top = run.iter().map(|c| c.1).min().unwrap_or(0);
                let bottom = run.iter().map(|c| c.1).max().unwrap_or(0);
                out.push((0, x0 - 4, x1 + 4, top - 6, bottom + 1));
            }
            if let Some(p) = on.plants.get(sea.plant).filter(|p| e.sees(p.x, KELP_REACH)) {
                let s = stem(e, p);
                let mid = s.base - (sea.at * p.height / e.f.ky).round() as i32;
                let reach = (KELP_REACH / e.f.kx).ceil() as i32 + 6;
                out.push((1, e.col_round(p.x) - reach, e.col_round(p.x) + reach, mid - 8, mid + 8));
            }
            if let Some(p) = on.scene.pieces.get(ghost.piece).filter(|p| e.sees(p.x, p.footprint().0 / 2.0 + 10.0)) {
                let (ax, ay) = anchor(e.f, e.terrain, p);
                let cells: Vec<(i32, i32)> = wreck::glass()[GHOST_PORTHOLE].iter().map(|&c| place(ax, ay, p.flip, c)).collect();
                let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap_or(0), cells.iter().map(|c| c.0).max().unwrap_or(0));
                let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap_or(0), cells.iter().map(|c| c.1).max().unwrap_or(0));
                out.push((2, x0 - 6, x1 + 6, y0 - 6, y1 + 6));
            }
            out
        });
        for &(x, y) in &diff {
            let in_box: Vec<usize> = boxes.iter().filter(|b| (b.1..=b.2).contains(&x) && (b.3..=b.4).contains(&y)).map(|b| b.0).collect();
            assert!(!in_box.is_empty(), "screen {i}: ({x},{y}) changed away from every resident; boxes {boxes:?}");
            for k in in_box {
                seen[k] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n >= 5), "starfish, seahorses, ghost changed {seen:?} cells");
}

#[test]
fn incremental_equals_full_through_a_seahorse_turn_and_a_starfish_pose() {
    let world = world_of("docked");
    let first = sim_at(&world, 0).state;
    let r = &first.scene.residents;
    let (Some(star), Some(sea)) = (r.starfish, r.seahorses.clone()) else { panic!("seed {SEED}: {:?}", r.kinds()) };
    // The whole first turn window: a head turns, the pair bobs (every 2.5 s), the head turns back.
    let w = sea.turns[0];
    let px = first.plants[sea.plant].x;
    let turns = [(w.start_step - 3, w.end_step + 3)];
    let n = incremental_equals_full(&world, 12.0, &turns, |e| e.sees(px, KELP_REACH));
    assert!(n >= turns.len(), "no screen shows the kelp");
    // The starfish raises its arm at 90 s and lowers it at 180 s.
    let pose = super::starfish::POSE_SECS * STEP_HZ;
    let b = first.scene.boulders[star.boulder];
    let poses = [(pose - 3, pose + 3), (2 * pose - 3, 2 * pose + 3)];
    let n = incremental_equals_full(&world, 12.0, &poses, |e| e.sees(b.x, b.rx + 10.0));
    assert!(n >= poses.len(), "no screen shows the boulder");
}
