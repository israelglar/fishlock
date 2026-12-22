use super::place::build_scene;
use super::plants;
use super::residents::baby::Babies;
use super::water::Water;
use super::{bottom, jelly, visitors};
use super::{population, residents, Picks, Scene, State};
use crate::calendar::{self, LocalClock};
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::World;
use std::sync::Arc;

/// Some shown column has water. Hidden bezel columns count as water too, so they must not decide.
fn has_shown_water(world: &World, terrain: &Terrain) -> bool {
    let mut x = world.x_min + 0.5;
    while x < world.x_max {
        if world.shown(x) && terrain.ground(x) > world.surface {
            return true;
        }
        x += 1.0;
    }
    false
}

pub fn new_scene(world: &World, seed: u64, segment: u64) -> State {
    new_scene_with(world, seed, segment, None, &LocalClock::none())
}

/// `population` forces the total fish count (a test hook); None is the usual count for the water.
pub fn new_scene_with(world: &World, seed: u64, segment: u64, population: Option<usize>, clock: &LocalClock) -> State {
    new_scene_picked(world, seed, segment, population, clock, &Picks::default())
}

/// `new_scene_with` whose residents are picked by `picks`.
pub fn new_scene_picked(world: &World, seed: u64, segment: u64, population: Option<usize>, clock: &LocalClock, picks: &Picks) -> State {
    let scene_seed = mix(seed, segment);
    let rng = Rng::new(scene_seed);
    let mut terrain = Terrain::new(world, scene_seed);
    if world.screens.is_empty() || !has_shown_water(world, &terrain) {
        let terrain = Arc::new(terrain);
        return State {
            segment,
            local_step: 0,
            fish: Vec::new(),
            bubbles: Vec::new(),
            plants: Vec::new(),
            eels: Vec::new(),
            crab: None,
            jellies: Vec::new(),
            heart: None,
            cleaning: None,
            babies: None,
            water: Arc::new(Water::new(world, &terrain)),
            scene: Arc::new(Scene::default()),
            terrain,
            scene_seed,
            rng,
        };
    }
    // Before anything stands on the ground: pieces flatten it under themselves.
    let mut scene = build_scene(world, &mut terrain, scene_seed);
    let terrain = Arc::new(terrain);
    scene.visits = visitors::schedule(world, &terrain, &scene, scene_seed);
    let fish = population::spawn(world, &terrain, &scene, scene_seed, population);
    let plants = plants::place_plants(world, &terrain, &scene, scene_seed);
    let (eels, crab) = bottom::spawn(&terrain, &scene.eels, scene.crab, scene_seed);
    // After plants, fish and bottom animals; before the calendar, so residents never depend on the date (spec 1).
    scene.residents = residents::pick(picks.mode, &picks.force, world, &terrain, &scene, &plants, &fish, scene_seed);
    let babies = scene.residents.baby.as_ref().and_then(|p| Babies::new(p, &fish));
    // After plants: the advent tree is one of them (spec 2).
    let events = calendar::schedule(clock, world, &terrain, &plants, &scene, scene_seed, segment);
    scene.events = events;
    let scene = Arc::new(scene);
    let jellies = jelly::spawn(world, &terrain, scene_seed);
    let water = Arc::new(Water::new(world, &terrain));
    State { segment, local_step: 0, fish, bubbles: Vec::new(), plants, eels, crab, jellies, heart: None, cleaning: None, babies, water, scene, terrain, scene_seed, rng }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    #[test]
    fn the_scene_carries_the_schedule_of_its_terrain() {
        let world = world_of("docked");
        for seed in 0..5u64 {
            let s = new_scene(&world, seed, 0);
            assert!(!s.scene.visits.is_empty());
            assert_eq!(s.scene.visits, visitors::schedule(&world, &s.terrain, &s.scene, s.scene_seed));
        }
    }

    #[test]
    fn no_vent_has_rock_just_above_its_root() {
        let world = world_of("docked");
        let (mut items, mut bad) = (0, Vec::new());
        for seed in 0..200u64 {
            let s = new_scene(&world, seed, 0);
            let t = &s.terrain;
            for &x in &s.scene.vents {
                items += 1;
                let g = t.ground(x);
                if (2..=20).any(|d| t.solid(x, g - f64::from(d) * 0.5)) {
                    bad.push(format!("seed {seed} vent x {x:.1}"));
                }
            }
        }
        assert!(items > 200, "{items}");
        assert!(bad.is_empty(), "{} under rock, e.g. {:?}", bad.len(), &bad[..bad.len().min(5)]);
    }

    #[test]
    fn short_screens_never_start_a_fish_in_rock() {
        use crate::geom::{RectMm, RectPx};
        use crate::layout::Source;
        use crate::sim::Sim;
        use crate::world::Screen;
        for h in [20.0, 30.0, 40.0, 55.0, 70.0, 90.0] {
            let visible = RectMm { x: 0.0, y: 0.0, w: 300.0, h };
            let outer = visible.grow(8.0, 8.0, 8.0, 8.0);
            let sc = Screen { px: RectPx::new(0, 0, 1000, (1000.0 * h / 300.0) as i32), visible, outer, mirror: false };
            let world = World { screens: vec![sc], surface: -8.0, x_min: outer.x, x_max: outer.right(), source: Source::Auto };
            for seed in 0..20u64 {
                let mut sim = Sim::new(world.clone(), seed, 0);
                for f in &sim.state.fish {
                    assert!(!sim.state.terrain.solid(f.pos.x, f.pos.y), "h {h} seed {seed}: fish starts in rock at {:?}", f.pos);
                }
                sim.advance_to(1800);
                for f in &sim.state.fish {
                    assert!(!sim.state.terrain.solid(f.pos.x, f.pos.y), "h {h} seed {seed}: fish in rock after 1 min at {:?}", f.pos);
                }
            }
        }
    }
}
