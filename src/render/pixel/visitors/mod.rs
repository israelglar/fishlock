//! The visitors' places in `compose`: which of them is drawn where among the layers of the tank.

mod boat;
mod bottle;
mod diver;
mod dolphins;
mod manta;
mod shade;
mod shark;
mod swordfish;

pub(super) use diver::{has_lid, window_on};

use super::canvas::Canvas;
use super::plants::Env;
use super::{turtle, whale};
use crate::sim::{boat_at, bottle_at, visitor_at, State, VisitorKind, DT};

/// Is a boat on its run? Only then does `under_boat` need the backdrop without shafts.
pub(super) fn boat_out(state: &State) -> bool {
    state.scene.visits.iter().any(|v| boat_at(v, &state.terrain, state.local_step).is_some())
}

/// The boat's shade on the bare backdrop; `plain` is that backdrop without its shafts.
pub(super) fn under_boat(c: &mut Canvas, e: &Env, state: &State, plain: &Canvas) {
    for v in &state.scene.visits {
        shade::draw(c, e, v, state.local_step, plain);
    }
}

/// The whale and the shark: the furthest things there are.
pub(super) fn behind_rocks(c: &mut Canvas, e: &Env, state: &State) {
    for v in &state.scene.visits {
        let Some(pos) = visitor_at(v, &state.terrain, state.local_step) else { continue };
        match v.kind {
            VisitorKind::Whale => whale::draw(c, e, pos, seconds(state, v.start_step), v.left_to_right),
            VisitorKind::Shark => shark::draw(c, e, pos, seconds(state, v.start_step), v.left_to_right),
            _ => {}
        }
    }
}

/// Right after `residents::after_details`: the chest's lid the diver holds up.
pub(super) fn after_details(c: &mut Canvas, e: &Env, state: &State) {
    diver::lid(c, e, state);
}

/// Right after `residents::after_crab`, before the tufts: the diver.
pub(super) fn after_crab(c: &mut Canvas, e: &Env, state: &State) {
    diver::draw(c, e, state);
}

/// Right after `elevens::halos`: the diver's gold glints.
pub(super) fn halos(c: &mut Canvas, e: &Env, state: &State) {
    diver::glints(c, e, state);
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
            VisitorKind::Whale | VisitorKind::Shark | VisitorKind::Bottle | VisitorKind::Boat | VisitorKind::Dolphins | VisitorKind::Diver => {}
        }
    }
}

/// The line of bubbles the swordfish leaves, the dolphins' trails and splashes, and the diver's breath.
pub(super) fn after_bubbles(c: &mut Canvas, e: &Env, state: &State) {
    for v in state.scene.visits.iter().filter(|v| v.kind == VisitorKind::Swordfish) {
        swordfish::line(c, e, v, state.local_step);
    }
    for v in &state.scene.visits {
        dolphins::trail(c, e, v, state.local_step);
    }
    diver::breath(c, e, state);
}

/// Seconds into a visit that began at `start_step`, on the 30 Hz clock.
fn seconds(state: &State, start_step: u64) -> f64 {
    state.local_step.saturating_sub(start_step) as f64 * DT
}
