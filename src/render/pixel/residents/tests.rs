use super::ghost::level;
use super::*;
use crate::calendar::{LocalClock, Window};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::render::pixel::props::wreck;
use crate::render::pixel::PixelRenderer;
use crate::render::{Framebuffer, Renderer};
use crate::sim::{Picks, ResidentKind, Sim, STEP_HZ};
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
    let first = sim_at(world, 0);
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
            let mut sim = sim_at(world, a);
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
