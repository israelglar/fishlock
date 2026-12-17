//! How the fish, eels and crab move, seen from outside: held forces, eels that duck, the crab's
//! walk and the way back from hidden water.

use fishlock::fixtures;
use fishlock::geom::{RectMm, V2};
use fishlock::sim::{Fish, Sim, Species};
use fishlock::world::World;

fn world_of(name: &str) -> World {
    let (m, c) = fixtures::by_name(name).unwrap();
    World::build(&m, &c)
}

fn shown(w: &World, p: V2) -> bool {
    w.screens.iter().filter(|s| !s.mirror).any(|s| p.x >= s.visible.x && p.x < s.visible.right() && p.y >= s.visible.y && p.y < s.visible.bottom())
}

#[test]
fn forces_change_every_third_step_and_are_held_between() {
    let mut sim = Sim::new(world_of("docked"), 3, 0);
    let mut changed_on_force_step = 0;
    for step in 1..=300u64 {
        let before: Vec<V2> = sim.state.fish.iter().map(|f| f.force).collect();
        sim.advance_to(step);
        // The step just taken had index step-1: forces are computed on steps 0, 3, 6, ...
        let moved = sim.state.fish.iter().zip(&before).filter(|(f, b)| f.force != **b).count();
        if (step - 1) % 3 == 0 {
            changed_on_force_step += moved;
        } else {
            assert_eq!(moved, 0, "force changed on step {}", step - 1);
        }
    }
    assert!(changed_on_force_step > 100, "forces never changed ({changed_on_force_step})");
}

/// A world with one fish of `species` at `pos`, whatever else lived there removed.
fn lone(name: &str, species: Species, pos: V2, vel: V2) -> Sim {
    let world = world_of(name);
    let mut sim = Sim::new(world, 4, 0);
    let t = sim.state.terrain.clone();
    let mut f = Fish::new(species, pos, vel);
    f.home = RectMm { x: t.x_min, y: t.surface, w: t.x_max - t.x_min, h: 5000.0 };
    sim.state.fish = vec![f];
    sim
}

#[test]
fn an_eel_ducks_when_a_fish_comes_close_and_returns_when_it_leaves() {
    let mut sim = Sim::new(world_of("docked"), 4, 0);
    let e = sim.state.eels.first().expect("an eel").clone();
    let t = sim.state.terrain.clone();
    assert_eq!(e.out, 1.0);
    // Far away: the same fish, held still by putting it back each step, 120 mm above the eel.
    let near = V2::new(e.x + 10.0, e.base_y - e.height / 2.0);
    let far = V2::new(e.x, t.surface + 20.0);
    let mut step = 0;
    let mut place = |sim: &mut Sim, p: V2, secs: u64| {
        for _ in 0..secs * 30 {
            sim.state.fish.truncate(1);
            sim.state.fish[0].pos = p;
            step += 1;
            sim.advance_to(step);
            sim.state.fish[0].pos = p;
        }
    };
    place(&mut sim, far, 3);
    assert_eq!(sim.state.eels[0].out, 1.0, "eel moved with nobody near");
    place(&mut sim, near, 1);
    assert!(sim.state.eels[0].out < 0.2, "eel still out: {}", sim.state.eels[0].out);
    assert!(sim.state.eels[0].out >= 0.12 - 1e-9);
    place(&mut sim, far, 1);
    let back = sim.state.eels[0].out;
    assert!(back > 0.12 && back < 1.0, "eel should be coming back slowly, got {back}");
    place(&mut sim, far, 3);
    assert_eq!(sim.state.eels[0].out, 1.0);
}

