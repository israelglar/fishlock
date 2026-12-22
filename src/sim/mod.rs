//! Pure deterministic tank. No X, no clock reads (except `now_ns`, used by callers), no HashMap.
mod bottom;
mod depth;
mod floor_plan;
mod heart;
mod jelly;
mod place;
mod plants;
mod population;
mod reef;
pub mod residents;
mod scene;
mod species;
mod steer;
mod step;
mod visitors;
mod water;

pub use bottom::{Crab, Eel};
pub use heart::{HeartRun, HEART_GATHER_STEPS, HEART_HOLD_STEPS};
pub use jelly::Jelly;
pub use place::{Piece, PieceKind, Scene};
pub use plants::{Plant, PlantKind, SWAY};
pub use reef::{Boulder, Bounds, Coral, CoralKind};
pub use residents::{Mode, Picks, ResidentKind, Residents};
use residents::{baby::Babies, cleaner::CleanRun};
pub use scene::new_scene;
use scene::new_scene_picked;
#[cfg(test)]
use scene::new_scene_with;
pub use species::Species;
pub(crate) use step::{POP_DEPTH, RISE_BASE, RISE_PER_SIZE};
pub use visitors::{anchor_window, boat_at, bottle_at, dive_starts, diver_at, dolphin_at, fear, forced as forced_visit, lid_window, shark_at, visitor_at, Anchor, BoatAt, BottleAt, Detail, DiverAt, DolphinAt, Visit, VisitorKind};

use crate::calendar::LocalClock;
use crate::geom::{RectMm, V2};
use crate::rng::Rng;
use crate::terrain::Terrain;
use crate::world::World;
use std::sync::Arc;
use water::Water;

pub const STEP_HZ: u64 = 30;
pub const DT: f64 = 1.0 / STEP_HZ as f64;
/// A clock that steps back by up to this much (1 s) inside a segment is ignored: the saver keeps its
/// state until the clock catches up, instead of replaying the segment from step 0.
pub const HOLD_BACK_STEPS: u64 = STEP_HZ;
/// 30 minutes of steps. Bounds fast-forward on every saver start.
pub const SEGMENT_STEPS: u64 = 30 * 60 * STEP_HZ;
/// Plants animate at 10 Hz.
pub const PLANT_DIV: u64 = STEP_HZ / 10;

#[derive(Clone, Debug)]
pub struct Fish {
    pub pos: V2,
    pub vel: V2,
    pub species: Species,
    /// 0 = swims alone, else the id (1..) of the school it belongs to.
    pub school: u16,
    pub len: f64,
    /// Which way it points and how far round it has turned: -1 (left) .. 1 (right). The renderer
    /// squashes the sprite by |facing| while it turns.
    pub facing: f64,
    /// Swim-frame offset, 0..9, so neighbours do not beat their tails together.
    pub phase: f64,
    /// This fish's own cruise speed, mm/s: its species' speed varied 0.85..1.15, so a school is not in lockstep.
    pub cruise: f64,
    /// Where it lives: it spawns inside and the steering keeps it inside.
    pub home: RectMm,
    /// Steps in a row it has been out of sight (behind a bezel or a piece); 0 once seen.
    pub hidden_steps: u32,
    /// Steering force of the last step, kept for the rules that read it.
    pub force: V2,
    /// The depth it likes in epoch `pref_epoch` (see `depth`); None for none. A cache of a pure function.
    pub pref: Option<f64>,
    pub pref_epoch: u64,
}

/// A home that holds everything: for fish placed by hand.
const UNBOUNDED: RectMm = RectMm { x: -1e6, y: -1e6, w: 2e6, h: 2e6 };

impl Fish {
    /// A loner of `species` at its species' cruise speed, with no home limit.
    pub fn new(species: Species, pos: V2, vel: V2) -> Fish {
        let sp = species.spec();
        let facing = if vel.x < 0.0 { -1.0 } else { 1.0 };
        Fish { pos, vel, species, school: 0, len: sp.len(), facing, phase: 0.0, cruise: sp.speed, home: UNBOUNDED, hidden_steps: 0, force: V2::ZERO, pref: None, pref_epoch: u64::MAX }
    }
}

