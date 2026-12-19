//! Where each resident lives and what it claims (spec 2, "Needs" and "Plan"). Pure: sim types only (pieces,
//! boulders, corals, vents, plants, fish and the terrain), never the renderer's geometry. Each kind draws from its
//! own lane, so a kind's choices move only when what it competes for moves.
use super::timeline::{steps, windows, Leg};
use super::{BabyPlan, Cleaner, Flounder, Ghost, Hermit, Lid, Move, Octopus, ResidentKind, Ring, Seahorses, Starfish};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::sim::floor_plan::FloorPlan;
use crate::sim::place::open_ground;
use crate::sim::reef::SAND_SKIRT;
use crate::sim::{Boulder, Fish, PieceKind, Plant, PlantKind, Scene, SEGMENT_STEPS};
use crate::terrain::Terrain;
use crate::world::World;

const STARFISH_LANE: u64 = 0xF15B_000A;
const SEAHORSE_LANE: u64 = 0xF15B_000B;
const LID_LANE: u64 = 0xF15B_000C;
const GHOST_LANE: u64 = 0xF15B_0010;
const RING_LANE: u64 = 0xF15B_0011;
const FLOUNDER_LANE: u64 = 0xF15B_0008;
const HERMIT_LANE: u64 = 0xF15B_000D;

/// Floor residents keep this far from a cliff, mm (a wall never reaches further, `WALL_MAX`).
const CLIFF_CLEAR: f64 = 45.0;
const _: () = assert!(CLIFF_CLEAR >= crate::terrain::WALL_MAX);
/// Floor the scene's things already stand on, grown a little: anemones are 25 mm wide; the eel colony's outer eels
/// lean out a few mm.
const ANEMONE_HALF: f64 = 12.5;
const EEL_PAD: f64 = 4.0;

/// Flounder (spec 2.1, tuned in phase 01: the spec's 36 mm / 4 mm / 50-150 mm fitted 1.5% of docked scenes): a
/// spot's width (the body is 22 cells, 31-33 mm), how even its ground is, how much open water it needs above, how
/// far a vent keeps from the spot and a kelp root from its middle (the eyes), and how far apart spots are (centre to
/// centre), mm.
pub(super) const SPOT: f64 = 32.0;
pub(super) const SPOT_VAR: f64 = 8.0;
const SPOT_UP: f64 = 20.0;
pub(super) const VENT_CLEAR: f64 = 6.0;
pub(super) const ROOT_CLEAR: f64 = 8.0;
pub(super) const SPOT_NEAR: f64 = 45.0;
pub(super) const SPOT_FAR: f64 = 250.0;
/// First spots tried before the flounder gives up (each a fresh chain).
const SPOT_TRIES: usize = 64;

/// Hermit crab (spec 2.6): its range, ground, speed (mm/s), pauses (s); the spare shell's inset from the range's end
/// and the room it keeps from the walking zone; swap chance and length; legs built at most.
const HERMIT_W: f64 = 70.0;
const HERMIT_VAR: f64 = 6.0;
const HERMIT_UP: f64 = 15.0;
const HERMIT_SPEED: f64 = 3.0;
const HERMIT_PAUSE: (f64, f64) = (5.0, 25.0);
const SPARE_INSET: f64 = 8.0;
pub(super) const SPARE_ROOM: f64 = 16.0;
const SWAP_CHANCE: f64 = 0.6;
const SWAP_SECS: f64 = 6.0;
const MAX_LEGS: usize = 300;

/// Starfish (spec 2.3): water kept above the boulder's top inside its screen, mm.
const STAR_ROOM: f64 = 8.0;

/// Seahorses (spec 2.4): where on the stem, and how much room a seahorse needs above and below that point and to the
/// side of the root (the stem sways `SWAY`), mm.
const AT: (f64, f64) = (0.4, 0.6);
const SEAHORSE_HALF_H: f64 = 9.0;
const SEAHORSE_SIDE: f64 = crate::sim::SWAY + 9.0;

/// A bubble ring is up to 10 cells wide and wobbles a cell: its vent's column keeps this much shown floor each side, mm.
const RING_HALF: f64 = 10.0;

/// What the picker reads, built once per pick.
pub(super) struct Ctx<'a> {
    pub world: &'a World,
    pub terrain: &'a Terrain,
    pub scene: &'a Scene,
    pub plants: &'a [Plant],
    // Read by the cleaner and the baby (task 4).
    #[allow(dead_code)]
    pub fish: &'a [Fish],
    pub seed: u64,
    /// Shown floor per screen, nothing reserved: which screen a span lies on.
    pub fresh: FloorPlan,
    /// The same with the pieces, reef clusters, anemones, eel colony and crab path reserved.
    pub floor: FloorPlan,
}