/// An eel ducks for a fish within 30 mm of its body and ignores one farther off.
#[test]
fn an_eel_ducks_for_a_fish_25_mm_away_and_ignores_one_35_mm_away() {
    for (gap, ducks) in [(25.0, true), (35.0, false)] {
        let mut sim = Sim::new(world_of("docked"), 4, 0);
        let e = sim.state.eels[0].clone();
        let p = V2::new(e.x + gap, e.base_y - e.height / 2.0);
        for step in 1..=60u64 {
            sim.state.fish.truncate(1);
            sim.state.fish[0].pos = p;
            sim.advance_to(step);
            sim.state.fish[0].pos = p;
        }
        let out = sim.state.eels[0].out;
        if ducks {
            assert!(out < 0.5, "a fish {gap} mm away did not scare the eel: out {out}");
        } else {
            assert_eq!(out, 1.0, "a fish {gap} mm away scared the eel: out {out}");
        }
    }
}

#[test]
fn the_crab_walks_inside_its_range_for_half_an_hour() {
    for name in ["docked", "wide-right"] {
        let mut sim = Sim::new(world_of(name), 2, 0);
        let (lo, hi) = sim.state.scene.crab.expect("a crab");
        let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
        for step in 1..=54_000u64 - 1 {
            sim.advance_to(step);
            let x = sim.state.crab.as_ref().expect("a crab").x;
            assert!(x >= lo + 12.0 - 1e-9 && x <= hi - 12.0 + 1e-9, "{name}: crab at {x} outside {lo}..{hi}");
            (min, max) = (min.min(x), max.max(x));
        }
        assert!(max - min > 20.0, "{name}: crab only moved {:.1} mm", max - min);
    }
}

/// The hidden water farthest from any screen, as a spot a fish could be in: free of solid, in the
/// tank, and not shown by any screen. Worst by horizontal distance and 1/0.45 times the vertical.
fn worst_hidden_spots(world: &World, sim: &Sim, count: usize) -> Vec<V2> {
    let t = &sim.state.terrain;
    let views: Vec<RectMm> = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect();
    let mut spots: Vec<(f64, V2)> = Vec::new();
    let mut x = world.x_min + 5.0;
    while x < world.x_max - 5.0 {
        let mut y = world.surface + 5.0;
        while y < t.ground(x) - 30.0 {
            let p = V2::new(x, y);
            if !shown(world, p) && !t.solid(x, y) {
                let cost = views
                    .iter()
                    .map(|v| (v.x - x).max(x - v.right()).max(0.0).max(((v.y - y).max(y - v.bottom()).max(0.0)) / 0.45))
                    .fold(f64::INFINITY, f64::min);
                spots.push((cost, p));
            }
            y += 10.0;
        }
        x += 10.0;
    }
    spots.sort_by(|a, b| b.0.total_cmp(&a.0));
    spots.into_iter().take(count).map(|s| s.1).collect()
}

#[test]
fn a_fish_in_hidden_water_is_back_in_view_within_fifteen_seconds() {
    for name in ["docked", "wide-right", "row3", "under-seam"] {
        let world = world_of(name);
        let probe = Sim::new(world.clone(), 4, 0);
        let spots = worst_hidden_spots(&world, &probe, 6);
        assert!(!spots.is_empty(), "{name}: no hidden water at all");
        for p in spots {
            // A puffer: the slowest swimmer that has a home as large as the tank.
            let mut sim = lone(name, Species::Puffer, p, V2::new(12.0, 0.0));
            let mut hidden = 0;
            for step in 1..=20 * 30 {
                sim.advance_to(step);
                let f = &sim.state.fish[0];
                hidden = if shown(&world, f.pos) { 0 } else { hidden + 1 };
                assert!(hidden <= 15 * 30, "{name}: puffer from {p:?} still hidden at {:?} after 15 s", f.pos);
                if hidden == 0 && step > 1 {
                    break;
                }
            }
            assert_eq!(hidden, 0, "{name}: puffer from {p:?} never came back in 20 s");
        }
    }
}

