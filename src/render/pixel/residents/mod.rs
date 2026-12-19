//! The hidden residents on the canvas (spec 2026-12-19-hidden-residents). Every position comes from the
//! scene's plan and the step, so an incremental frame equals a full redraw. Hooks slot into `compose`'s order
//! (spec 3.1); later tasks and phases add the others.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::Env;
use crate::sim::State;

mod ghost;

#[cfg(test)]
use ghost::GHOST_PORTHOLE;

/// Right after `elevens::details`: the ghost's glass (fish and plants pass in front of it).
pub(super) fn after_details(c: &mut Canvas, e: &Env, state: &State) {
    ghost::glass(c, e, state);
}

/// With the other halos, last: the ghost light's halo.
pub(super) fn after_halos(c: &mut Canvas, e: &Env, state: &State) {
    ghost::halo(c, e, state);
}

/// Is an 11:11 window on? The calendar's detail wins on its piece for that minute (spec 3.1).
fn elevens_on(state: &State) -> bool {
    state.scene.events.elevens.iter().any(|w| w.contains(state.local_step))
}

#[cfg(test)]
mod tests;