impl<'a> Ctx<'a> {
    pub fn new(world: &'a World, terrain: &'a Terrain, scene: &'a Scene, plants: &'a [Plant], fish: &'a [Fish], seed: u64) -> Ctx<'a> {
        let fresh = FloorPlan::new(world, terrain);
        let mut floor = fresh.clone();
        for p in &scene.pieces {
            let (a, b) = p.span();
            floor.reserve(a, b);
        }
        for &(a, b) in &scene.clusters {
            floor.reserve(a, b);
        }
        for &a in &scene.anemones {
            floor.reserve(a - ANEMONE_HALF, a + ANEMONE_HALF);
        }
        if let (Some(lo), Some(hi)) = (scene.eels.iter().copied().reduce(f64::min), scene.eels.iter().copied().reduce(f64::max)) {
            floor.reserve(lo - EEL_PAD, hi + EEL_PAD);
        }
        if let Some((a, b)) = scene.crab {
            floor.reserve(a, b);
        }
        Ctx { world, terrain, scene, plants, fish, seed, fresh, floor }
    }

    fn rng(&self, lane: u64) -> Rng {
        Rng::new(mix(self.seed, lane))
    }

    /// The screen that shows and owns all the floor of [x0, x1], if one does.
    pub fn screen_of(&self, x0: f64, x1: f64) -> Option<usize> {
        self.fresh.screen_of(x0, x1)
    }

    /// The index of the scene's piece of `kind` (a scene has at most one of each).
    fn piece(&self, kind: PieceKind) -> Option<usize> {
        self.scene.pieces.iter().position(|p| p.kind == kind)
    }

    /// The boulder's whole drawing (sand skirt included) lies on one screen's shown floor, with `room` mm of that
    /// screen's water over its top: that screen.
    fn boulder_screen(&self, b: &Boulder, room: f64) -> Option<usize> {
        let s = self.screen_of(b.x - b.rx - SAND_SKIRT, b.x + b.rx + SAND_SKIRT)?;
        let v = self.world.screens.get(s)?.visible;
        (b.base_y(self.terrain) - b.ry - room >= v.y).then_some(s)
    }
}

/// What residents have taken so far (spec 1, step 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Claims {
    pub chest: bool,
    pub hole: bool,
    pub porthole: bool,
    pub boulders: Vec<usize>,
    pub kelps: Vec<usize>,
    pub vents: Vec<usize>,
    pub fish: Vec<usize>,
    pub floor: Vec<(f64, f64)>,
}

impl Claims {
    pub fn add(&mut self, o: Claims) {
        self.chest |= o.chest;
        self.hole |= o.hole;
        self.porthole |= o.porthole;
        self.boulders.extend(o.boulders);
        self.kelps.extend(o.kelps);
        self.vents.extend(o.vents);
        self.fish.extend(o.fish);
        self.floor.extend(o.floor);
    }
}

/// One placed resident.
// Tasks 3 and 4 construct the other variants (the attribute goes in task 4).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Placed {
    Flounder(Flounder),
    Octopus(Octopus),
    Starfish(Starfish),
    Seahorses(Seahorses),
    Lid(Lid),
    Hermit(Hermit),
    Cleaner(Cleaner),
    Baby(BabyPlan),
    Ghost(Ghost),
    Ring(Ring),
}

/// Places `kind` against `claims`, with what it claims; None when the scene cannot hold it. Deterministic: the same
/// inputs give the same answer, so the picker can ask again after every pick.
pub(super) fn place(kind: ResidentKind, cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    match kind {
        ResidentKind::Starfish => starfish(cx, claims),
        ResidentKind::Seahorses => seahorses(cx, claims),
        ResidentKind::Lid => lid(cx, claims),
        ResidentKind::Ghost => ghost(cx, claims),
        ResidentKind::Ring => ring(cx, claims),
        ResidentKind::Flounder => flounder(cx, claims),
        ResidentKind::Hermit => hermit(cx, claims),
        // Placed by task 4.
        ResidentKind::Octopus | ResidentKind::Cleaner | ResidentKind::Baby => None,
    }
}

/// Uniform index into a list of `len` (> 0) with one draw.
fn index(rng: &mut Rng, len: usize) -> usize {
    ((rng.f64() * len as f64) as usize).min(len.saturating_sub(1))
}

fn starfish(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let bs = &cx.scene.boulders;
    // A boulder alone (no other leaning on it), so its crown is its own drawing.
    let ok = |i: usize, b: &Boulder| {
        !claims.boulders.contains(&i) && cx.boulder_screen(b, STAR_ROOM).is_some() && bs.iter().enumerate().all(|(k, o)| k == i || o.x + o.rx <= b.x - b.rx || o.x - o.rx >= b.x + b.rx)
    };
    let cands: Vec<usize> = bs.iter().enumerate().filter(|(i, b)| ok(*i, b)).map(|(i, _)| i).collect();
    if cands.is_empty() {
        return None;
    }
    let mut rng = cx.rng(STARFISH_LANE);
    let boulder = cands[index(&mut rng, cands.len())];
    let from_left = rng.f64() < 0.5;
    Some((Placed::Starfish(Starfish { boulder, from_left }), Claims { boulders: vec![boulder], ..Claims::default() }))
}