/// Schools used to sink out of the big screen's upper half (a one-way hidden band above the
/// laptop pushed them down): over half an hour they must spend a fair share of time up there.
#[test]
fn schools_spend_time_in_the_upper_part_of_the_water() {
    for name in ["wide-right", "row3"] {
        let world = world_of(name);
        let (mut up, mut all) = (0u32, 0u32);
        for seed in 1..=4u64 {
            let mut sim = Sim::new(world.clone(), seed, 0);
            let t = sim.state.terrain.clone();
            for step in (300..54_000u64).step_by(300) {
                sim.advance_to(step);
                for f in sim.state.fish.iter().filter(|f| f.school != 0) {
                    all += 1;
                    up += u32::from((f.pos.y - world.surface) / (t.ground(f.pos.x) - world.surface) < 0.4);
                }
            }
        }
        let share = f64::from(up) / f64::from(all);
        assert!(share >= 0.15, "{name}: schools in the upper 40% of the water only {:.1}% of the time", share * 100.0);
    }
}

/// Both clownfish of one anemone, as index pairs (fish sharing a roomy home box).
fn clown_pairs(sim: &Sim) -> Vec<(usize, usize)> {
    let f = &sim.state.fish;
    let mut v = Vec::new();
    for i in 0..f.len() {
        for j in i + 1..f.len() {
            // A box under 60 mm wide (rock beside the anemone) cannot hold two apart: left out.
            if f[i].species == Species::Clown && f[j].species == Species::Clown && f[i].home == f[j].home && f[i].home.w >= 60.0 {
                v.push((i, j));
            }
        }
    }
    v
}

/// Two clownfish of one anemone used to lie on top of each other 40% of the time and read as one
/// striped blob. Overlap is closer than 24 mm sideways and 12 mm vertically (they are about 31 x
/// 18 mm). They still bob over the anemone, so they must not flutter, and must stay in their box.
#[test]
fn the_two_clownfish_of_an_anemone_keep_apart_without_fluttering() {
    let (mut overlap, mut samples, mut windows, mut fluttering) = (0u32, 0u32, 0u32, 0u32);
    for name in ["docked", "wide-right", "row3"] {
        for seed in 1..=3u64 {
            let mut sim = Sim::new(world_of(name), seed, 0);
            let pairs = clown_pairs(&sim);
            assert!(!pairs.is_empty(), "{name}: no clownfish pair");
            let mut flips = vec![0u32; sim.state.fish.len()];
            let mut last: Vec<f64> = sim.state.fish.iter().map(|f| f.vel.x).collect();
            for step in 1..=18_000u64 {
                sim.advance_to(step);
                let fish = &sim.state.fish;
                for &(i, j) in &pairs {
                    samples += 1;
                    overlap += u32::from((fish[i].pos.x - fish[j].pos.x).abs() < 24.0 && (fish[i].pos.y - fish[j].pos.y).abs() < 12.0);
                }
                for &(i, j) in &pairs {
                    for k in [i, j] {
                        flips[k] += u32::from(fish[k].vel.x * last[k] < 0.0);
                        last[k] = fish[k].vel.x;
                        let (h, p) = (fish[k].home, fish[k].pos);
                        assert!(p.x >= h.x && p.x <= h.right() && p.y >= h.y && p.y <= h.bottom(), "{name} seed {seed}: clownfish left its box at {p:?}");
                    }
                }
                if step % 300 == 0 {
                    for &(i, j) in &pairs {
                        for k in [i, j] {
                            windows += 1;
                            fluttering += u32::from(flips[k] > 4);
                            flips[k] = 0;
                        }
                    }
                }
            }
        }
    }
    let share = f64::from(overlap) / f64::from(samples);
    assert!(share < 0.10, "clownfish pairs overlap {:.1}% of the time", share * 100.0);
    let flutter = f64::from(fluttering) / f64::from(windows);
    assert!(flutter < 0.005, "{:.2}% of 10 s windows flip direction more than 4 times", flutter * 100.0);
}