#[derive(Clone, Debug)]
pub struct Bubble {
    /// Centre before the sideways wobble, which the renderer adds from `phase`.
    pub pos: V2,
    /// Drawn 1x1, 2x2 or 4x4 art pixels; the bigger, the faster it rises.
    pub size: u8,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub segment: u64,
    pub local_step: u64,
    pub fish: Vec<Fish>,
    pub bubbles: Vec<Bubble>,
    pub plants: Vec<Plant>,
    /// The eels of the colony, in `Scene::eels` order.
    pub eels: Vec<Eel>,
    pub crab: Option<Crab>,
    /// Jellyfish, moved on the 10 Hz plant tick.
    pub jellies: Vec<Jelly>,
    /// The birthday heart in progress (spec 3.4): None outside its window or when none formed.
    pub heart: Option<HeartRun>,
    /// The cleaner station's latest visit (spec 2.7), kept after it is over until the next one starts.
    pub cleaning: Option<CleanRun>,
    /// The baby fish and their parent's trail (spec 2.8).
    pub babies: Option<Babies>,
    /// What the steering rules look up: visible rects and the open-water table.
    water: Arc<Water>,
    /// Set pieces, reef and bottom animals: fixed for the whole segment, built once in `new_scene`.
    pub scene: Arc<Scene>,
    /// Solid boundary of this scene. Built once in `new_scene`, never rebuilt while stepping.
    pub terrain: Arc<Terrain>,
    /// Seed the terrain was built from: `mix(seed, segment)`.
    pub scene_seed: u64,
    rng: Rng,
}

/// Seeded shuffle (Fisher-Yates), bounded by the slice length. Shared by every placement step.
fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        v.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
    }
}

pub(crate) fn fnv(h: &mut u64, v: u64) {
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
    /// Seconds on the 10 Hz tick that plants, anemones, eels and far fish animate by, so a
    /// partial redraw and a full one agree and little of the canvas changes between ticks.
    pub fn plant_time(&self) -> f64 {
        self.plant_tick() as f64 * (PLANT_DIV as f64 * DT)
    }
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325;
        fnv(&mut h, self.segment);
        fnv(&mut h, self.scene_seed);
        fnv(&mut h, self.local_step);
        for f in &self.fish {
            for v in [f.pos.x, f.pos.y, f.vel.x, f.vel.y, f.facing, f.phase, f.len, f.cruise, f.force.x, f.force.y] {
                fnv(&mut h, v.to_bits());
            }
            for v in [f.home.x, f.home.y, f.home.w, f.home.h] {
                fnv(&mut h, v.to_bits());
            }
            fnv(&mut h, f.species as u64);
            fnv(&mut h, u64::from(f.school));
            fnv(&mut h, u64::from(f.hidden_steps));
            fnv(&mut h, f.pref.map_or(u64::MAX, f64::to_bits));
            fnv(&mut h, f.pref_epoch);
        }
        for b in &self.bubbles {
            fnv(&mut h, b.pos.x.to_bits());
            fnv(&mut h, b.pos.y.to_bits());
            fnv(&mut h, u64::from(b.size));
            fnv(&mut h, b.phase.to_bits());
        }
        for p in &self.plants {
            fnv(&mut h, p.kind as u64);
            for v in [p.x, p.base_y, p.height, p.phase] {
                fnv(&mut h, v.to_bits());
            }
            fnv(&mut h, u64::from(p.palette));
            fnv(&mut h, p.seed);
        }
        for e in &self.eels {
            for v in [e.x, e.base_y, e.height, e.out, e.phase] {
                fnv(&mut h, v.to_bits());
            }
        }
        if let Some(c) = &self.crab {
            fnv(&mut h, c.x.to_bits());
            fnv(&mut h, c.dir.to_bits());
            fnv(&mut h, u64::from(c.walking));
        }
        for j in &self.jellies {
            for v in [j.pos.x, j.pos.y, j.phase, j.xc, j.top, j.bottom] {
                fnv(&mut h, v.to_bits());
            }
            fnv(&mut h, u64::from(j.palette));
            fnv(&mut h, u64::from(j.deep));
        }
        if let Some(r) = &self.heart {
            fnv(&mut h, 0x4845_4152);
            fnv(&mut h, r.start_step);
            for v in [r.centre.x, r.centre.y, r.width] {
                fnv(&mut h, v.to_bits());
            }
            fnv(&mut h, r.spots.len() as u64);
            for &(i, p) in &r.spots {
                fnv(&mut h, i as u64);
                fnv(&mut h, p.x.to_bits());
                fnv(&mut h, p.y.to_bits());
            }
        }
        if let Some(r) = &self.cleaning {
            fnv(&mut h, 0x434C_4541);
            fnv(&mut h, r.visit as u64);
            fnv(&mut h, r.host as u64);
            fnv(&mut h, r.start_step);
            fnv(&mut h, r.stop.x.to_bits());
            fnv(&mut h, r.stop.y.to_bits());
            fnv(&mut h, r.arrived.unwrap_or(u64::MAX));
        }
        if let Some(b) = &self.babies {
            fnv(&mut h, 0x4241_4259);
            fnv(&mut h, b.parent as u64);
            fnv(&mut h, b.species as u64);
            fnv(&mut h, u64::from(b.count));
            fnv(&mut h, b.delay);
            fnv(&mut h, b.trail.len() as u64);
            for &(p, facing) in &b.trail {
                for v in [p.x, p.y, facing] {
                    fnv(&mut h, v.to_bits());
                }
            }
        }
        self.scene.hash_into(&mut h);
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
    /// Test hook: total fish, kept across segment changes.
    population: Option<usize>,
    clock: LocalClock,
    /// How every scene of this sim picks its residents (the saver's default: on, nothing forced).
    picks: Picks,
    pub state: State,
}

