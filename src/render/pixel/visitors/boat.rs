//! The boat seen from below: its hull, the anchor on its chain and the sand it raises.

use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::Visit;

/// Hull, chain, anchor and sand; nothing for a visit of another kind.
pub(super) fn draw(_c: &mut Canvas, _e: &Env, _visit: &Visit, _local_step: u64, _scene_seed: u64) {}
