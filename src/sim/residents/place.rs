//! Where each resident lives and what it claims (spec 2, "Needs" and "Plan"). Pure: sim types only (pieces,
//! boulders, corals, vents, plants, fish and the terrain), never the renderer's geometry. Each kind draws from its
//! own lane, so a kind's choices move only when what it competes for moves.
use super::timeline::{steps, windows, Leg, FIRST_STEP, LAST_STEP};
use super::{BabyPlan, Cleaner, Crawl, Den, Flounder, Ghost, Hermit, Lid, Move, Octopus, ResidentKind, Ring, Seahorses, Starfish};
use crate::calendar::Window;
use crate::geom::{RectMm, V2};
use crate::rng::{mix, Rng};
use crate::sim::floor_plan::FloorPlan;
use crate::sim::place::{open_ground, BOW};
use crate::sim::reef::SAND_SKIRT;
use crate::sim::{Boulder, Fish, Piece, PieceKind, Plant, PlantKind, Scene, Species, SEGMENT_STEPS};
use crate::terrain::Terrain;
use crate::world::{World, ART_MM};

const STARFISH_LANE: u64 = 0xF15B_000A;
const OCTOPUS_LANE: u64 = 0xF15B_0009;
const CLEANER_LANE: u64 = 0xF15B_000E;
const BABY_LANE: u64 = 0xF15B_000F;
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

/// Hermit crab (spec 2.6): its range, ground, speed (mm/s), pauses (s); the room the spare shell keeps from the walking
/// zone; swap chance and length; legs built at most.
const HERMIT_W: f64 = 70.0;
const HERMIT_VAR: f64 = 6.0;
const HERMIT_UP: f64 = 15.0;
const HERMIT_SPEED: f64 = 3.0;
const HERMIT_PAUSE: (f64, f64) = (5.0, 25.0);
/// The spare shell's middle from the range's end: room for the shell the crab takes, `acts::SPARE_SIDE` beyond it.
pub(super) const SPARE_INSET: f64 = 17.5;
/// The walking zone's other end from the range's end.
const END_INSET: f64 = 8.0;
pub(super) const SPARE_ROOM: f64 = 16.0;
const SWAP_CHANCE: f64 = 0.6;
pub(super) const SWAP_SECS: f64 = 6.0;
const MAX_LEGS: usize = 300;

/// Octopus (spec 2.2). The wreck's hole: mm from the footprint centre (towards the stern, i.e. left when unflipped)
/// and above the ground at the centre, measured from `wreck.rs`'s hull walk (centroid of the `hole < 0.95` cells at
/// local cell (-4.7, -12.8), the anchor 2 rows under the ground). The chest's crack is this far above the ground.
const WRECK_HOLE: (f64, f64) = (-7.0, 16.0);
const CHEST_DEN_UP: f64 = 24.0;
/// Where the wreck's hull leaves the sand at the stern, mm from the footprint's centre at scale 1 (`BOW.0` at the bow).
/// The footprint (140 mm each way) reaches well past both.
pub(super) const STERN: f64 = 110.0;
const CRAWL_CHANCE: f64 = 0.5;
pub(super) const CRAWL_SPEED: f64 = 6.0;
pub(super) const CRAWL_REACH: (f64, f64) = (40.0, 180.0);
/// The whole route keeps this far inside its screen's visible edges, mm.
const CRAWL_EDGE: f64 = 20.0;
const CRAWL_PAUSE: (f64, f64) = (10.0, 30.0);
pub(super) const CRAWL_MAX_SECS: f64 = 150.0;
/// A crawl needs a gap between peeks this much longer than itself, and starts this far into it, s.
const CRAWL_ROOM_SECS: f64 = 10.0;
const CRAWL_LEAD_SECS: f64 = 5.0;