impl Sim {
    pub fn new(world: World, seed: u64, step: u64) -> Sim {
        Sim::with_population(world, seed, step, None)
    }

    pub fn with_population(world: World, seed: u64, step: u64, population: Option<usize>) -> Sim {
        Sim::build(world, seed, step, population, LocalClock::none(), Picks::default())
    }

    /// A sim whose scenes carry the calendar events of `clock` (the saver's; tests use `none`).
    pub fn with_clock(world: World, seed: u64, step: u64, clock: LocalClock) -> Sim {
        Sim::build(world, seed, step, None, clock, Picks::default())
    }

    /// A sim whose scenes pick their residents by `picks` (tests, `--resident`, `--no-residents`); the saver never forces.
    pub fn with_residents(world: World, seed: u64, step: u64, clock: LocalClock, picks: Picks) -> Sim {
        Sim::build(world, seed, step, None, clock, picks)
    }

    fn build(world: World, seed: u64, step: u64, population: Option<usize>, clock: LocalClock, picks: Picks) -> Sim {
        let state = new_scene_picked(&world, seed, step / SEGMENT_STEPS, population, &clock, &picks);
        let mut sim = Sim { world, seed, population, clock, picks, state };
        sim.advance_to(step);
        sim
    }

    /// A sim at the step where a visitor of `kind` is at `progress` (0..=1) of its visit (see `forced_visit`),
    /// the segment's own schedule replaced by that one visit; `min_step` or later. None when the tank cannot
    /// hold the kind. For `render-png --visitor`.
    pub fn with_forced_visit(world: World, seed: u64, min_step: u64, kind: VisitorKind, progress: f64) -> Option<Sim> {
        let mut sim = Sim::new(world.clone(), seed, 0);
        let (visit, step) = forced_visit(&world, &sim.state.terrain, &sim.state.scene, kind, progress, min_step)?;
        // Before advancing, so the tank lives through the visit.
        let mut scene = (*sim.state.scene).clone();
        scene.visits = vec![visit];
        sim.state.scene = Arc::new(scene);
        sim.advance_to(step);
        Some(sim)
    }

