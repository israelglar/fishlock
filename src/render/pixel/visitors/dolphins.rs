//! The pod of dolphins: their bodies, and the bubbles and splashes they leave.

use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::Visit;

/// The bodies; nothing for a visit of another kind.
pub(super) fn draw(_c: &mut Canvas, _e: &Env, _visit: &Visit, _local_step: u64) {}

/// Bubbles and splashes; nothing for a visit of another kind.
pub(super) fn trail(_c: &mut Canvas, _e: &Env, _visit: &Visit, _local_step: u64) {}