/// Cleaner station (spec 2.7): the host stops this far over the boulder's top, its box grown this much; who can host.
const CLEAN_LIFT: f64 = 6.0;
const CLEAN_PAD: f64 = 4.0;
const HOSTS: [Species; 4] = [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly];
/// Baby fish (spec 2.8): who can be a parent.
const PARENTS: [Species; 5] = [Species::Tang, Species::Butterfly, Species::Idol, Species::Parrot, Species::Puffer];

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
        ResidentKind::Octopus => octopus(cx, claims),
        ResidentKind::Cleaner => cleaner(cx, claims),
        ResidentKind::Baby => baby(cx, claims),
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

/// Slots nearer than this are one place, mm.
const SAME_X: f64 = 1e-6;

/// `FloorPlan::slots` without its repeats, left to right: it offers a position once from its scan and again when that
/// position is flush against something, which would weigh the draw. Done here, not in `slots`: the pieces and the reef
/// draw from it too, and their draws are the old tank.
pub(super) fn distinct(mut xs: Vec<f64>) -> Vec<f64> {
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|b, a| (*a - *b).abs() < SAME_X);
    xs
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
    let spots: Vec<(usize, f64)> = distinct(plan.slots(SPOT, 0.0, None, &ok)).into_iter().filter_map(|x0| Some((cx.screen_of(x0, x0 + SPOT)?, x0 + SPOT / 2.0))).collect();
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
    let slots = distinct(plan.slots(HERMIT_W, 0.0, None, &ok));
    if slots.is_empty() {
        return None;
    }
    let mut rng = cx.rng(HERMIT_LANE);
    let x0 = slots[index(&mut rng, slots.len())];
    let x1 = x0 + HERMIT_W;
    let spare_left = rng.f64() < 0.5;
    let spare_x = if spare_left { x0 + SPARE_INSET } else { x1 - SPARE_INSET };
    let (lo, hi) = if spare_left { (spare_x + SPARE_ROOM, x1 - END_INSET) } else { (x0 + END_INSET, spare_x - SPARE_ROOM) };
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

/// The octopus's den in mm: the hole's middle or the chest's crack.
pub fn den_point(scene: &Scene, t: &Terrain, den: Den) -> Option<V2> {
    match den {
        Den::Wreck(i) => {
            let p = scene.pieces.get(i)?;
            let side = if p.flip { -1.0 } else { 1.0 };
            let x = p.x + side * WRECK_HOLE.0 * p.scale;
            Some(V2::new(x, t.ground(p.x) - WRECK_HOLE.1 * p.scale))
        }
        Den::Chest(i) => {
            let p = scene.pieces.get(i)?;
            Some(V2::new(p.x, t.ground(p.x) - CHEST_DEN_UP * p.scale))
        }
    }
}

fn octopus(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let wreck = cx.piece(PieceKind::Wreck).filter(|_| !claims.hole);
    let chest = cx.piece(PieceKind::Chest).filter(|_| !claims.chest);
    let mut rng = cx.rng(OCTOPUS_LANE);
    let den = match (wreck, chest) {
        (Some(w), Some(c)) => {
            if rng.f64() < 0.5 {
                Den::Wreck(w)
            } else {
                Den::Chest(c)
            }
        }
        (Some(w), None) => Den::Wreck(w),
        (None, Some(c)) => Den::Chest(c),
        (None, None) => return None,
    };
    let peeks = windows(&mut rng, (60.0, 180.0), (40.0, 90.0));
    let wants = rng.f64() < CRAWL_CHANCE;
    let pause = steps(rng.range(CRAWL_PAUSE.0, CRAWL_PAUSE.1));
    let crawl = if wants { crawl(cx, den, pause).and_then(|c| fit_crawl(c, &peeks)) } else { None };
    let claim = match den {
        Den::Wreck(_) => Claims { hole: true, ..Claims::default() },
        Den::Chest(_) => Claims { chest: true, ..Claims::default() },
    };
    Some((Placed::Octopus(Octopus { den, peeks, crawl }), claim))
}

