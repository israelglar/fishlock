//! The message in a bottle.

use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::BottleAt;

/// Draws the bottle whose lowest point, on its middle column, is `at.pos`.
pub(super) fn draw(_c: &mut Canvas, _e: &Env, _at: &BottleAt, _left_to_right: bool) {}
