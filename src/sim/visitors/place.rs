//! Where a visitor that does not just cross fits in the scene.

use crate::sim::floor_plan::{distinct, FloorPlan};
use crate::sim::place::open_ground;
use crate::sim::Scene;
use crate::terrain::Terrain;
use crate::world::World;

/// Floor a lying bottle takes, mm.
pub(super) const BOTTLE_W: f64 = 30.0;
/// A vent keeps this far from it, and its ground varies at most this much, mm.
const VENT_CLEAR: f64 = 10.0;
const BOTTLE_VAR: f64 = 6.0;

/// The column (mm) the bottle sinks in: one of the slots of free floor with open water up to the surface, picked
/// by a roll in 0..1. None when there is none.
pub(super) fn bottle_column(world: &World, terrain: &Terrain, scene: &Scene, roll: f64) -> Option<f64> {
    let mut plan = FloorPlan::new(world, terrain);
    plan.reserve_scene(scene);
    // The vents first: `open_ground` is the costly test.
    let ok = |a: f64, b: f64| {
        scene.vents.iter().all(|&v| v < a - VENT_CLEAR || v > b + VENT_CLEAR)
            && terrain.ground_range(a, b).is_some_and(|(_, low)| low > terrain.surface && open_ground(terrain, a, b, low - terrain.surface, BOTTLE_VAR))
    };
    let slots = distinct(plan.slots(BOTTLE_W, 0.0, None, &ok));
    let i = ((roll * slots.len() as f64) as usize).min(slots.len().checked_sub(1)?);
    Some(slots[i] + BOTTLE_W / 2.0)
}
