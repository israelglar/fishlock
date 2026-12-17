//! The animals on the floor: eels that duck into their burrows when a fish comes close, and a
//! crab that walks back and forth. Where they stand is the scene's (`Scene::eels`, `Scene::crab`);
//! this is how they move.

use super::{Fish, DT};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::ART_MM;

const BOTTOM_LANE: u64 = 0xF15B_0003;
/// An eel retracts while a fish is this close to its body at full length, mm.
const SCARE_MM: f64 = 30.0;
/// Share of its height an eel shows: it shrinks 3 per second when scared, grows 0.5 otherwise.
const OUT_MIN: f64 = 0.12;
const SHRINK: f64 = 3.0;
const GROW: f64 = 0.5;
const CRAB_SPEED: f64 = 10.5;
/// The crab's half width: its body stays this far inside its range, mm.
const CRAB_HALF_W: f64 = 12.0;

#[derive(Clone, Debug)]
pub struct Eel {
    pub x: f64,
    pub base_y: f64,
    /// Full length, mm.
    pub height: f64,
    /// Share of `height` showing, `OUT_MIN..=1`.
    pub out: f64,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct Crab {
    pub x: f64,
    /// -1 walking left, 1 right.
    pub dir: f64,
    /// Moved in the last step: the renderer flips its legs only then.
    pub walking: bool,
}

/// The eels of a fresh scene, then the crab, from an RNG lane of their own.
pub fn spawn(t: &Terrain, eel_xs: &[f64], crab: Option<(f64, f64)>, scene_seed: u64) -> (Vec<Eel>, Option<Crab>) {
    let mut rng = Rng::new(mix(scene_seed, BOTTOM_LANE));
    let eels = eel_xs
        .iter()
        .map(|&x| Eel {
            x,
            base_y: t.ground(x),
            height: rng.range(11.0, 17.0) * ART_MM,
            out: 1.0,
            phase: rng.range(0.0, std::f64::consts::TAU),
        })
        .collect();
    let crab = crab.map(|(lo, hi)| {
        let (a, b) = (lo + CRAB_HALF_W, hi - CRAB_HALF_W);
        let x = if b > a { rng.range(a, b) } else { (lo + hi) / 2.0 };
        Crab { x, dir: if rng.f64() < 0.5 { -1.0 } else { 1.0 }, walking: false }
    });
    (eels, crab)
}

/// Distance from a point to the vertical line an eel stands on, mm.
fn gap(e: &Eel, p: V2) -> f64 {
    let top = e.base_y - e.height;
    let dy = if p.y < top { top - p.y } else { (p.y - e.base_y).max(0.0) };
    (e.x - p.x).hypot(dy)
}

/// Eels grow or shrink over `dt` seconds. Called at the force rate with the held result in `out`.
pub fn step_eels(eels: &mut [Eel], fish: &[Fish], dt: f64) {
    for e in eels {
        let scared = fish.iter().any(|f| gap(e, f.pos) < SCARE_MM);
        e.out = (e.out + if scared { -SHRINK } else { GROW } * dt).clamp(OUT_MIN, 1.0);
    }
}

/// Walks at 10.5 mm/s while sin(0.7 t) is positive, pauses otherwise, turns at the ends of
/// `range` (kept `CRAB_HALF_W` inside).
pub fn step_crab(crab: &mut Crab, range: (f64, f64), t: f64) {
    let (a, b) = (range.0 + CRAB_HALF_W, range.1 - CRAB_HALF_W);
    crab.walking = (t * 0.7).sin() > 0.0 && b > a;
    if !crab.walking {
        return;
    }
    crab.x += crab.dir * CRAB_SPEED * DT;
    if crab.x >= b {
        (crab.x, crab.dir) = (b, -1.0);
    } else if crab.x <= a {
        (crab.x, crab.dir) = (a, 1.0);
    }
}
