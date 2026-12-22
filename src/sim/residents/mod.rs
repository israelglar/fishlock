//! Hidden residents (spec `2026-12-19-hidden-residents-design.md`): two or three small creatures per scene, picked
//! once per segment from what the scene can hold, each doing its special thing only now and then. A pure function of
//! the scene and its seed: never the date (it runs before the calendar), never `State::rng` (fish wander and bubbles
//! stay as they are). `Mode::Off` gives nothing and hashes nothing: the old tank.
pub mod acts;
pub mod baby;
pub mod cleaner;
mod place;
mod timeline;

pub use place::den_point;
pub use timeline::{leg_at, walk_at, windows, Leg, Walk, FIRST_STEP, LAST_STEP};

use self::place::{Claims, Ctx, Placed};
use super::{fnv, Fish, Plant, Scene, Species};
use crate::calendar::Window;
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::World;

const RESIDENT_LANE: u64 = 0xF15B_0007;

/// On: the saver and every ordinary constructor. Off: no residents at all (tests, cost comparisons, `--no-residents`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    On,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResidentKind {
    Flounder,
    Octopus,
    Starfish,
    Seahorses,
    Lid,
    Hermit,
    Cleaner,
    Baby,
    Ghost,
    Ring,
}

impl ResidentKind {
    pub const ALL: [ResidentKind; 10] = [
        ResidentKind::Flounder,
        ResidentKind::Octopus,
        ResidentKind::Starfish,
        ResidentKind::Seahorses,
        ResidentKind::Lid,
        ResidentKind::Hermit,
        ResidentKind::Cleaner,
        ResidentKind::Baby,
        ResidentKind::Ghost,
        ResidentKind::Ring,
    ];

    /// The CLI name.
    pub fn name(self) -> &'static str {
        match self {
            ResidentKind::Flounder => "flounder",
            ResidentKind::Octopus => "octopus",
            ResidentKind::Starfish => "starfish",
            ResidentKind::Seahorses => "seahorses",
            ResidentKind::Lid => "lid",
            ResidentKind::Hermit => "hermit",
            ResidentKind::Cleaner => "cleaner",
            ResidentKind::Baby => "baby",
            ResidentKind::Ghost => "ghost",
            ResidentKind::Ring => "ring",
        }
    }

    pub fn parse(s: &str) -> Option<ResidentKind> {
        ResidentKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// How a scene picks its residents. The default (on, nothing forced) is the saver's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picks {
    pub mode: Mode,
    /// Kinds placed first, in `ResidentKind` order, when the scene can hold them (`--resident`).
    pub force: Vec<ResidentKind>,
}

/// Flounder (spec 2.1): spot centres (mm) on one screen's floor, and its moves between them. Starts on spot 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Flounder {
    pub spots: Vec<f64>,
    pub moves: Vec<Move>,
}

/// A lift-off and glide from spot `from` to spot `to`; how long it takes follows the distance (`acts::glide_steps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub start_step: u64,
    pub from: u8,
    pub to: u8,
}

/// Where the octopus lives: the wreck's hole or the chest's lid crack (index into `Scene::pieces`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Den {
    Wreck(usize),
    Chest(usize),
}

/// Octopus (spec 2.2): when it peeks out, and at most one crawl to a rock and back.
#[derive(Clone, Debug, PartialEq)]
pub struct Octopus {
    pub den: Den,
    pub peeks: Vec<Window>,
    pub crawl: Option<Crawl>,
}

/// Den, down to `exit` on the ground, along the ground to the rock's flank at `target_x`, a pause, and back. The den's
/// piece leaves the sand at `sand_x`, between `exit` and the piece's edge: beyond it the octopus is on open sand.
#[derive(Clone, Debug, PartialEq)]
pub struct Crawl {
    pub exit: V2,
    pub sand_x: f64,
    pub target_x: f64,
    pub legs: Vec<Leg>,
}

/// Starfish (spec 2.3): crosses the crown of `boulder` (index into `Scene::boulders`) once a segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Starfish {
    pub boulder: usize,
    pub from_left: bool,
}

impl Starfish {
    /// How far across the crown it is at segment step `step`: 0 at the end it starts from, 1 at the other.
    pub fn progress(step: u64) -> f64 {
        (step as f64 / (super::SEGMENT_STEPS - 1) as f64).clamp(0.0, 1.0)
    }
}

/// Seahorse pair (spec 2.4) on kelp `plant` (index into `State::plants`) at `at` of its height.
#[derive(Clone, Debug, PartialEq)]
pub struct Seahorses {
    pub plant: usize,
    pub at: f64,
    pub turns: Vec<Window>,
}

