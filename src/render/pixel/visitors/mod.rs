//! The visitors' places in `compose`: which of them is drawn where among the layers of the tank.

mod boat;
mod bottle;
mod dolphins;
mod manta;
mod swordfish;

use super::canvas::Canvas;
use super::plants::Env;
use super::{turtle, whale};
use crate::sim::{bottle_at, visitor_at, State, VisitorKind, DT};

/// The whale: the furthest thing there is.
pub(super) fn behind_rocks(c: &mut Canvas, e: &Env, state: &State) {
    for v in state.scene.visits.iter().filter(|v| v.kind == VisitorKind::Whale) {
        if let Some(pos) = visitor_at(v, &state.terrain, state.local_step) {
            whale::draw(c, e, pos, seconds(state, v.start_step), v.left_to_right);
        }
    }
}

/// In front of kelp and rocks, behind fish, crab and tufts.
pub(super) fn behind_fish(c: &mut Canvas, e: &Env, state: &State) {
    for v in &state.scene.visits {
        boat::draw(c, e, v, state.local_step, state.scene_seed);
        dolphins::draw(c, e, v, state.local_step);
        if let Some(at) = bottle_at(v, &state.terrain, state.local_step) {
            bottle::draw(c, e, &at, v.left_to_right);
        }
        let Some(pos) = visitor_at(v, &state.terrain, state.local_step) else { continue };
        match v.kind {
            VisitorKind::Turtle => turtle::draw(c, e, pos, seconds(state, v.start_step), v.left_to_right),
            VisitorKind::Manta => manta::draw(c, e, pos, seconds(state, v.start_step), v.left_to_right),
            VisitorKind::Swordfish => swordfish::draw(c, e, pos, v.left_to_right),
            VisitorKind::Whale | VisitorKind::Bottle | VisitorKind::Boat | VisitorKind::Dolphins => {}
        }
    }
}

/// The line of bubbles the swordfish leaves, and the dolphins' trails and splashes.
pub(super) fn after_bubbles(c: &mut Canvas, e: &Env, state: &State) {
    for v in state.scene.visits.iter().filter(|v| v.kind == VisitorKind::Swordfish) {
        swordfish::line(c, e, v, state.local_step);
    }
    for v in &state.scene.visits {
        dolphins::trail(c, e, v, state.local_step);
    }
}

/// Seconds into a visit that began at `start_step`, on the 30 Hz clock.
fn seconds(state: &State, start_step: u64) -> f64 {
    state.local_step.saturating_sub(start_step) as f64 * DT
}