/// Kelp the seahorses can hold: its stem's 40-60% band lies in the visible rows of the screen that shows its root,
/// with room to the side for the sway, and it is not the advent tree.
fn seahorse_kelp(cx: &Ctx, p: &Plant) -> Option<usize> {
    if !matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp) {
        return None;
    }
    let s = cx.screen_of(p.x, p.x)?;
    let v = cx.world.screens.get(s)?.visible;
    let (hi, lo) = (p.base_y - AT.1 * p.height - SEAHORSE_HALF_H, p.base_y - AT.0 * p.height + SEAHORSE_HALF_H);
    let side = p.x - SEAHORSE_SIDE >= v.x && p.x + SEAHORSE_SIDE <= v.right();
    (hi >= v.y && lo <= v.bottom() && side).then_some(s)
}

fn seahorses(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let tree = crate::calendar::schedule::tree(cx.world, cx.plants);
    let big = cx.world.screens.iter().enumerate().filter(|(_, s)| !s.mirror).max_by(|a, b| (a.1.visible.w * a.1.visible.h).total_cmp(&(b.1.visible.w * b.1.visible.h))).map(|(i, _)| i);
    // (index, on the biggest screen, height): the biggest screen first, then the tallest, then the lowest index.
    let mut best: Option<(usize, bool, f64)> = None;
    for (i, p) in cx.plants.iter().enumerate() {
        if Some(i) == tree || claims.kelps.contains(&i) {
            continue;
        }
        let Some(s) = seahorse_kelp(cx, p) else { continue };
        let key = (Some(s) == big, p.height);
        if best.is_none_or(|(_, b, h)| key.0 && !b || key.0 == b && key.1 > h) {
            best = Some((i, key.0, key.1));
        }
    }
    let (plant, _, _) = best?;
    let mut rng = cx.rng(SEAHORSE_LANE);
    let at = rng.range(AT.0, AT.1);
    let turns = windows(&mut rng, (60.0, 180.0), (4.0, 8.0));
    Some((Placed::Seahorses(Seahorses { plant, at, turns }), Claims { kelps: vec![plant], ..Claims::default() }))
}

fn lid(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let piece = cx.piece(PieceKind::Chest).filter(|_| !claims.chest)?;
    let mut rng = cx.rng(LID_LANE);
    let burps = windows(&mut rng, (300.0, 720.0), (13.0, 13.0));
    Some((Placed::Lid(Lid { piece, burps }), Claims { chest: true, ..Claims::default() }))
}

fn ghost(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let piece = cx.piece(PieceKind::Wreck).filter(|_| !claims.porthole)?;
    let mut rng = cx.rng(GHOST_LANE);
    let glows = windows(&mut rng, (300.0, 720.0), (15.0, 30.0));
    Some((Placed::Ghost(Ghost { piece, glows }), Claims { porthole: true, ..Claims::default() }))
}

fn ring(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let free = |i: usize| !claims.vents.contains(&i) && cx.scene.vents.get(i).is_some_and(|&v| cx.screen_of(v - RING_HALF, v + RING_HALF).is_some());
    let floor: Vec<usize> = (0..cx.scene.vents.len()).filter(|&i| free(i) && !cx.scene.is_chest_vent(i)).collect();
    let chest: Vec<usize> = (0..cx.scene.vents.len()).filter(|&i| free(i) && cx.scene.is_chest_vent(i)).collect();
    let cands = if floor.is_empty() { chest } else { floor };
    if cands.is_empty() {
        return None;
    }
    let mut rng = cx.rng(RING_LANE);
    let vent = cands[index(&mut rng, cands.len())];
    let rings = windows(&mut rng, (180.0, 480.0), (12.0, 12.0));
    Some((Placed::Ring(Ring { vent, rings }), Claims { vents: vec![vent], ..Claims::default() }))
}

fn clear_of_cliffs(t: &Terrain, x0: f64, x1: f64) -> bool {
    !t.cliffs().iter().any(|c| c.x > x0 - CLIFF_CLEAR && c.x < x1 + CLIFF_CLEAR)
}

/// A point on the ground at `x`.
fn on_ground(t: &Terrain, x: f64) -> V2 {
    V2::new(x, t.ground(x))
}

