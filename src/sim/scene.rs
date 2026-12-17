use super::place::{build_scene, shown_width};
use super::water::Water;
use super::bottom;
use super::reef::SAND_SKIRT;
use super::{population, Piece, Plant, Scene, State};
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

/// Open water about 10 mm straight above the root and, for a plant, rock-free 3 mm to either side
/// at that height, so a root or a vent never sits under a wall overhang, and `clear(x)` holds.
/// Bounded retries; None when none fits (the item is skipped).
fn random_open_ground_x(world: &World, terrain: &Terrain, rng: &mut Rng, side: f64, clear: &dyn Fn(f64) -> bool) -> Option<f64> {
    for _ in 0..50 {
        let x = random_shown_x(world, rng);
        if !clear(x) {
            continue;
        }
        let g = terrain.ground(x);
        let open = (1..=10).all(|d| {
            let y = g - f64::from(d);
            !terrain.solid(x, y) && (side == 0.0 || (terrain.wall(x - side, y).is_none() && terrain.wall(x + side, y).is_none()))
        });
        if open {
            return Some(x);
        }
    }
    None
}

/// x-ranges the props draw in, mm: pieces' footprints, boulders with the sand heaped at their
/// feet, and what each coral draws.
fn prop_ranges(world: &World, scene: &Scene) -> Vec<(f64, f64)> {
    // Drawn in the art pixels of the screen showing them (the coarsest one where screens overlap in x).
    let scale = |x: f64| world.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(x)).map(|s| s.art_scale()).fold(1.0, f64::max);
    let mut v: Vec<(f64, f64)> = scene.pieces.iter().map(Piece::span).collect();
    v.extend(scene.boulders.iter().map(|b| (b.x - b.rx * scale(b.x) - SAND_SKIRT, b.x + b.rx * scale(b.x) + SAND_SKIRT)));
    v.extend(scene.corals.iter().map(|c| {
        let b = c.bounds().scaled(scale(c.x));
        (c.x - b.left, c.x + b.right)
    }));
    v
}

pub fn new_scene(world: &World, seed: u64, segment: u64) -> State {
    new_scene_with(world, seed, segment, None)
}

