use super::{Fish, Plant, State};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::World;
use std::sync::Arc;

pub struct Species {
    pub len: f64,
    pub min_speed: f64,
    pub max_speed: f64,
}

/// Lengths match the pixel sprites (sprite width in art px × 1.5 mm).
pub const SPECIES: [Species; 3] = [
    Species { len: 18.0, min_speed: 25.0, max_speed: 70.0 }, // small schooling
    Species { len: 24.0, min_speed: 20.0, max_speed: 55.0 }, // medium
    Species { len: 33.0, min_speed: 15.0, max_speed: 40.0 }, // large loner
];

fn shown_width(world: &World) -> f64 {
    world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum()
}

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

fn random_shown_x(world: &World, rng: &mut Rng) -> f64 {
    for _ in 0..1000 {
        let x = rng.range(world.x_min, world.x_max);
        if world.shown(x) {
            return x;
        }
    }
    let v = &world.screens[0].visible;
    v.x + v.w / 2.0
}

/// A shown column whose ground just above the surface is open water, so a root or a vent
/// never sits inside a cliff wall. Bounded retries; the last pick is returned if all fail.
fn random_open_ground_x(world: &World, terrain: &Terrain, rng: &mut Rng) -> f64 {
    let mut x = random_shown_x(world, rng);
    for _ in 0..50 {
        if !terrain.solid(x, terrain.ground(x) - 1.0) {
            return x;
        }
        x = random_shown_x(world, rng);
    }
    x
}

/// Open water with `margin` of clearance below and to both sides (walls, cliffs).
fn random_water_point(world: &World, terrain: &Terrain, rng: &mut Rng, margin: f64) -> V2 {
    for _ in 0..1000 {
        let x = random_shown_x(world, rng);
        let lo = world.surface + margin;
        let hi = terrain.ground(x) - margin;
        if hi > lo {
            let y = rng.range(lo, hi);
            let side = margin / 3.0;
            if !terrain.solid(x, y) && !terrain.solid(x - side, y) && !terrain.solid(x + side, y) {
                return V2::new(x, y);
            }
        }
    }
    let v = &world.screens[0].visible;
    V2::new(v.x + v.w / 2.0, v.y + v.h / 2.0)
}

pub fn new_scene(world: &World, seed: u64, segment: u64) -> State {
    let scene_seed = mix(seed, segment);
    let mut rng = Rng::new(scene_seed);
    let terrain = Arc::new(Terrain::new(world, scene_seed));
    if world.screens.is_empty() || !has_shown_water(world, &terrain) {
        return State {
            segment,
            local_step: 0,
            fish: Vec::new(),
            bubbles: Vec::new(),
            plants: Vec::new(),
            vents: Vec::new(),
            terrain,
            scene_seed,
            rng,
        };
    }
    let area_m2 = world.water_area_mm2() / 1e6;
    let n = ((area_m2 * 24.0).round() as usize).clamp(4, 12);
    let mut fish = Vec::with_capacity(n);
    for i in 0..n {
        let species: u8 = match i % 4 {
            0 | 1 => 0,
            2 => 1,
            _ => 2,
        };
        let sp = &SPECIES[species as usize];
        let pos = random_water_point(world, &terrain, &mut rng, 30.0);
        let flip = if rng.f64() < 0.5 { 0.0 } else { std::f64::consts::PI };
        let angle = rng.range(-0.4, 0.4) + flip;
        let speed = (sp.min_speed + sp.max_speed) / 2.0;
        fish.push(Fish { pos, vel: V2::new(angle.cos(), angle.sin()) * speed, species, school: species, len: sp.len });
    }
    let shown = shown_width(world);
    let n_plants = ((shown / 80.0).round() as usize).clamp(3, 14);
    let mut plants = Vec::with_capacity(n_plants);
    for _ in 0..n_plants {
        let x = random_open_ground_x(world, &terrain, &mut rng);
        let base_y = terrain.ground(x);
        let height = rng.range(40.0, 140.0).min(base_y - world.surface - 30.0).max(10.0);
        plants.push(Plant { x, base_y, height, phase: rng.range(0.0, std::f64::consts::TAU) });
    }
    let n_vents = if shown > 600.0 { 3 } else { 1 };
    let vents = (0..n_vents).map(|_| random_open_ground_x(world, &terrain, &mut rng)).collect();
    State { segment, local_step: 0, fish, bubbles: Vec::new(), plants, vents, terrain, scene_seed, rng }
}
