//! What a visitor that does not just cross the tank is doing at a step.

use super::place::BOTTLE_W;
use super::{Detail, Visit};
use crate::geom::V2;
use crate::sim::DT;
use crate::terrain::Terrain;
use std::f64::consts::TAU;

/// The bottle sinks at this speed, mm/s, swaying this far to each side, this often; the sway fades out over the
/// last `FADE` mm.
const SINK: f64 = 14.0;
const SWAY_MM: f64 = 5.0;
const SWAY_HZ: f64 = 0.25;
const FADE: f64 = 20.0;

/// The bottle at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottleAt {
    /// Its lowest point, on its middle column, mm.
    pub pos: V2,
    /// -1, 0 or 1: rocking with the sway.
    pub tilt: i8,
    pub lying: bool,
}

/// The y it rests at in column `x`: the lowest ground under it, so it never floats on a slope.
fn rest_y(terrain: &Terrain, x: f64) -> Option<f64> {
    terrain.ground_range(x - BOTTLE_W / 2.0, x + BOTTLE_W / 2.0).map(|(_, low)| low)
}

/// Steps it takes from the surface to the floor of column `x`.
pub(super) fn sink_steps(terrain: &Terrain, x: f64) -> Option<u64> {
    let n = ((rest_y(terrain, x)? - terrain.surface).max(0.0) / (SINK * DT)).ceil();
    n.is_finite().then_some(n as u64)
}

/// Where the visit's bottle is at `local_step`; None before the start and for other kinds.
pub fn bottle_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<BottleAt> {
    let Detail::Bottle { x } = visit.detail else { return None };
    let k = local_step.checked_sub(visit.start_step)?;
    let rest = rest_y(terrain, x)?;
    if k >= sink_steps(terrain, x)? {
        return Some(BottleAt { pos: V2::new(x, rest), tilt: 0, lying: true });
    }
    let t = k as f64 * DT;
    let y = (visit.y + SINK * t).min(rest);
    let fade = ((rest - y) / FADE).clamp(0.0, 1.0);
    let (sin, cos) = (TAU * SWAY_HZ * t).sin_cos();
    // Three levels of the way it is swaying.
    let tilt = (cos * fade).round() as i8;
    Some(BottleAt { pos: V2::new(x + SWAY_MM * fade * sin, y), tilt, lying: false })
}