/// Chest lid (spec 2.5): `piece` indexes `Scene::pieces`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lid {
    pub piece: usize,
    pub burps: Vec<Window>,
}

/// Hermit crab (spec 2.6): walks inside [x0, x1] by `legs` (they cover the whole segment); the spare shell lies at
/// `spare_x`; `swap` is the step it starts its 6 s shell swap there, if it swaps this segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Hermit {
    pub x0: f64,
    pub x1: f64,
    pub legs: Vec<Leg>,
    pub spare_x: f64,
    pub swap: Option<u64>,
}

/// Cleaner station (spec 2.7): the host (index into `State::fish`, of `species`) stops at `stop` over `boulder`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cleaner {
    pub boulder: usize,
    pub stop: V2,
    pub host: usize,
    pub species: Species,
    pub visits: Vec<Window>,
}

/// Baby fish (spec 2.8): `count` babies follow `parent` (index into `State::fish`, of `species`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BabyPlan {
    pub parent: usize,
    pub species: Species,
    pub count: u8,
}

/// Ghost light (spec 2.9) in the wreck `piece`'s `GHOST_PORTHOLE`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    pub piece: usize,
    pub glows: Vec<Window>,
}

/// Bubble ring (spec 2.10) from vent `vent` (index into `Scene::vents`).
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub vent: usize,
    pub rings: Vec<Window>,
}

/// The residents of one scene: at most one of each kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residents {
    pub flounder: Option<Flounder>,
    pub octopus: Option<Octopus>,
    pub starfish: Option<Starfish>,
    pub seahorses: Option<Seahorses>,
    pub lid: Option<Lid>,
    pub hermit: Option<Hermit>,
    pub cleaner: Option<Cleaner>,
    pub baby: Option<BabyPlan>,
    pub ghost: Option<Ghost>,
    pub ring: Option<Ring>,
}

impl Residents {
    pub fn has(&self, k: ResidentKind) -> bool {
        match k {
            ResidentKind::Flounder => self.flounder.is_some(),
            ResidentKind::Octopus => self.octopus.is_some(),
            ResidentKind::Starfish => self.starfish.is_some(),
            ResidentKind::Seahorses => self.seahorses.is_some(),
            ResidentKind::Lid => self.lid.is_some(),
            ResidentKind::Hermit => self.hermit.is_some(),
            ResidentKind::Cleaner => self.cleaner.is_some(),
            ResidentKind::Baby => self.baby.is_some(),
            ResidentKind::Ghost => self.ghost.is_some(),
            ResidentKind::Ring => self.ring.is_some(),
        }
    }

    /// The kinds present, in `ResidentKind` order.
    pub fn kinds(&self) -> Vec<ResidentKind> {
        ResidentKind::ALL.into_iter().filter(|&k| self.has(k)).collect()
    }

    fn set(&mut self, p: Placed) {
        match p {
            Placed::Flounder(r) => self.flounder = Some(r),
            Placed::Octopus(r) => self.octopus = Some(r),
            Placed::Starfish(r) => self.starfish = Some(r),
            Placed::Seahorses(r) => self.seahorses = Some(r),
            Placed::Lid(r) => self.lid = Some(r),
            Placed::Hermit(r) => self.hermit = Some(r),
            Placed::Cleaner(r) => self.cleaner = Some(r),
            Placed::Baby(r) => self.baby = Some(r),
            Placed::Ghost(r) => self.ghost = Some(r),
            Placed::Ring(r) => self.ring = Some(r),
        }
    }