/// Where `piece` leaves the sand on its side `dir` (-1 or 1), mm: the wreck's bow hangs over open sand and its stern ends
/// short of the footprint; the chest stands on all of its own.
fn sand_edge(piece: &Piece, dir: f64) -> f64 {
    let (a, b) = piece.span();
    match piece.kind {
        PieceKind::Wreck => {
            let to_bow = (dir > 0.0) != piece.flip;
            piece.x + dir * piece.scale * if to_bow { BOW.0 } else { STERN }
        }
        _ if dir < 0.0 => a,
        _ => b,
    }
}

/// The crawl from the den to the nearest rock 40-180 mm beyond either end of the den's piece and back, its legs
/// starting at step 0; None when no rock qualifies or it would last over 150 s.
fn crawl(cx: &Ctx, den: Den, pause: u64) -> Option<Crawl> {
    let t = cx.terrain;
    let i = match den {
        Den::Wreck(i) | Den::Chest(i) => i,
    };
    let piece = cx.scene.pieces.get(i)?;
    let start = den_point(cx.scene, t, den)?;
    let exit = on_ground(t, start.x);
    let (a, b) = piece.span();
    let s = cx.screen_of(a, b)?;
    let v = cx.world.screens.get(s)?.visible;
    // (route length, edge x, target flank x)
    let mut best: Option<(f64, f64, f64)> = None;
    for dir in [-1.0, 1.0] {
        let edge = if dir < 0.0 { a } else { b };
        let flanks = cx.scene.boulders.iter().map(|r| r.x - dir * r.rx).chain(cx.scene.corals.iter().map(|c| {
            let bd = c.bounds();
            if dir < 0.0 { c.x + bd.right } else { c.x - bd.left }
        }));
        for flank in flanks {
            let d = (flank - edge) * dir;
            if !(CRAWL_REACH.0..=CRAWL_REACH.1).contains(&d) {
                continue;
            }
            let (lo, hi) = (edge.min(flank), edge.max(flank));
            let inside = lo.min(start.x) >= v.x + CRAWL_EDGE && hi.max(start.x) <= v.right() - CRAWL_EDGE;
            let one_floor = cx.screen_of(lo, hi) == Some(s);
            let no_cliff = !t.cliffs().iter().any(|c| c.x > lo && c.x < hi);
            let no_piece = cx.scene.pieces.iter().enumerate().all(|(k, p)| k == i || p.span().1 <= lo || p.span().0 >= hi);
            let len = (start.y - exit.y).abs() + (edge - exit.x).abs() + d;
            if inside && one_floor && no_cliff && no_piece && best.is_none_or(|(l, _, _)| len < l) {
                best = Some((len, edge, flank));
            }
        }
    }
    let (_, edge, flank) = best?;
    let (e, f) = (on_ground(t, edge), on_ground(t, flank));
    let mut legs = Vec::new();
    let mut at = 0u64;
    for (from, to) in [(start, exit), (exit, e), (e, f)] {
        let l = Leg::walk(at, from, to, CRAWL_SPEED);
        at = l.end_step;
        legs.push(l);
    }
    let p = Leg::pause(at, f, pause);
    at = p.end_step;
    legs.push(p);
    for (from, to) in [(f, e), (e, exit), (exit, start)] {
        let l = Leg::walk(at, from, to, CRAWL_SPEED);
        at = l.end_step;
        legs.push(l);
    }
    (at <= steps(CRAWL_MAX_SECS)).then_some(Crawl { exit, sand_x: sand_edge(piece, (edge - exit.x).signum()), target_x: flank, legs })
}

/// Moves a crawl (legs from step 0) into the first gap between peeks (or before the first, or after the last) that is
/// at least its length plus 10 s, starting 5 s into the gap; None when no gap is long enough.
fn fit_crawl(mut c: Crawl, peeks: &[Window]) -> Option<Crawl> {
    let len = c.legs.last()?.end_step;
    let mut gaps = Vec::new();
    let mut from = FIRST_STEP;
    for w in peeks {
        gaps.push((from, w.start_step));
        from = w.end_step;
    }
    gaps.push((from, LAST_STEP));
    let (g0, _) = gaps.into_iter().find(|&(a, b)| b.saturating_sub(a) >= len + steps(CRAWL_ROOM_SECS))?;
    let by = g0 + steps(CRAWL_LEAD_SECS);
    c.legs = c.legs.into_iter().map(|l| l.shifted(by)).collect();
    Some(c)
}