    /// Move to global `step`. Returns true if the scene was replaced (caller must redraw fully).
    ///
    /// A step back of at most `HOLD_BACK_STEPS` inside the same segment (an NTP slew, a small clock
    /// correction) changes nothing and returns false until the clock catches up: rebuilding would
    /// replay the segment from step 0 and force a full redraw. This is safe for agreement between
    /// savers because the state at a step is path-independent (the same seed and step give the same
    /// state however it was reached); a held saver is only up to one second ahead of the clock.
    pub fn advance_to(&mut self, step: u64) -> bool {
        let seg = step / SEGMENT_STEPS;
        let local = step % SEGMENT_STEPS;
        let mut reset = false;
        let back = self.state.local_step.saturating_sub(local);
        if seg == self.state.segment && back > 0 && back <= HOLD_BACK_STEPS {
            return false;
        }
        if seg != self.state.segment || local < self.state.local_step {
            self.state = new_scene_picked(&self.world, self.seed, seg, self.population, &self.clock, &self.picks);
            reset = true;
        }
        while self.state.local_step < local {
            step::step(&mut self.state);
        }
        reset
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn docked() -> World {
        let (m, c) = fixtures::by_name("docked").unwrap();
        World::build(&m, &c)
    }

    /// A moved fish, eel, crab, bubble or plant is a different state: nothing the sim keeps may
    /// be left out of `hash`, or the saver and a replay could drift apart unseen.
    #[test]
    fn every_field_of_the_state_is_in_the_hash() {
        let mut base = Sim::new(docked(), 1, 300).state;
        assert!(!base.fish.is_empty() && !base.bubbles.is_empty() && !base.plants.is_empty() && !base.eels.is_empty() && !base.jellies.is_empty());
        base.crab = Some(Crab { x: 100.0, dir: 1.0, walking: false });
        base.heart = Some(HeartRun { start_step: 10, centre: V2::new(300.0, 100.0), width: 90.0, spots: vec![(0, V2::new(290.0, 95.0))] });
        base.cleaning = Some(CleanRun { visit: 0, host: 0, start_step: 10, stop: V2::new(300.0, 100.0), arrived: Some(40) });
        base.babies = Some(Babies { parent: 0, species: Species::Tang, count: 1, delay: 30, trail: [(V2::new(300.0, 100.0), 1.0), (V2::new(301.0, 100.0), 1.0)].into() });
        let h0 = base.hash();
        let mut changes: Vec<(&str, Box<dyn Fn(&mut State)>)> = Vec::new();
        macro_rules! field {
            ($name:expr, |$s:ident| $e:expr) => {
                changes.push(($name, Box::new(|$s: &mut State| $e)));
            };
        }
        field!("fish.pos.x", |s| s.fish[0].pos.x += 1.0);
        field!("fish.pos.y", |s| s.fish[0].pos.y += 1.0);
        field!("fish.vel.x", |s| s.fish[0].vel.x += 1.0);
        field!("fish.vel.y", |s| s.fish[0].vel.y += 1.0);
        field!("fish.species", |s| s.fish[0].species = if s.fish[0].species == Species::Tang { Species::Tetra } else { Species::Tang });
        field!("fish.school", |s| s.fish[0].school += 1);
        field!("fish.len", |s| s.fish[0].len += 1.0);
        field!("fish.facing", |s| s.fish[0].facing += 0.5);
        field!("fish.phase", |s| s.fish[0].phase += 1.0);
        field!("fish.cruise", |s| s.fish[0].cruise += 1.0);
        field!("fish.home.x", |s| s.fish[0].home.x += 1.0);
        field!("fish.home.y", |s| s.fish[0].home.y += 1.0);
        field!("fish.home.w", |s| s.fish[0].home.w += 1.0);
        field!("fish.home.h", |s| s.fish[0].home.h += 1.0);
        field!("fish.hidden_steps", |s| s.fish[0].hidden_steps += 1);
        field!("fish.force.x", |s| s.fish[0].force.x += 1.0);
        field!("fish.force.y", |s| s.fish[0].force.y += 1.0);
        field!("fish.pref", |s| s.fish[0].pref = Some(s.fish[0].pref.unwrap_or(0.0) + 1.0));
        field!("fish.pref_epoch", |s| s.fish[0].pref_epoch ^= 1);
        field!("bubble.pos.x", |s| s.bubbles[0].pos.x += 1.0);
        field!("bubble.pos.y", |s| s.bubbles[0].pos.y += 1.0);
        field!("bubble.size", |s| s.bubbles[0].size += 1);
        field!("bubble.phase", |s| s.bubbles[0].phase += 1.0);
        field!("plant.kind", |s| s.plants[0].kind = if s.plants[0].kind == PlantKind::Tuft { PlantKind::Kelp } else { PlantKind::Tuft });
        field!("plant.x", |s| s.plants[0].x += 1.0);
        field!("plant.base_y", |s| s.plants[0].base_y += 1.0);
        field!("plant.height", |s| s.plants[0].height += 1.0);
        field!("plant.phase", |s| s.plants[0].phase += 1.0);
        field!("plant.palette", |s| s.plants[0].palette += 1);
        field!("plant.seed", |s| s.plants[0].seed ^= 1);
        field!("eel.x", |s| s.eels[0].x += 1.0);
        field!("eel.base_y", |s| s.eels[0].base_y += 1.0);
        field!("eel.height", |s| s.eels[0].height += 1.0);
        field!("eel.out", |s| s.eels[0].out -= 0.25);
        field!("eel.phase", |s| s.eels[0].phase += 1.0);
        field!("crab.x", |s| s.crab.as_mut().unwrap().x += 1.0);
        field!("crab.dir", |s| s.crab.as_mut().unwrap().dir = -1.0);
        field!("crab.walking", |s| s.crab.as_mut().unwrap().walking = true);
        field!("jelly.pos.x", |s| s.jellies[0].pos.x += 1.0);
        field!("jelly.pos.y", |s| s.jellies[0].pos.y += 1.0);
        field!("jelly.phase", |s| s.jellies[0].phase += 1.0);
        field!("jelly.palette", |s| s.jellies[0].palette += 1);
        field!("jelly.deep", |s| s.jellies[0].deep ^= true);
        field!("heart.start_step", |s| s.heart.as_mut().unwrap().start_step += 1);
        field!("heart.centre.x", |s| s.heart.as_mut().unwrap().centre.x += 1.0);
        field!("heart.centre.y", |s| s.heart.as_mut().unwrap().centre.y += 1.0);
        field!("heart.width", |s| s.heart.as_mut().unwrap().width += 1.0);
        field!("heart.spot.fish", |s| s.heart.as_mut().unwrap().spots[0].0 += 1);
        field!("heart.spot.x", |s| s.heart.as_mut().unwrap().spots[0].1.x += 1.0);
        field!("heart.spot.y", |s| s.heart.as_mut().unwrap().spots[0].1.y += 1.0);
        field!("heart.spots", |s| s.heart.as_mut().unwrap().spots.push((1, V2::new(310.0, 95.0))));
        field!("heart", |s| s.heart = None);
        field!("cleaning.visit", |s| s.cleaning.as_mut().unwrap().visit += 1);
        field!("cleaning.host", |s| s.cleaning.as_mut().unwrap().host += 1);
        field!("cleaning.start_step", |s| s.cleaning.as_mut().unwrap().start_step += 1);
        field!("cleaning.stop.x", |s| s.cleaning.as_mut().unwrap().stop.x += 1.0);
        field!("cleaning.stop.y", |s| s.cleaning.as_mut().unwrap().stop.y += 1.0);
        field!("cleaning.arrived", |s| s.cleaning.as_mut().unwrap().arrived = Some(41));
        field!("cleaning.arrived none", |s| s.cleaning.as_mut().unwrap().arrived = None);
        field!("cleaning", |s| s.cleaning = None);
        field!("babies.parent", |s| s.babies.as_mut().unwrap().parent += 1);
        field!("babies.species", |s| s.babies.as_mut().unwrap().species = Species::Idol);
        field!("babies.count", |s| s.babies.as_mut().unwrap().count += 1);
        field!("babies.delay", |s| s.babies.as_mut().unwrap().delay += 1);
        field!("babies.trail.x", |s| s.babies.as_mut().unwrap().trail[1].0.x += 1.0);
        field!("babies.trail.y", |s| s.babies.as_mut().unwrap().trail[1].0.y += 1.0);
        field!("babies.trail.facing", |s| s.babies.as_mut().unwrap().trail[1].1 -= 0.5);
        field!("babies.trail.len", |s| s.babies.as_mut().unwrap().trail.push_back((V2::ZERO, 1.0)));
        field!("babies", |s| s.babies = None);
        field!("jelly.xc", |s| s.jellies[0].xc += 1.0);
        field!("jelly.top", |s| s.jellies[0].top += 1.0);
        field!("jelly.bottom", |s| s.jellies[0].bottom += 1.0);
        for (name, change) in &changes {
            let mut s = base.clone();
            change(&mut s);
            assert_ne!(s.hash(), h0, "{name} is not in the state hash");
        }
    }

    #[test]
    fn step_index_math() {
        assert_eq!(step_index(0, 1_000_000_000), 30);
        assert_eq!(step_index(5, 0), 0);
        assert_eq!(step_index(1_000, 1_000 + 33_333_334), 1);
    }

    #[test]
    fn same_seed_same_state() {
        let w = docked();
        assert_eq!(Sim::new(w.clone(), 42, 5000).state.hash(), Sim::new(w, 42, 5000).state.hash());
    }

    #[test]
    fn different_seed_differs() {
        let w = docked();
        assert_ne!(Sim::new(w.clone(), 1, 100).state.hash(), Sim::new(w, 2, 100).state.hash());
    }

    #[test]
    fn fast_forward_equals_stepping_across_a_segment_boundary() {
        // Continuous stepping also switches to the new segment's scene at the boundary.
        let w = docked();
        let target = SEGMENT_STEPS + 300;
        let jumped = Sim::new(w.clone(), 9, target);
        let mut walked = Sim::new(w, 9, 0);
        for s in 1..=target {
            walked.advance_to(s);
        }
        assert_eq!(jumped.state.hash(), walked.state.hash());
    }

    #[test]
    fn segment_boundary_resets_scene() {
        let mut s = Sim::new(docked(), 1, SEGMENT_STEPS - 1);
        assert!(!s.advance_to(SEGMENT_STEPS - 1));
        assert!(s.advance_to(SEGMENT_STEPS));
        assert_eq!(s.state.segment, 1);
        assert_eq!(s.state.local_step, 0);
    }

    #[test]
    fn fish_count_scales_with_area() {
        // The swimmers' counts are pinned in population.rs; the residents come on top.
        let docked = Sim::new(docked(), 1, 0).state.fish.len();
        let (m, c) = fixtures::by_name("mobile").unwrap();
        let mobile = Sim::new(World::build(&m, &c), 1, 0).state.fish.len();
        assert!(docked > 4 * mobile, "docked {docked}, mobile {mobile}");
    }

    #[test]
    fn empty_world_makes_empty_scene() {
        let s = Sim::new(World::build(&[], &crate::config::Config::default()), 1, 100);
        assert_eq!(s.state.fish.len(), 0);
        assert!(s.state.plants.is_empty() && s.state.scene.vents.is_empty());
    }

    #[test]
    fn no_water_makes_empty_scene() {
        let m = crate::monitors::MonitorInfo { x: 0, y: 0, w_px: 100, h_px: 10, w_mm: 100.0, h_mm: 10.0, edid: None };
        let s = Sim::new(World::build(&[m], &crate::config::Config::default()), 1, 10);
        assert_eq!(s.state.fish.len(), 0);
    }

    /// A step back of more than `HOLD_BACK_STEPS` rebuilds the scene (the jump here is 200 steps; the
    /// old test jumped one step, which is now held, see the next test).
    #[test]
    fn advance_backwards_resets_to_same_state() {
        let w = docked();
        let mut s = Sim::new(w.clone(), 3, 0);
        s.advance_to(500);
        assert!(s.advance_to(300));
        assert_eq!(s.state.hash(), Sim::new(w, 3, 300).state.hash());
    }

    #[test]
    fn a_small_step_back_holds_the_state_until_the_clock_catches_up() {
        let w = docked();
        let mut s = Sim::new(w.clone(), 3, 0);
        s.advance_to(500);
        let held = s.state.hash();
        // Up to the limit: nothing new, state untouched.
        for back in [1, HOLD_BACK_STEPS] {
            assert!(!s.advance_to(500 - back), "{back} back must not report a rebuild");
            assert_eq!((s.state.local_step, s.state.hash()), (500, held));
        }
        // Still behind, then caught up: it steps on from where it is and agrees with a fresh replay.
        assert!(!s.advance_to(500));
        assert_eq!(s.state.hash(), held);
        assert!(!s.advance_to(520));
        assert_eq!(s.state.hash(), Sim::new(w.clone(), 3, 520).state.hash());
        // One past the limit rebuilds.
        assert!(s.advance_to(520 - HOLD_BACK_STEPS - 1));
        assert_eq!(s.state.local_step, 520 - HOLD_BACK_STEPS - 1);
        assert_eq!(s.state.hash(), Sim::new(w.clone(), 3, 520 - HOLD_BACK_STEPS - 1).state.hash());
        // A back step into the previous segment is always a rebuild.
        let mut s = Sim::new(w, 3, SEGMENT_STEPS + 2);
        assert!(s.advance_to(SEGMENT_STEPS - 1));
        assert_eq!(s.state.segment, 0);
    }
}

/// Helpers the scene tests share.
#[cfg(test)]
pub(crate) mod testkit {
    use super::*;
    use crate::fixtures;

