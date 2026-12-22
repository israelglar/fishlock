//! The manta ray visitor.

use crate::geom::V2;
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;

/// Draws the manta whose centre is `pos` (mm), `t` seconds into its crossing.
pub(super) fn draw(_c: &mut Canvas, _e: &Env, _pos: V2, _t: f64, _left_to_right: bool) {}