fn flounder(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let t = cx.terrain;
    let mut plan = cx.floor.clone();
    for &v in &cx.scene.vents {
        plan.reserve(v - VENT_CLEAR, v + VENT_CLEAR);
    }
    for &(a, b) in &claims.floor {
        plan.reserve(a, b);
    }
    // Kelp and giant kelp roots stay clear of the eyes (the spot's middle); broad-leaf and tufts may stand by them.
    let roots: Vec<f64> = cx.plants.iter().filter(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)).map(|p| p.x).collect();
    let ok = |a: f64, b: f64| clear_of_cliffs(t, a, b) && open_ground(t, a, b, SPOT_UP, SPOT_VAR) && roots.iter().all(|&r| (r - (a + b) / 2.0).abs() >= ROOT_CLEAR);
    let spots: Vec<(usize, f64)> = plan.slots(SPOT, 0.0, None, &ok).into_iter().filter_map(|x0| Some((cx.screen_of(x0, x0 + SPOT)?, x0 + SPOT / 2.0))).collect();
    if spots.len() < 2 {
        return None;
    }
    let mut rng = cx.rng(FLOUNDER_LANE);
    let want = 2 + usize::from(rng.f64() < 0.5);
    let first = index(&mut rng, spots.len());
    for k in 0..spots.len().min(SPOT_TRIES) {
        let Some(&(s, x)) = spots.get((first + k) % spots.len()) else { break };
        let mut chain = vec![x];
        while chain.len() < want {
            let last = chain[chain.len() - 1];
            let next: Vec<f64> = spots
                .iter()
                .filter(|&&(o, y)| o == s && (y - last).abs() <= SPOT_FAR && chain.iter().all(|&c| (y - c).abs() >= SPOT_NEAR))
                .map(|&(_, y)| y)
                .collect();
            if next.is_empty() {
                break;
            }
            chain.push(next[index(&mut rng, next.len())]);
        }
        if chain.len() < 2 {
            continue;
        }
        let n = chain.len();
        let mut at = 0usize;
        let mut moves = Vec::new();
        for w in windows(&mut rng, (240.0, 600.0), (3.0, 3.0)) {
            let k = index(&mut rng, n - 1);
            let to = if k >= at { k + 1 } else { k };
            moves.push(Move { start_step: w.start_step, from: at as u8, to: to as u8 });
            at = to;
        }
        let floor = chain.iter().map(|&c| (c - SPOT / 2.0, c + SPOT / 2.0)).collect();
        return Some((Placed::Flounder(Flounder { spots: chain, moves }), Claims { floor, ..Claims::default() }));
    }
    None
}

fn hermit(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let t = cx.terrain;
    let mut plan = cx.floor.clone();
    for &(a, b) in &claims.floor {
        plan.reserve(a, b);
    }
    let ok = |a: f64, b: f64| clear_of_cliffs(t, a, b) && open_ground(t, a, b, HERMIT_UP, HERMIT_VAR);
    let slots = plan.slots(HERMIT_W, 0.0, None, &ok);
    if slots.is_empty() {
        return None;
    }
    let mut rng = cx.rng(HERMIT_LANE);
    let x0 = slots[index(&mut rng, slots.len())];
    let x1 = x0 + HERMIT_W;
    let spare_left = rng.f64() < 0.5;
    let spare_x = if spare_left { x0 + SPARE_INSET } else { x1 - SPARE_INSET };
    let (lo, hi) = if spare_left { (spare_x + SPARE_ROOM, x1 - SPARE_INSET) } else { (x0 + SPARE_INSET, spare_x - SPARE_ROOM) };
    let swaps = rng.f64() < SWAP_CHANCE;
    let swap_after = rng.range(SEGMENT_STEPS as f64 / 4.0, 3.0 * SEGMENT_STEPS as f64 / 4.0) as u64;
    let mut legs: Vec<Leg> = Vec::new();
    let mut swap = None;
    let mut here = on_ground(t, (lo + hi) / 2.0);
    let mut at = 0u64;
    while at < SEGMENT_STEPS && legs.len() + 2 <= MAX_LEGS {
        if swaps && swap.is_none() && at >= swap_after {
            let spare = on_ground(t, spare_x);
            let w = Leg::walk(at, here, spare, HERMIT_SPEED);
            let p = Leg::pause(w.end_step, spare, steps(SWAP_SECS));
            swap = Some(p.start_step);
            (at, here) = (p.end_step, spare);
            legs.extend([w, p]);
            continue;
        }
        let to = on_ground(t, rng.range(lo, hi));
        let w = Leg::walk(at, here, to, HERMIT_SPEED);
        let p = Leg::pause(w.end_step, to, steps(rng.range(HERMIT_PAUSE.0, HERMIT_PAUSE.1)));
        (at, here) = (p.end_step, to);
        legs.extend([w, p]);
    }
    let h = Hermit { x0, x1, legs, spare_x, swap };
    Some((Placed::Hermit(h), Claims { floor: vec![(x0, x1)], ..Claims::default() }))
}