    pub fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    /// One screen `w` x `h` mm of `px_w` pixels across, a few mm of bezel: for sizes no fixture has.
    pub fn sized_world(w: f64, h: f64, px_w: i32) -> World {
        use crate::geom::{RectMm, RectPx};
        let visible = RectMm { x: 0.0, y: 0.0, w, h };
        let outer = visible.grow(8.0, 8.0, 8.0, 8.0);
        let sc = crate::world::Screen { px: RectPx::new(0, 0, px_w, 1000), visible, outer, mirror: false };
        World { screens: vec![sc], surface: -8.0, x_min: outer.x, x_max: outer.right(), source: crate::layout::Source::Auto }
    }

    /// 1 mm columns that some screen owns and shows, as x of the column centre. Written from the
    /// terrain's and world's public API, not from `FloorPlan`.
    pub fn shown_floor(w: &World, t: &Terrain) -> Vec<f64> {
        let mut out = Vec::new();
        let mut x = w.x_min + 0.5;
        while x < w.x_max {
            let owned = w.screens.iter().filter(|s| !s.mirror).any(|s| {
                s.visible.x <= x && x < s.visible.right() && (w.floor(x) - (s.visible.bottom() - crate::world::GROUND_MM)).abs() < 1e-6
            });
            if owned && t.shown(x) {
                out.push(x);
            }
            x += 1.0;
        }
        out
    }

    /// x-ranges that the pieces, anemones, crab and eels take, from the finished scene alone.
    pub fn first_steps(sc: &Scene) -> Vec<(f64, f64)> {
        let mut v: Vec<(f64, f64)> = sc.pieces.iter().map(|p| (p.x - p.footprint().0 / 2.0, p.x + p.footprint().0 / 2.0)).collect();
        v.extend(sc.anemones.iter().map(|&a| (a - 12.5, a + 12.5)));
        v.extend(sc.crab);
        if let (Some(lo), Some(hi)) = (sc.eels.iter().cloned().reduce(f64::min), sc.eels.iter().cloned().reduce(f64::max)) {
            v.push((lo, hi));
        }
        v
    }

    /// Shown floor still free after the first three steps, mm (1 mm columns).
    pub fn free_floor(w: &World, t: &Terrain, sc: &Scene) -> f64 {
        let taken = first_steps(sc);
        shown_floor(w, t).iter().filter(|&&x| !taken.iter().any(|&(a, b)| x >= a && x < b)).count() as f64
    }
}
