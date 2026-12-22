//! The swordfish visitor and the line of bubbles it leaves.

use crate::geom::V2;
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::Visit;

/// Draws the swordfish whose centre is `pos` (mm).
pub(super) fn draw(_c: &mut Canvas, _e: &Env, _pos: V2, _left_to_right: bool) {}

/// Draws the bubbles of `visit` as they are at `local_step`; the terrain is `e.terrain`.
pub(super) fn line(_c: &mut Canvas, _e: &Env, _visit: &Visit, _local_step: u64) {}