/// Height of a fish's body, mm.
fn body_h(f: &Fish) -> f64 {
    let sp = f.species.spec();
    sp.height * ART_MM * f.len / sp.len()
}

/// Where a host of `f`'s size stops over boulder `b` on screen `s`, if its box is open water inside that screen.
fn stop_point(cx: &Ctx, b: &Boulder, s: usize, f: &Fish) -> Option<V2> {
    let v = cx.world.screens.get(s)?.visible;
    let h = body_h(f);
    let stop = V2::new(b.x, b.base_y(cx.terrain) - b.ry - CLEAN_LIFT - h / 2.0);
    let r = RectMm { x: stop.x - f.len / 2.0 - CLEAN_PAD, y: stop.y - h / 2.0 - CLEAN_PAD, w: f.len + 2.0 * CLEAN_PAD, h: h + 2.0 * CLEAN_PAD };
    let inside = r.x >= v.x && r.right() <= v.right() && r.y >= v.y && r.bottom() <= v.bottom();
    let open = (0..=4).all(|i| (0..=4).all(|j| !cx.terrain.solid(r.x + r.w * f64::from(i) / 4.0, r.y + r.h * f64::from(j) / 4.0)));
    (inside && open && f.home.contains(stop)).then_some(stop)
}

/// Boulders (not claimed) the host `f` could stop over: (boulder, stop point).
fn host_fits(cx: &Ctx, claims: &Claims, f: &Fish) -> Vec<(usize, V2)> {
    let rocks = cx.scene.boulders.iter().enumerate().filter(|(i, _)| !claims.boulders.contains(i));
    rocks.filter_map(|(i, b)| Some((i, stop_point(cx, b, cx.boulder_screen(b, 0.0)?, f)?))).collect()
}

/// Could `f` stop over any boulder of the scene (no claims)? For the longest-first test.
#[cfg(test)]
pub(super) fn fits_any_boulder(cx: &Ctx, f: &Fish) -> bool {
    !host_fits(cx, &Claims::default(), f).is_empty()
}

fn cleaner(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let mut hosts: Vec<usize> = (0..cx.fish.len()).filter(|i| !claims.fish.contains(i)).filter(|&i| cx.fish[i].school == 0 && HOSTS.contains(&cx.fish[i].species)).collect();
    hosts.sort_by(|&a, &b| cx.fish[b].len.total_cmp(&cx.fish[a].len).then(a.cmp(&b)));
    for host in hosts {
        let f = &cx.fish[host];
        let fits = host_fits(cx, claims, f);
        if fits.is_empty() {
            continue;
        }
        let mut rng = cx.rng(CLEANER_LANE);
        let (boulder, stop) = fits[index(&mut rng, fits.len())];
        let visits = windows(&mut rng, (360.0, 720.0), (20.0, 20.0));
        let c = Cleaner { boulder, stop, host, species: f.species, visits };
        return Some((Placed::Cleaner(c), Claims { boulders: vec![boulder], fish: vec![host], ..Claims::default() }));
    }
    None
}

fn baby(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let cands: Vec<usize> = (0..cx.fish.len()).filter(|i| !claims.fish.contains(i)).filter(|&i| cx.fish[i].school == 0 && PARENTS.contains(&cx.fish[i].species)).collect();
    if cands.is_empty() {
        return None;
    }
    let mut rng = cx.rng(BABY_LANE);
    let parent = cands[index(&mut rng, cands.len())];
    let count = 1 + u8::from(rng.f64() < 0.5);
    let b = BabyPlan { parent, species: cx.fish[parent].species, count };
    Some((Placed::Baby(b), Claims { fish: vec![parent], ..Claims::default() }))
}