/// `population` forces the total fish count (a test hook); None is the usual count for the water.
pub fn new_scene_with(world: &World, seed: u64, segment: u64, population: Option<usize>) -> State {
    let scene_seed = mix(seed, segment);
    let mut rng = Rng::new(scene_seed);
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
            water: Arc::new(Water::new(world, &terrain)),
            scene: Arc::new(Scene::default()),
            terrain,
            scene_seed,
            rng,
        };
    }
    // Before anything stands on the ground: pieces flatten it under themselves.
    let scene = Arc::new(build_scene(world, &mut terrain, scene_seed));
    let terrain = Arc::new(terrain);
    let fish = population::spawn(world, &terrain, &scene, scene_seed, population);
    let shown = shown_width(world);
    let n_plants = ((shown / 80.0).round() as usize).clamp(3, 14);
    let mut plants = Vec::with_capacity(n_plants);
    // A plant's root cell is drawn over what stands in its column: roots keep out of the props.
    let props = prop_ranges(world, &scene);
    let off_props = |x: f64| props.iter().all(|&(a, b)| x < a || x > b);
    for _ in 0..n_plants {
        let Some(x) = random_open_ground_x(world, &terrain, &mut rng, 3.0, &off_props) else { continue };
        let base_y = terrain.ground(x);
        let height = rng.range(40.0, 140.0).min(base_y - world.surface - 30.0).max(10.0);
        plants.push(Plant { x, base_y, height, phase: rng.range(0.0, std::f64::consts::TAU) });
    }
    let (eels, crab) = bottom::spawn(&terrain, &scene.eels, scene.crab, scene_seed);
    let water = Arc::new(Water::new(world, &terrain));
    State { segment, local_step: 0, fish, bubbles: Vec::new(), plants, eels, crab, water, scene, terrain, scene_seed, rng }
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
    fn no_plant_or_vent_has_rock_just_above_its_root() {
        let world = world_of("docked");
        let (mut items, mut bad) = (0, Vec::new());
        for seed in 0..200u64 {
            let s = new_scene(&world, seed, 0);
            let t = &s.terrain;
            // A plant also needs ~3 mm of open water to either side of its stem.
            let roots = s.plants.iter().map(|p| (p.x, 3.0, "plant")).chain(s.scene.vents.iter().map(|&x| (x, 0.0, "vent")));
            for (x, side, what) in roots {
                items += 1;
                let g = t.ground(x);
                // Beside the stem only rock counts: sloping ground there is sand, not a wall.
                let hit = |dx: f64| {
                    (2..=20).any(|d| {
                        let y = g - f64::from(d) * 0.5;
                        if dx == 0.0 { t.solid(x, y) } else { t.wall(x + dx, y).is_some() }
                    })
                };
                if hit(0.0) || (side > 0.0 && (hit(-side) || hit(side))) {
                    bad.push(format!("seed {seed} {what} x {x:.1}"));
                }
            }
        }
        assert!(items > 1000, "{items}");
        // Skipping is for the rare dead end, not the rule: nearly every wanted item is still placed.
        let plants_wanted = ((shown_width(&world) / 80.0).round() as usize).clamp(3, 14) * 200;
        let vents: usize = (0..200u64).map(|s| new_scene(&world, s, 0).scene.vents.len()).sum();
        let wanted = plants_wanted + vents;
        assert!(items * 100 >= wanted * 95, "{items} of {wanted}");
        assert!(bad.is_empty(), "{} under rock, e.g. {:?}", bad.len(), &bad[..bad.len().min(5)]);
    }

    /// Where the props stand, written from the finished scene: pieces' footprints, boulders' ellipses
    /// and what each coral draws.
    fn prop_ranges(w: &World, sc: &Scene) -> Vec<(f64, f64, String)> {
        let k = |x: f64| w.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(x)).map(|s| s.art_scale()).fold(1.0, f64::max);
        let mut v: Vec<(f64, f64, String)> = sc.pieces.iter().map(|p| (p.x - p.footprint().0 / 2.0, p.x + p.footprint().0 / 2.0, format!("{:?}", p.kind))).collect();
        v.extend(sc.boulders.iter().map(|b| (b.x - b.rx * k(b.x), b.x + b.rx * k(b.x), "boulder".to_string())));
        v.extend(sc.corals.iter().map(|c| (c.x - c.bounds().left * k(c.x), c.x + c.bounds().right * k(c.x), format!("{:?} coral", c.kind))));
        v
    }

    #[test]
    fn plants_do_not_root_in_front_of_a_prop() {
        // A v1 plant's root cell is drawn over whatever stands there: a green speck on a hull.
        let (mut kept, seeds) = (0usize, 100u64);
        let wanted_each = |w: &World| ((shown_width(w) / 80.0).round() as usize).clamp(3, 14);
        for name in ["docked", "row3", "wide-right", "under-seam", "mobile", "lowres", "tiny"] {
            let world = world_of(name);
            let mut total = 0usize;
            for seed in 0..seeds {
                let s = new_scene(&world, seed, 0);
                let props = prop_ranges(&world, &s.scene);
                for p in &s.plants {
                    total += 1;
                    if let Some(r) = props.iter().find(|r| p.x >= r.0 && p.x <= r.1) {
                        panic!("{name} seed {seed}: plant root {:.1} inside {} {:.1}..{:.1}", p.x, r.2, r.0, r.1);
                    }
                }
            }
            if name == "docked" {
                kept = total * 100 / (wanted_each(&world) * seeds as usize);
            }
        }
        // Not many plants are lost for it (docked: at least 75% of the wanted ones are still placed).
        assert!(kept >= 75, "docked keeps only {kept}% of its plants");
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
