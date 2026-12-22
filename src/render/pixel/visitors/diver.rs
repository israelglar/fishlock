//! The tiny diver and what he does to the chest.
use super::{Canvas, Env, State};

/// The chest's lid while he holds it open.
pub(super) fn lid(_c: &mut Canvas, _e: &Env, _state: &State) {}

/// The diver himself.
pub(super) fn draw(_c: &mut Canvas, _e: &Env, _state: &State) {}

/// The bubbles he breathes out.
pub(super) fn breath(_c: &mut Canvas, _e: &Env, _state: &State) {}

/// The gold glints over the open chest.
pub(super) fn glints(_c: &mut Canvas, _e: &Env, _state: &State) {}
