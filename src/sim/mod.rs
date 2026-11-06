//! Pure deterministic tank. No X, no clock reads (except `now_ns`, used by callers), no HashMap.
mod scene;
mod step;

pub use scene::{new_scene, Species, SPECIES};

use crate::geom::V2;
use crate::rng::Rng;
use crate::world::World;

pub const STEP_HZ: u64 = 30;
pub const DT: f64 = 1.0 / STEP_HZ as f64;
/// 30 minutes of steps. Bounds fast-forward on every saver start.
pub const SEGMENT_STEPS: u64 = 30 * 60 * STEP_HZ;
/// Plants animate at 10 Hz.
pub const PLANT_DIV: u64 = STEP_HZ / 10;

#[derive(Clone, Debug)]
pub struct Fish {
    pub pos: V2,
    pub vel: V2,
    pub species: u8,
    pub school: u8,
    pub len: f64,
}

#[derive(Clone, Debug)]
pub struct Bubble {
    pub pos: V2,
    pub r: f64,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct Plant {
    pub x: f64,
    pub base_y: f64,
    pub height: f64,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub segment: u64,
    pub local_step: u64,
    pub fish: Vec<Fish>,
    pub bubbles: Vec<Bubble>,
    pub plants: Vec<Plant>,
    pub vents: Vec<f64>,
    rng: Rng,
}

fn fnv(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0100_0000_01b3);
    }
}

impl State {
    pub fn time(&self) -> f64 {
        self.local_step as f64 * DT
    }
    pub fn plant_tick(&self) -> u64 {
        self.local_step / PLANT_DIV
    }
    /// Sway factor, quantised to the 10 Hz tick so partial and full redraws agree.
    pub fn plant_sway(&self, p: &Plant) -> f64 {
        let t = self.plant_tick() as f64 * (PLANT_DIV as f64 * DT);
        0.25 * (t * 0.9 + p.phase).sin()
    }
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325;
        fnv(&mut h, self.segment);
        fnv(&mut h, self.local_step);
        for f in &self.fish {
            for v in [f.pos.x, f.pos.y, f.vel.x, f.vel.y] {
                fnv(&mut h, v.to_bits());
            }
        }
        for b in &self.bubbles {
            fnv(&mut h, b.pos.x.to_bits());
            fnv(&mut h, b.pos.y.to_bits());
        }
        for p in &self.plants {
            fnv(&mut h, p.x.to_bits());
        }
        h
    }
}

/// Global step index for wall-clock time `now_ns` (exact integer math).
pub fn step_index(epoch_ns: u64, now_ns: u64) -> u64 {
    (now_ns.saturating_sub(epoch_ns) as u128 * STEP_HZ as u128 / 1_000_000_000) as u64
}

pub fn now_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

pub struct Sim {
    world: World,
    seed: u64,
    pub state: State,
}

impl Sim {
    pub fn new(world: World, seed: u64, step: u64) -> Sim {
        let state = new_scene(&world, seed, step / SEGMENT_STEPS);
        let mut sim = Sim { world, seed, state };
        sim.advance_to(step);
        sim
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Move to global `step`. Returns true if the scene was replaced (caller must redraw fully).
    pub fn advance_to(&mut self, step: u64) -> bool {
        let seg = step / SEGMENT_STEPS;
        let local = step % SEGMENT_STEPS;
        let mut reset = false;
        if seg != self.state.segment || local < self.state.local_step {
            self.state = new_scene(&self.world, self.seed, seg);
            reset = true;
        }
        while self.state.local_step < local {
            step::step(&self.world, &mut self.state);
        }
        reset
    }
}