    /// Folds every field into a `State::hash`. Like `Events`, nothing at all when empty, so `Mode::Off` hashes as the
    /// old tank; each present kind writes a tag of its own, then its fields.
    pub fn hash_into(&self, h: &mut u64) {
        let f = |h: &mut u64, v: f64| fnv(h, v.to_bits());
        if let Some(r) = &self.flounder {
            fnv(h, 0x5245_0001);
            fnv(h, r.spots.len() as u64);
            for &s in &r.spots {
                f(h, s);
            }
            fnv(h, r.moves.len() as u64);
            for m in &r.moves {
                fnv(h, m.start_step);
                fnv(h, u64::from(m.from));
                fnv(h, u64::from(m.to));
            }
        }
        if let Some(r) = &self.octopus {
            fnv(h, 0x5245_0002);
            let (tag, i) = match r.den {
                Den::Wreck(i) => (1, i),
                Den::Chest(i) => (2, i),
            };
            fnv(h, tag);
            fnv(h, i as u64);
            hash_windows(h, &r.peeks);
            match &r.crawl {
                Some(c) => {
                    fnv(h, 1);
                    f(h, c.exit.x);
                    f(h, c.exit.y);
                    f(h, c.sand_x);
                    f(h, c.target_x);
                    hash_legs(h, &c.legs);
                }
                None => fnv(h, 0),
            }
        }
        if let Some(r) = &self.starfish {
            fnv(h, 0x5245_0003);
            fnv(h, r.boulder as u64);
            fnv(h, u64::from(r.from_left));
        }
        if let Some(r) = &self.seahorses {
            fnv(h, 0x5245_0004);
            fnv(h, r.plant as u64);
            f(h, r.at);
            hash_windows(h, &r.turns);
        }
        if let Some(r) = &self.lid {
            fnv(h, 0x5245_0005);
            fnv(h, r.piece as u64);
            hash_windows(h, &r.burps);
        }
        if let Some(r) = &self.hermit {
            fnv(h, 0x5245_0006);
            for v in [r.x0, r.x1, r.spare_x] {
                f(h, v);
            }
            hash_legs(h, &r.legs);
            fnv(h, r.swap.unwrap_or(u64::MAX));
        }
        if let Some(r) = &self.cleaner {
            fnv(h, 0x5245_0007);
            fnv(h, r.boulder as u64);
            f(h, r.stop.x);
            f(h, r.stop.y);
            fnv(h, r.host as u64);
            fnv(h, r.species as u64);
            hash_windows(h, &r.visits);
        }
        if let Some(r) = &self.baby {
            fnv(h, 0x5245_0008);
            fnv(h, r.parent as u64);
            fnv(h, r.species as u64);
            fnv(h, u64::from(r.count));
        }
        if let Some(r) = &self.ghost {
            fnv(h, 0x5245_0009);
            fnv(h, r.piece as u64);
            hash_windows(h, &r.glows);
        }
        if let Some(r) = &self.ring {
            fnv(h, 0x5245_000A);
            fnv(h, r.vent as u64);
            hash_windows(h, &r.rings);
        }
    }
}

fn hash_windows(h: &mut u64, ws: &[Window]) {
    fnv(h, ws.len() as u64);
    for w in ws {
        fnv(h, w.start_step);
        fnv(h, w.end_step);
    }
}

fn hash_legs(h: &mut u64, legs: &[Leg]) {
    fnv(h, legs.len() as u64);
    for l in legs {
        fnv(h, l.start_step);
        fnv(h, l.end_step);
        for v in [l.from.x, l.from.y, l.to.x, l.to.y] {
            fnv(h, v.to_bits());
        }
    }
}

/// The residents of a scene (spec 1, "Picking"). Called once per segment from `new_scene`, after plants, fish and
/// bottom animals and before the calendar.
#[allow(clippy::too_many_arguments)]
pub fn pick(mode: Mode, force: &[ResidentKind], world: &World, terrain: &Terrain, scene: &Scene, plants: &[Plant], fish: &[Fish], scene_seed: u64) -> Residents {
    pick_with_claims(mode, force, world, terrain, scene, plants, fish, scene_seed).0
}

/// `pick`, with the claims it ended with and the `n` it drew (for the tests).
#[allow(clippy::too_many_arguments)]
fn pick_with_claims(mode: Mode, force: &[ResidentKind], world: &World, terrain: &Terrain, scene: &Scene, plants: &[Plant], fish: &[Fish], scene_seed: u64) -> (Residents, Claims, usize) {
    let mut res = Residents::default();
    let mut claims = Claims::default();
    if mode == Mode::Off {
        return (res, claims, 0);
    }
    let mut rng = Rng::new(mix(scene_seed, RESIDENT_LANE));
    let n = 2 + usize::from(rng.f64() < 0.5);
    let cx = Ctx::new(world, terrain, scene, plants, fish, scene_seed);
    let mut placed = 0;
    for kind in ResidentKind::ALL.into_iter().filter(|k| force.contains(k)) {
        if let Some((p, c)) = place::place(kind, &cx, &claims) {
            res.set(p);
            claims.add(c);
            placed += 1;
        }
    }
    // Each round places one kind or stops, and a placed kind is never offered again: at most 10 rounds.
    while placed < n {
        let mut options: Vec<(Placed, Claims)> = ResidentKind::ALL.into_iter().filter(|&k| !res.has(k)).filter_map(|k| place::place(k, &cx, &claims)).collect();
        if options.is_empty() {
            break;
        }
        let i = ((rng.f64() * options.len() as f64) as usize).min(options.len() - 1);
        let (p, c) = options.swap_remove(i);
        res.set(p);
        claims.add(c);
        placed += 1;
    }
    (res, claims, n)
}

#[cfg(test)]
mod tests;
