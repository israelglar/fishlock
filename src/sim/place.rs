//! Seeded placement of the tank's set pieces (spec section 3, step 1), and the floor plan the
//! later steps (animals, reef, plants) reserve their room from.
use super::floor_plan::FloorPlan;
use super::visitors::{Detail, Visit};
use super::{fnv, shuffle};
use super::reef::{build_reef, Boulder, Coral, CoralKind};
use crate::rng::{mix, Rng};
use crate::terrain::{Terrain, FLAT_SHOULDER};
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceKind {
    Wreck,
    Temple,
    Arch,
    Chest,
}

impl PieceKind {
    /// Footprint (width, height above the ground) in mm.
    pub fn footprint(self) -> (f64, f64) {
        match self {
            PieceKind::Wreck => (280.0, 135.0),
            PieceKind::Temple => (190.0, 150.0),
            PieceKind::Arch => (150.0, 110.0),
            PieceKind::Chest => (50.0, 45.0),
        }
    }
}

/// Art pixel 1.5 mm: where the temple's standing part (columns, lintel and pediment) lies, as mm
/// from the footprint centre when unflipped. The broken column and fallen block lie beyond it.
/// Measured against the drawing in `props/tests.rs`.
const TEMPLE_STANDING: (f64, f64) = (-93.0, -4.5);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: PieceKind,
    /// Footprint centre, mm.
    pub x: f64,
    pub flip: bool,
    pub seed: u64,
    /// How much bigger than `kind.footprint()` it is drawn on its screen (`Screen::art_scale`):
    /// art pixels are whole device pixels, so a coarse screen draws a sprite wider than its mm.
    pub scale: f64,
}

impl Piece {
    /// What the piece takes on its screen: width and height above the ground, mm.
    pub fn footprint(&self) -> (f64, f64) {
        let (w, h) = self.kind.footprint();
        (w * self.scale, h * self.scale)
    }

    /// x-range of the footprint, mm.
    pub fn span(&self) -> (f64, f64) {
        let half = self.footprint().0 / 2.0;
        (self.x - half, self.x + half)
    }

    /// x-range of the temple's standing part, flip and scale included, mm; None for other pieces.
    pub fn standing_span(&self) -> Option<(f64, f64)> {
        if self.kind != PieceKind::Temple {
            return None;
        }
        let (a, b) = (TEMPLE_STANDING.0 * self.scale, TEMPLE_STANDING.1 * self.scale);
        Some(if self.flip { (self.x - b, self.x - a) } else { (self.x + a, self.x + b) })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub pieces: Vec<Piece>,
    /// Reef boulders, ascending by x: one or two per cluster, each inside its cluster's range.
    pub boulders: Vec<Boulder>,
    /// The x-range (mm) each reef cluster reserved, ascending: every boulder and coral, and all
    /// they draw, lies inside one of them.
    pub clusters: Vec<(f64, f64)>,
    /// Ascending by x.
    pub corals: Vec<Coral>,
    /// Centre x of each anemone (25 mm wide).
    pub anemones: Vec<f64>,
    /// One x per eel of the colony (4 to 6, inside 45 mm, at least 6 mm apart).
    pub eels: Vec<f64>,
    /// x-range the crab walks (80 mm).
    pub crab: Option<(f64, f64)>,
    /// Bubble vents: one at the chest, the others on free floor.
    pub vents: Vec<f64>,
    /// The whales and turtles of this segment, ascending by start.
    pub visits: Vec<Visit>,
    /// The hidden residents of this segment (empty with `Mode::Off`).
    pub residents: super::residents::Residents,
    /// Calendar events of this segment; empty on ordinary days.
    pub events: crate::calendar::Events,
}

impl Scene {
    /// Is vent `i` the chest's? A chest's vent stands within its footprint; every other vent is
    /// kept clear of pieces, so the chest is the only thing that can be this close.
    pub fn is_chest_vent(&self, i: usize) -> bool {
        self.vents.get(i).is_some_and(|&v| self.pieces.iter().any(|p| p.kind == PieceKind::Chest && (v - p.x).abs() <= p.footprint().0 / 2.0))
    }
}

/// Seed lane of the scene RNG, so placement and the sim's rng stream never influence each other.
const SCENE_LANE: u64 = 0x5CE1_0001;
/// Clear water kept between neighbouring pieces when there is room, mm.
const PIECE_GAP: f64 = 20.0;
/// Pieces keep this far from a cliff, mm.
const CLIFF_CLEAR: f64 = 45.0;
const _: () = assert!(CLIFF_CLEAR >= crate::terrain::WALL_MAX);
/// Ground may vary this much under a footprint before it counts as a slope, mm. Levelling
/// then moves the ground by at most half of it.
const MAX_VARIATION: f64 = 17.0;
/// Largest ground step per mm that still looks like one surface.
const MAX_STEP: f64 = 3.0;

/// Everything about a footprint that decides whether a piece may stand there; Some(level) is the
/// y the ground will be levelled to. There is no wall scan: a rock wall never reaches further than
/// `WALL_MAX` from its cliff, and the cliff clearance is at least that.
fn fit(world: &World, terrain: &Terrain, flats: &[Flat], kind: PieceKind, screen: usize, deep_only: bool, x0: f64, x1: f64) -> Option<f64> {
    let scr = world.screens.get(screen)?;
    let v = scr.visible;
    // The piece is drawn in this screen's whole art pixels: taller than its mm where they are coarse.
    let h = kind.footprint().1 * scr.art_scale();
    if terrain.cliffs().iter().any(|c| c.x > x0 - CLIFF_CLEAR && c.x < x1 + CLIFF_CLEAR) {
        return None;
    }
    let deep = |x: f64| terrain.zone_at(x).is_none_or(|z| z.deep);
    let (d0, d1) = (deep(x0), deep(x1));
    if matches!(kind, PieceKind::Wreck | PieceKind::Temple) && (d0 || d1) {
        return None;
    }
    if deep_only && !(d0 && d1) {
        return None;
    }
    let (lo, hi) = terrain.ground_range(x0, x1)?;
    if hi - lo > MAX_VARIATION {
        return None;
    }
    let mut level = (lo + hi) / 2.0;
    // Next to a piece already standing, share its level where the ground allows; two flat
    // floors at different heights need room between them to ease, or they show a step.
    let near = flats.iter().map(|f| (f.dist(x0, x1), f)).filter(|(d, _)| *d < 2.0 * FLAT_SHOULDER).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((d, f)) = near {
        level = f.level.clamp(lo, hi);
        if (level - f.level).abs() > MAX_STEP * d.max(1.0) * 0.8 {
            return None;
        }
    }
    if level - h < v.y || level > v.bottom() {
        return None;
    }
    Some(level)
}

/// Footprint already levelled by a piece.
#[derive(Clone, Copy)]
struct Flat {
    x0: f64,
    x1: f64,
    level: f64,
}

impl Flat {
    /// Clear distance to [a, b].
    fn dist(&self, a: f64, b: f64) -> f64 {
        (a - self.x1).max(self.x0 - b).max(0.0)
    }
}

/// Places one piece of `kind` on the screen with fewest pieces that has room: first with a gap to
/// its neighbours, then without. Flattens the ground under it.
fn place_one(
    world: &World,
    terrain: &mut Terrain,
    plan: &mut FloorPlan,
    rng: &mut Rng,
    per_screen: &mut [usize],
    kind: PieceKind,
    deep_only: bool,
    flush: bool,
    flats: &mut Vec<Flat>,
) -> Option<Piece> {
    let mut order: Vec<(usize, u64, usize)> = plan.screens().into_iter().map(|s| (per_screen[s], rng.next_u64(), s)).collect();
    order.sort();
    for gap in [PIECE_GAP, 0.0] {
        for &(_, _, s) in &order {
            let scale = world.screens[s].art_scale();
            let w = kind.footprint().0 * scale;
            let t: &Terrain = terrain;
            let fl: &[Flat] = flats;
            let ok = |a: f64, b: f64| fit(world, t, fl, kind, s, deep_only, a, b).is_some();
            let mut slots = plan.tidy(plan.slots(w, gap, Some(s), &ok), w);
            if flush && !slots.is_empty() {
                // Against one end of the run (the seed picks which), so the room left is in one piece.
                slots.sort_by(f64::total_cmp);
                let end = if rng.f64() < 0.5 { slots[0] } else { slots[slots.len() - 1] };
                slots = vec![end];
            }
            let Some(cx) = plan.take_from(&slots, w, rng) else { continue };
            let (x0, x1) = (cx - w / 2.0, cx + w / 2.0);
            let level = fit(world, terrain, flats, kind, s, deep_only, x0, x1)?;
            let keep: Vec<(f64, f64)> = flats.iter().map(|f| (f.x0, f.x1)).collect();
            terrain.flatten(x0, x1, level, &keep);
            flats.push(Flat { x0, x1, level });
            per_screen[s] += 1;
            let flip = rng.f64() < 0.5;
            return Some(Piece { kind, x: cx, flip, seed: rng.next_u64(), scale });
        }
    }
    None
}

/// Sum of the screens' visible widths, mm. Mirrors add nothing.
pub(super) fn shown_width(world: &World) -> f64 {
    world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum()
}

/// Shown width per piece (the spec's rule) and owned floor per piece (the cap), mm. The cap is
/// on the floor that is really there, which is narrower than the shown width wherever screens
/// stack or a laptop sits under one: 450 would take `tiny` and `below-one` down to one piece.
const SHOWN_PER_PIECE: f64 = 450.0;
const FLOOR_PER_PIECE: f64 = 350.0;

/// `mm` in units of `unit`, rounded, at least one.
fn units(mm: f64, unit: f64) -> usize {
    if mm.is_finite() { ((mm / unit).round() as usize).max(1) } else { 1 }
}

/// How many pieces the tank wants: one per 450 mm of shown width, 1 to 3, but never more than the
/// floor that is really there can hold (`owned`, the width of a fresh floor plan). Two stacked
/// screens are 1100 mm of shown width over a single screen's floor.
fn wanted_pieces(world: &World, owned: f64) -> usize {
    if !shown_width(world).is_finite() {
        return 0;
    }
    units(shown_width(world), SHOWN_PER_PIECE).min(units(owned, FLOOR_PER_PIECE)).min(3)
}

/// How many anemones the tank wants: one per 600 mm of shown width, capped by the floor like the
/// pieces, and never none.
fn wanted_anemones(world: &World, owned: f64) -> usize {
    (((shown_width(world) / PER_ANEMONE).round() as usize).max(1)).min(units(owned, FLOOR_PER_PIECE))
}

fn area(k: PieceKind) -> f64 {
    let (w, h) = k.footprint();
    w * h
}

/// Step 1 of the scene: the set pieces, on a fresh `plan`. Big ones are harder to fit, so the largest goes first;
/// with a deep zone the chest goes first of all, into it. A piece that fits nowhere is skipped and
/// another kind tried, so the count is reached whenever it can be.
/// The chest goes to a random spot of its deep zone; only if that leaves a piece unplaced is the
/// whole step redone with the chest flush against an end of its run, so the bigger piece fits
/// beside it (a 344 mm trench holds chest and arch only when the chest is not in the middle).
pub fn place_pieces(world: &World, terrain: &mut Terrain, plan: &mut FloorPlan, rng: &mut Rng) -> Vec<Piece> {
    let n = wanted_pieces(world, plan.free_width());
    if n == 0 || plan.screens().is_empty() {
        return Vec::new();
    }
    let (mut t2, mut p2, mut r2) = (terrain.clone(), plan.clone(), rng.clone());
    let first = place_pieces_with(world, terrain, plan, rng, n, false);
    if first.len() >= n || !t2.zones().iter().any(|z| z.deep) {
        return first;
    }
    let second = place_pieces_with(world, &mut t2, &mut p2, &mut r2, n, true);
    if second.len() <= first.len() {
        return first;
    }
    (*terrain, *plan, *rng) = (t2, p2, r2);
    second
}

fn place_pieces_with(world: &World, terrain: &mut Terrain, plan: &mut FloorPlan, rng: &mut Rng, n: usize, flush: bool) -> Vec<Piece> {
    let mut pieces: Vec<Piece> = Vec::new();
    let has_deep = terrain.zones().iter().any(|z| z.deep);
    let mut kinds = [PieceKind::Wreck, PieceKind::Temple, PieceKind::Arch, PieceKind::Chest];
    shuffle(&mut kinds, rng);
    let mut chosen: Vec<PieceKind> = kinds[..n].to_vec();
    if has_deep && !chosen.contains(&PieceKind::Chest) {
        chosen[n - 1] = PieceKind::Chest;
    }
    chosen.sort_by(|a, b| area(*b).total_cmp(&area(*a)));
    let mut spare: Vec<PieceKind> = kinds.iter().copied().filter(|k| !chosen.contains(k)).collect();
    spare.sort_by(|a, b| area(*b).total_cmp(&area(*a)));
    let mut per_screen = vec![0usize; world.screens.len()];
    let mut flats: Vec<Flat> = Vec::new();
    let mut tried: Vec<PieceKind> = Vec::new();
    if has_deep && chosen.contains(&PieceKind::Chest) {
        chosen.retain(|k| *k != PieceKind::Chest);
        tried.push(PieceKind::Chest);
        // First choice is the deep zone; anywhere is the fallback.
        let p = place_one(world, terrain, plan, rng, &mut per_screen, PieceKind::Chest, true, flush, &mut flats)
            .or_else(|| place_one(world, terrain, plan, rng, &mut per_screen, PieceKind::Chest, false, flush, &mut flats));
        pieces.extend(p);
    }
    for k in chosen.into_iter().chain(spare) {
        if pieces.len() >= n {
            break;
        }
        if tried.contains(&k) {
            continue;
        }
        tried.push(k);
        pieces.extend(place_one(world, terrain, plan, rng, &mut per_screen, k, false, false, &mut flats));
    }
    pieces.sort_by(|a, b| a.x.total_cmp(&b.x));
    pieces
}

/// Clear of cliffs by this much at both ends, mm.
const CLIFF_NEAR: f64 = 8.0;
const EEL_WIDTH: f64 = 45.0;
const CRAB_WIDTH: f64 = 80.0;
const ANEMONE_WIDTH: f64 = 25.0;
const VENT_WIDTH: f64 = 6.0;
/// Clear floor between neighbouring bottom animals, anemones and vents, mm.
const BOTTOM_GAP: f64 = 4.0;
/// Shown width per anemone and per free-floor vent, mm.
const PER_ANEMONE: f64 = 600.0;
const PER_VENT: f64 = 600.0;
/// Most glowing corals in one tank.
const MAX_GLOWS: usize = 6;

/// Floor in [x0, x1] where something `height` mm tall can stand: ground varies at most `max_var`,
/// no cliff within a few mm, and no rock wall overhangs it.
pub(super) fn open_ground(terrain: &Terrain, x0: f64, x1: f64, height: f64, max_var: f64) -> bool {
    let Some((lo, hi)) = terrain.ground_range(x0, x1) else { return false };
    if hi - lo > max_var || terrain.cliffs().iter().any(|c| c.x > x0 - CLIFF_NEAR && c.x < x1 + CLIFF_NEAR) {
        return false;
    }
    let mut x = x0;
    loop {
        let g = terrain.ground(x);
        let mut y = g - height;
        while y <= g {
            if terrain.wall(x, y).is_some() {
                return false;
            }
            y += 5.0;
        }
        if x >= x1 {
            return true;
        }
        x = (x + 5.0).min(x1);
    }
}

/// Takes one slot of `width` on the screen that has the fewest of `counts` so far (random among
/// ties), reserving it. Returns the footprint centre.
fn take_spread(plan: &mut FloorPlan, rng: &mut Rng, counts: &mut [usize], width: f64, gap: f64, ok: &dyn Fn(f64, f64) -> bool) -> Option<f64> {
    let mut order: Vec<(usize, u64, usize)> = plan.screens().into_iter().map(|s| (counts[s], rng.next_u64(), s)).collect();
    order.sort();
    for (_, _, s) in order {
        if let Some(cx) = plan.take_packed(width, gap, Some(s), rng, ok) {
            counts[s] += 1;
            return Some(cx);
        }
    }
    None
}

/// Slot for a bottom animal of `width` before one of `fronts`, tried in order and clear of `taken`;
/// failing that, on free floor, which is the reef's, so it comes last.
fn bottom_slot(plan: &mut FloorPlan, rng: &mut Rng, fronts: &[(f64, f64)], taken: &[(f64, f64)], width: f64, ok: &dyn Fn(f64, f64) -> bool) -> Option<(f64, f64)> {
    let before = plan.restricted(taken.to_vec());
    for &(a, b) in fronts {
        let slots = before.slots(width, BOTTOM_GAP, None, &|x0, x1| x0 >= a && x1 <= b && ok(x0, x1));
        if !slots.is_empty() {
            let x0 = slots[(rng.next_u64() % slots.len() as u64) as usize];
            plan.reserve(x0, x0 + width);
            return Some((x0, x0 + width));
        }
    }
    plan.take_packed(width, BOTTOM_GAP, None, rng, ok).map(|cx| (cx - width / 2.0, cx + width / 2.0))
}

/// The part of a wreck under its bow, where the hull leaves the sand: the mockup's eels stand
/// there. mm from the footprint's centre at scale 1, towards the bow (drawn to the right unless flipped).
pub(super) const BOW: (f64, f64) = (40.0, 125.0);

/// Eel colony then crab path, before the big pieces when there are any (never the chest). Both
/// are optional so a small floor can give them up for the anemone.
fn place_bottom(world: &World, terrain: &Terrain, plan: &mut FloorPlan, rng: &mut Rng, pieces: &[Piece], eels: bool, crab: bool) -> (Vec<f64>, Option<(f64, f64)>) {
    let deep_enough = |x0: f64| terrain.ground(x0) - 30.0 >= world.surface;
    let mut big: Vec<&Piece> = pieces.iter().filter(|p| p.kind != PieceKind::Chest).collect();
    shuffle(&mut big, rng);
    let chests: Vec<(f64, f64)> = pieces.iter().filter(|p| p.kind == PieceKind::Chest).map(Piece::span).collect();
    let mut taken = chests;
    let mut eel_xs = Vec::new();
    if eels {
        let bow = |p: &&Piece| {
            let (lo, hi) = (BOW.0 * p.scale, BOW.1 * p.scale);
            let (a, b) = if p.flip { (p.x - hi, p.x - lo) } else { (p.x + lo, p.x + hi) };
            (p.kind == PieceKind::Wreck).then_some((a, b))
        };
        let fronts: Vec<(f64, f64)> = big.iter().filter_map(bow).chain(big.iter().map(|p| p.span())).collect();
        // A lone piece must also hold the crab: never the middle of its front.
        let room = |p: &&Piece, a: f64, b: f64| a >= p.span().1 || b <= p.span().0 || a - p.span().0 >= CRAB_WIDTH + BOTTOM_GAP || p.span().1 - b >= CRAB_WIDTH + BOTTOM_GAP;
        let ok = |a: f64, b: f64| deep_enough(a) && open_ground(terrain, a, b, 30.0, 12.0) && big.iter().all(|p| room(p, a, b));
        if let Some((x0, x1)) = bottom_slot(plan, rng, &fronts, &taken, EEL_WIDTH, &ok) {
            let n = 4 + (rng.next_u64() % 3) as usize;
            let step = (EEL_WIDTH - 5.0) / (n - 1) as f64;
            eel_xs = (0..n).map(|i| x0 + 2.5 + i as f64 * step + rng.range(-1.0, 1.0)).collect();
            taken.push((x0, x1));
            // The crab goes before another piece if it can.
            big.sort_by_key(|p| p.span().0 < x1 && x0 < p.span().1);
        }
    }
    let mut crab_run = None;
    if crab {
        let fronts: Vec<(f64, f64)> = big.iter().map(|p| p.span()).collect();
        let ok = |a: f64, b: f64| deep_enough(a) && open_ground(terrain, a, b, 15.0, 16.0);
        crab_run = bottom_slot(plan, rng, &fronts, &taken, CRAB_WIDTH, &ok);
    }
    (eel_xs, crab_run)
}

/// Anemones, `count` of them, spread over the screens. The first must fit, or the caller retries
/// with fewer animals; the rest are simply skipped when there is no room.
fn place_anemones(terrain: &Terrain, plan: &mut FloorPlan, rng: &mut Rng, count: usize, n_screens: usize) -> Vec<f64> {
    let ok = |a: f64, b: f64| open_ground(terrain, a, b, 15.0, 8.0);
    let mut per_screen = vec![0usize; n_screens];
    let mut out = Vec::new();
    for _ in 0..count {
        match take_spread(plan, rng, &mut per_screen, ANEMONE_WIDTH, BOTTOM_GAP, &ok) {
            Some(cx) => out.push(cx),
            None => break,
        }
    }
    out
}

/// Glowing corals: tubes and fans only, up to `MAX_GLOWS`, picked by seed.
fn pick_glows(corals: &mut [Coral], rng: &mut Rng) {
    let mut idx: Vec<usize> = (0..corals.len()).filter(|&i| matches!(corals[i].kind, CoralKind::Tube | CoralKind::Fan)).collect();
    shuffle(&mut idx, rng);
    let n = (2 + (rng.next_u64() % (MAX_GLOWS as u64 - 1)) as usize).min(idx.len());
    for &i in &idx[..n] {
        corals[i].glows = true;
    }
}

/// Bubble vents: one at the chest, then one per 600 mm of shown width on floor nothing else took.
fn place_vents(terrain: &Terrain, plan: &mut FloorPlan, rng: &mut Rng, chest: Option<f64>, shown: f64, n_screens: usize) -> Vec<f64> {
    let mut vents: Vec<f64> = chest.into_iter().collect();
    // Bubbles rise from the root, so no rock may hang just above it.
    let ok = |a: f64, b: f64| open_ground(terrain, a, b, 12.0, 6.0);
    let mut per_screen = vec![0usize; n_screens];
    for _ in 0..(shown / PER_VENT).round() as usize {
        match take_spread(plan, rng, &mut per_screen, VENT_WIDTH, BOTTOM_GAP, &ok) {
            Some(cx) => vents.push(cx),
            None => break,
        }
    }
    vents
}

/// The floor plan with only `pieces` standing on it.
fn plan_with(world: &World, terrain: &Terrain, pieces: &[Piece]) -> FloorPlan {
    let mut plan = FloorPlan::new(world, terrain);
    for p in pieces {
        let (a, b) = p.span();
        plan.reserve(a, b);
    }
    plan
}

/// Step 2 and 3 of the scene: eels, crab and anemones, on the floor the pieces left. A floor too
/// small for everything gives up the crab, then the eels; if the first anemone still has no
/// slot, the last non-chest piece goes too (the ground it flattened stays flat) and the animals
/// are tried again. A lone piece that leaves no room is swapped for the chest, so a small screen
/// keeps one piece and one anemone. Returns the plan and rng the reef continues from.
fn place_bottom_and_anemones(world: &World, terrain: &mut Terrain, scene: &mut Scene, (plan, rng): (FloorPlan, Rng), wanted: usize) -> (FloorPlan, Rng) {
    let (mut plan, mut rng) = (plan, rng);
    let n_screens = world.screens.len();
    loop {
        let droppable = scene.pieces.iter().any(|p| p.kind != PieceKind::Chest);
        for (eels, crab) in [(true, true), (true, false), (false, false)] {
            let mut trial = plan.clone();
            let mut r = rng.clone();
            let (e, c) = place_bottom(world, terrain, &mut trial, &mut r, &scene.pieces, eels, crab);
            let anemones = place_anemones(terrain, &mut trial, &mut r, wanted, n_screens);
            if anemones.is_empty() && (eels || crab || droppable) {
                continue;
            }
            (scene.eels, scene.crab, scene.anemones) = (e, c, anemones);
            return (trial, r);
        }
        // Not even the bare floor holds an anemone beside the pieces: one of them goes.
        let Some(i) = scene.pieces.iter().rposition(|p| p.kind != PieceKind::Chest) else { return (plan, rng) };
        scene.pieces.remove(i);
        plan = plan_with(world, terrain, &scene.pieces);
        if scene.pieces.is_empty() {
            let (mut per_screen, mut flats) = (vec![0usize; n_screens], Vec::new());
            let chest = place_one(world, terrain, &mut plan, &mut rng, &mut per_screen, PieceKind::Chest, false, false, &mut flats);
            scene.pieces.extend(chest);
        }
    }
}

/// The seeded scene for one segment, in the spec's order, every step drawing from one floor plan.
/// Levels the ground under what it places, so it takes the terrain while it is still being built.
pub fn build_scene(world: &World, terrain: &mut Terrain, scene_seed: u64) -> Scene {
    let mut scene = Scene::default();
    if terrain.zones().is_empty() {
        return scene;
    }
    let mut rng = Rng::new(mix(scene_seed, SCENE_LANE));
    let mut plan = FloorPlan::new(world, terrain);
    let owned = plan.free_width();
    scene.pieces = place_pieces(world, terrain, &mut plan, &mut rng);
    let shown = shown_width(world);
    let n_screens = world.screens.len();
    let wanted = wanted_anemones(world, owned);
    (plan, rng) = place_bottom_and_anemones(world, terrain, &mut scene, (plan, rng), wanted);
    let chest = scene.pieces.iter().find(|p| p.kind == PieceKind::Chest).map(|p| p.x);
    let reef = build_reef(world, terrain, &mut plan, &mut rng);
    scene.boulders = reef.boulders;
    scene.clusters = reef.clusters;
    scene.corals = reef.corals;
    pick_glows(&mut scene.corals, &mut rng);
    scene.vents = place_vents(terrain, &mut plan, &mut rng, chest, shown, n_screens);
    scene
}

impl Scene {
    /// Folds every placed thing into a `State::hash`.
    pub(super) fn hash_into(&self, h: &mut u64) {
        let f = |h: &mut u64, v: f64| fnv(h, v.to_bits());
        fnv(h, self.pieces.len() as u64);
        for p in &self.pieces {
            fnv(h, p.kind as u64);
            f(h, p.x);
            fnv(h, p.flip as u64);
            fnv(h, p.seed);
            f(h, p.scale);
        }
        fnv(h, self.clusters.len() as u64);
        for &(a, b) in &self.clusters {
            f(h, a);
            f(h, b);
        }
        fnv(h, self.boulders.len() as u64);
        for b in &self.boulders {
            for v in [b.x, b.rx, b.ry] {
                f(h, v);
            }
            fnv(h, b.seed);
        }
        fnv(h, self.corals.len() as u64);
        for c in &self.corals {
            fnv(h, c.kind as u64);
            for v in [c.x, c.base_y, c.size] {
                f(h, v);
            }
            fnv(h, c.palette as u64);
            fnv(h, c.seed);
            fnv(h, c.glows as u64);
        }
        for list in [&self.anemones, &self.eels, &self.vents] {
            fnv(h, list.len() as u64);
            for &v in list.iter() {
                f(h, v);
            }
        }
        match self.crab {
            Some((a, b)) => {
                fnv(h, 1);
                f(h, a);
                f(h, b);
            }
            None => fnv(h, 0),
        }
        fnv(h, self.visits.len() as u64);
        for v in &self.visits {
            fnv(h, v.kind as u64);
            fnv(h, v.start_step);
            f(h, v.y);
            fnv(h, u64::from(v.left_to_right));
            f(h, v.bob);
            // Nothing for `None`, so a scene of common visits hashes as before there were details.
            match v.detail {
                Detail::None => {}
                Detail::Bottle { x } => {
                    fnv(h, 1);
                    f(h, x);
                }
                Detail::Boat { anchor } => {
                    fnv(h, 2);
                    fnv(h, u64::from(anchor.is_some()));
                    if let Some(a) = anchor {
                        f(h, a.x);
                        fnv(h, a.stay);
                    }
                }
                Detail::Dolphins { cx } => {
                    fnv(h, 3);
                    for x in cx {
                        f(h, x);
                    }
                }
                Detail::Diver { piece, enter, hover, leave } => {
                    fnv(h, 4);
                    fnv(h, piece as u64);
                    for p in [enter, hover, leave] {
                        f(h, p.x);
                        f(h, p.y);
                    }
                }
            }
        }
        self.residents.hash_into(h);
        self.events.hash_into(h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{new_scene, testkit};
    use crate::terrain::Terrain;
    use std::sync::Arc;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    /// Pieces the rules want: the spec's one per 450 mm of shown width, capped by one per 350 mm
    /// of floor that is really there (a stacked pair has two screens and one floor).
    fn wanted(world: &World) -> usize {
        let shown: f64 = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum();
        let owned = testkit::shown_floor(world, &Terrain::new(world, 0)).len() as f64;
        let by = |mm: f64, unit: f64| ((mm / unit).round() as usize).clamp(1, 3);
        by(shown, 450.0).min(by(owned, 350.0))
    }

    fn scene_of(world: &World, seed: u64) -> (Arc<Scene>, Arc<Terrain>) {
        let s = new_scene(world, seed, 0);
        (s.scene.clone(), s.terrain.clone())
    }

    /// Written out rather than `Piece::span`, which the code under test uses.
    fn span(p: &Piece) -> (f64, f64) {
        let w = p.kind.footprint().0 * p.scale;
        (p.x - w / 2.0, p.x + w / 2.0)
    }

    #[test]
    fn footprints_are_the_spec_sizes() {
        assert_eq!(PieceKind::Wreck.footprint(), (280.0, 135.0));
        assert_eq!(PieceKind::Temple.footprint(), (190.0, 150.0));
        assert_eq!(PieceKind::Arch.footprint(), (150.0, 110.0));
        assert_eq!(PieceKind::Chest.footprint(), (50.0, 45.0));
    }

    #[test]
    fn count_is_reached_almost_always() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let mut full = 0;
            for seed in 0..50u64 {
                let n = scene_of(&w, seed).0.pieces.len();
                assert!(n >= 1 && n <= wanted(&w), "{name} s{seed}: {n}");
                full += (n == wanted(&w)) as usize;
            }
            if ["docked", "row3", "wide-right"].contains(&name) {
                assert!(full >= 45, "{name}: {full}/50");
            }
        }
    }

    #[test]
    fn whole_footprint_is_on_one_screen_that_owns_the_floor() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                for p in &sc.pieces {
                    let (x0, x1) = span(p);
                    let h = p.kind.footprint().1 * p.scale;
                    let ok = w.screens.iter().filter(|s| !s.mirror).any(|s| {
                        let v = &s.visible;
                        // Drawn in whole art pixels of this screen: bigger than its mm where they are coarse.
                        let k = s.art_scale();
                        let floor = v.bottom() - crate::world::GROUND_MM;
                        let mut on = x0 >= v.x && x1 <= v.right() && (p.scale - k).abs() < 1e-9;
                        let mut x = x0;
                        while x < x1 {
                            on &= (w.floor(x) - floor).abs() < 1e-6 && t.shown(x);
                            let g = t.ground(x);
                            on &= g - h >= v.y && g <= v.bottom();
                            x += 1.0;
                        }
                        on
                    });
                    assert!(ok, "{name} s{seed}: {p:?} not inside one screen");
                }
            }
        }
    }

    #[test]
    fn no_overlap_no_duplicates_zone_and_cliff_rules() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                for (i, a) in sc.pieces.iter().enumerate() {
                    let (a0, a1) = span(a);
                    for b in &sc.pieces[i + 1..] {
                        let (b0, b1) = span(b);
                        assert!(a1 <= b0 || b1 <= a0, "{name} s{seed}: overlap");
                        assert_ne!(a.kind, b.kind, "{name} s{seed}: duplicate kind");
                    }
                    for c in t.cliffs() {
                        assert!(c.x <= a0 - 45.0 || c.x >= a1 + 45.0, "{name} s{seed}: near cliff");
                    }
                    if matches!(a.kind, PieceKind::Wreck | PieceKind::Temple) {
                        assert!(!t.zone_at(a0).unwrap().deep && !t.zone_at(a1).unwrap().deep, "{name} s{seed}: {a:?} in deep zone");
                    }
                    let mut y = 0.0;
                    while y < a.kind.footprint().1 * a.scale {
                        for x in [a0, a.x, a1] {
                            assert!(t.wall(x, t.ground(x) - 1.0 - y).is_none(), "{name} s{seed}: in a wall");
                        }
                        y += 5.0;
                    }
                }
            }
        }
    }

    #[test]
    fn docked_laptop_gets_the_chest() {
        let w = world_of("docked");
        for seed in 0..50u64 {
            let (sc, t) = scene_of(&w, seed);
            let chest = sc.pieces.iter().find(|p| p.kind == PieceKind::Chest);
            let chest = chest.unwrap_or_else(|| panic!("s{seed}: no chest"));
            assert!(t.zone_at(chest.x).unwrap().deep, "s{seed}");
        }
    }

    #[test]
    fn ground_under_a_piece_is_level_and_stays_in_the_dune_band() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                for p in &sc.pieces {
                    let (x0, x1) = span(p);
                    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                    let mut x = x0;
                    while x < x1 {
                        let g = t.ground(x);
                        lo = lo.min(g);
                        hi = hi.max(g);
                        let f = w.floor(x);
                        assert!(g <= f - 3.0 + 1e-9 && g >= f - 20.0 - 1e-9, "{name} s{seed}: ground {g} floor {f}");
                        x += 0.5;
                    }
                    assert!(hi - lo <= 8.0, "{name} s{seed}: varies {}", hi - lo);
                    // Shoulders: no visible step, except where a slope between floors already is one.
                    let flat_floor = |x: f64| (-60..=60).step_by(10).all(|d| (w.floor(x + d as f64) - w.floor(x)).abs() < 1e-9);
                    for side in [x0, x1] {
                        for k in 0..80 {
                            let x = if side == x0 { x0 - 40.0 + k as f64 * 0.5 } else { x1 + k as f64 * 0.5 };
                            if flat_floor(x) && flat_floor(x + 1.0) {
                                assert!((t.ground(x + 1.0) - t.ground(x)).abs() <= 3.0, "{name} s{seed}: step at {x}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn same_inputs_same_scene_and_hash_covers_it() {
        let w = world_of("row3");
        let a = new_scene(&w, 5, 0);
        let b = new_scene(&w, 5, 0);
        assert_eq!(a.scene, b.scene);
        assert_eq!(a.hash(), b.hash());
        let mut c = new_scene(&w, 5, 0);
        let mut sc = (*c.scene).clone();
        sc.pieces[0].x += 1.0;
        c.scene = Arc::new(sc);
        assert_ne!(a.hash(), c.hash());
        let mut d = new_scene(&w, 5, 0);
        let mut sc = (*d.scene).clone();
        sc.vents.push(1.0);
        d.scene = Arc::new(sc);
        assert_ne!(a.hash(), d.hash());
    }

    #[test]
    fn kinds_and_places_vary_with_the_seed() {
        let w = world_of("mobile");
        let kinds: Vec<PieceKind> = (0..200u64).flat_map(|s| scene_of(&w, s).0.pieces.iter().map(|p| p.kind).collect::<Vec<_>>()).collect();
        // The laptop alone can hold at least the chest and the arch.
        for k in [PieceKind::Arch, PieceKind::Chest] {
            assert!(kinds.contains(&k), "{k:?} never appears");
        }
        // Wreck and temple do appear on docked (outside the deep laptop zone), and never inside it.
        let d = world_of("docked");
        let mut seen = [0usize; 2];
        for seed in 0..100u64 {
            let (sc, t) = scene_of(&d, seed);
            for p in sc.pieces.iter().filter(|p| matches!(p.kind, PieceKind::Wreck | PieceKind::Temple)) {
                let (x0, x1) = span(p);
                assert!(!t.zone_at(x0).unwrap().deep && !t.zone_at(x1).unwrap().deep, "docked s{seed}: {p:?} in a deep zone");
                seen[(p.kind == PieceKind::Temple) as usize] += 1;
            }
        }
        assert!(seen[0] > 0 && seen[1] > 0, "docked never shows a wreck or a temple: {seen:?}");
        let xs: std::collections::BTreeSet<u64> = (0..50u64).flat_map(|s| scene_of(&w, s).0.pieces.iter().map(|p| p.x.round() as u64).collect::<Vec<_>>()).collect();
        assert!(xs.len() > 10, "positions barely vary");
        let r = world_of("row3");
        let sets: std::collections::BTreeSet<Vec<u8>> = (0..50u64).map(|s| scene_of(&r, s).0.pieces.iter().map(|p| p.kind as u8).collect()).collect();
        assert!(sets.len() >= 3, "{sets:?}");
    }

    #[test]
    fn degenerate_worlds_give_empty_scenes() {
        use crate::geom::{RectMm, RectPx};
        use crate::layout::Source;
        let empty = World::build(&[], &crate::config::Config::default());
        assert_eq!(*new_scene(&empty, 1, 0).scene, Scene::default());
        for (w, h) in [(20.0, 20.0), (f64::NAN, 100.0), (300.0, f64::NAN), (300.0, 10.0)] {
            let visible = RectMm { x: 0.0, y: 0.0, w, h };
            let outer = visible.grow(8.0, 8.0, 8.0, 8.0);
            let sc = crate::world::Screen { px: RectPx::new(0, 0, 100, 100), visible, outer, mirror: false };
            let world = World { screens: vec![sc], surface: -8.0, x_min: outer.x, x_max: outer.right(), source: Source::Auto };
            for seed in 0..5 {
                let sc = new_scene(&world, seed, 0).scene;
                for x in sc.anemones.iter().chain(&sc.eels).chain(&sc.vents).chain(sc.crab.iter().flat_map(|c| [&c.0, &c.1])) {
                    assert!(x.is_finite() && *x >= world.x_min && *x <= world.x_max, "{w} x {h}: {x}");
                }
                assert!(sc.boulders.len() >= sc.clusters.len() && sc.boulders.len() <= 2 * sc.clusters.len());
            }
        }
    }

    /// The odd desks: what the rules imply for each, over 50 seeds.
    const ODD_SEEDS: u64 = 50;

    #[test]
    fn under_the_seam_the_laptop_trench_holds_the_chest_and_the_externals_the_rest() {
        let w = world_of("under-seam");
        for seed in 0..ODD_SEEDS {
            let (sc, t) = scene_of(&w, seed);
            assert!(t.zones().iter().any(|z| z.deep), "s{seed}: no trench under the seam");
            assert_eq!(sc.pieces.len(), 3, "s{seed}: {:?}", sc.pieces);
            let chest = sc.pieces.iter().find(|p| p.kind == PieceKind::Chest).unwrap_or_else(|| panic!("s{seed}: no chest"));
            assert!(t.zone_at(chest.x).unwrap().deep, "s{seed}: chest outside the trench");
            let others = sc.pieces.iter().filter(|p| p.kind != PieceKind::Chest);
            for p in others {
                assert!(!t.zone_at(p.x).unwrap().deep, "s{seed}: {p:?} in the trench");
            }
            assert!(!sc.anemones.is_empty() && sc.crab.is_some() && !sc.eels.is_empty(), "s{seed}: bare floor");
        }
    }

    #[test]
    fn below_one_screen_the_chest_is_in_the_trench() {
        let w = world_of("below-one");
        for seed in 0..ODD_SEEDS {
            let (sc, t) = scene_of(&w, seed);
            assert!(!sc.pieces.is_empty() && sc.pieces.len() <= wanted(&w), "s{seed}: {:?}", sc.pieces);
            let chest = sc.pieces.iter().find(|p| p.kind == PieceKind::Chest).unwrap_or_else(|| panic!("s{seed}: no chest"));
            assert!(t.zone_at(chest.x).unwrap().deep, "s{seed}");
        }
    }

    #[test]
    fn mirrored_monitors_make_the_scene_of_one() {
        // The mirror adds no floor, no piece and no reef: the scene is the lone screen's.
        let (m, c) = fixtures::by_name("mirrored").unwrap();
        let mirrored = World::build(&m, &c);
        assert!(mirrored.screens.iter().any(|s| s.mirror));
        let alone = World::build(&m[..1], &c);
        for seed in 0..ODD_SEEDS {
            assert_eq!(new_scene(&mirrored, seed, 0).scene, new_scene(&alone, seed, 0).scene, "s{seed}");
        }
        let t = Terrain::new(&mirrored, 1);
        let plan = FloorPlan::new(&mirrored, &t);
        assert_eq!(plan.screens().len(), 1);
        assert!((plan.free_width() - mirrored.screens.iter().find(|s| !s.mirror).unwrap().visible.w).abs() < 2.0);
    }

    #[test]
    fn a_120_mm_screen_gets_just_the_chest() {
        // Nothing else of the set pieces is narrower than the screen.
        let w = world_of("small");
        for seed in 0..ODD_SEEDS {
            let (sc, _) = scene_of(&w, seed);
            assert_eq!(sc.pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), vec![PieceKind::Chest], "s{seed}");
            assert!(sc.anemones.len() == 1, "s{seed}: {:?}", sc.anemones);
        }
    }

    #[test]
    fn coarse_screens_reserve_the_room_their_art_pixels_really_take() {
        // 1366x768 over 310 mm: an art pixel is 7 px = 1.59 mm, so every piece is drawn 6% bigger
        // than its footprint and must be placed with that room, mast and arch top included.
        let w = world_of("lowres");
        let k = w.screens[0].art_scale();
        assert!((k - 7.0 / (1.5 * 1366.0 / 310.0)).abs() < 1e-9 && k > 1.05, "{k}");
        let v = w.screens[0].visible;
        for seed in 0..ODD_SEEDS {
            let (sc, t) = scene_of(&w, seed);
            for p in &sc.pieces {
                let (fw, fh) = p.kind.footprint();
                assert!((p.footprint().0 - fw * k).abs() < 1e-9 && (p.footprint().1 - fh * k).abs() < 1e-9);
                let (x0, x1) = span(p);
                assert!(x0 >= v.x && x1 <= v.right(), "s{seed}: {p:?} sticks out of the screen sideways");
                assert!(t.ground(p.x) - fh * k >= v.y, "s{seed}: {p:?} reaches over the top edge");
            }
        }
    }

    /// A footprint of `kind` standing on screen `s` between x0 and x1, with nothing else placed.
    fn fits_alone(w: &World, t: &Terrain, kind: PieceKind, x0: f64, x1: f64) -> bool {
        (0..w.screens.len()).any(|s| !w.screens[s].mirror && fit(w, t, &[], kind, s, false, x0, x1).is_some())
    }

    #[test]
    fn a_footprint_keeps_45_mm_of_clear_floor_from_a_cliff_on_both_sides() {
        let (mut clear, mut refused) = (0, 0);
        for name in ["docked", "under-seam", "below-one"] {
            let w = world_of(name);
            for seed in 0..6u64 {
                let t = Terrain::new(&w, seed);
                for c in t.cliffs() {
                    for side in [-1.0, 1.0] {
                        let at = |d: f64| if side > 0.0 { (c.x + d, c.x + d + 50.0) } else { (c.x - d - 50.0, c.x - d) };
                        for d in [1.0, 20.0, 30.0, 40.0, 44.0] {
                            let (x0, x1) = at(d);
                            assert!(!fits_alone(&w, &t, PieceKind::Chest, x0, x1), "{name} s{seed}: a chest {d} mm from the cliff at {}", c.x);
                            refused += 1;
                        }
                        // The same footprint a little further off is fine on some cliff: not refused for another reason.
                        clear += (46..60).step_by(2).any(|d| {
                            let (x0, x1) = at(d as f64);
                            fits_alone(&w, &t, PieceKind::Chest, x0, x1)
                        }) as usize;
                    }
                }
            }
        }
        assert!(refused > 40 && clear >= 10, "{refused} refused, {clear} clear sides");
    }

    #[test]
    fn rock_walls_never_reach_further_than_the_clear_floor_a_piece_keeps() {
        // The reason `fit` has no wall scan of its own: a wall lies within WALL_MAX of its cliff,
        // and a footprint is never nearer to a cliff than CLIFF_CLEAR.
        let mut walls = 0;
        for name in ["docked", "under-seam", "below-one", "stacked"] {
            let w = world_of(name);
            for seed in 0..4u64 {
                let t = Terrain::new(&w, seed);
                let mut x = w.x_min;
                while x < w.x_max {
                    let mut y = w.surface;
                    while y < w.surface + 900.0 {
                        if t.wall(x, y).is_some() {
                            walls += 1;
                            assert!(t.cliffs().iter().any(|c| (x - c.x).abs() < CLIFF_CLEAR), "{name} s{seed}: a wall at {x},{y} far from every cliff");
                        }
                        y += 6.0;
                    }
                    x += 2.0;
                }
            }
        }
        assert!(walls > 1000, "{walls}");
    }

    fn trench_world() -> World {
        // Two externals side by side and a third one below the left: a 597 mm wide deep zone.
        let ms = vec![
            crate::monitors::MonitorInfo { x: 0, y: 0, w_px: 2560, h_px: 1440, w_mm: 597.0, h_mm: 336.0, edid: Some("E".into()) },
            crate::monitors::MonitorInfo { x: 0, y: 1440, w_px: 2560, h_px: 1440, w_mm: 597.0, h_mm: 336.0, edid: Some("E".into()) },
            crate::monitors::MonitorInfo { x: 2560, y: 0, w_px: 2560, h_px: 1440, w_mm: 597.0, h_mm: 336.0, edid: Some("E".into()) },
        ];
        World::build(&ms, &crate::config::Config::default())
    }

    #[test]
    fn wrecks_and_temples_are_refused_in_a_deep_zone_but_arches_and_chests_are_not() {
        let w = trench_world();
        let t = Terrain::new(&w, 2);
        let deep = t.zones().iter().find(|z| z.deep).expect("a deep zone");
        let mid = (deep.x0 + deep.x1) / 2.0;
        for (kind, ok) in [(PieceKind::Wreck, false), (PieceKind::Temple, false), (PieceKind::Arch, true), (PieceKind::Chest, true)] {
            let half = kind.footprint().0 / 2.0;
            assert_eq!(fits_alone(&w, &t, kind, mid - half, mid + half), ok, "{kind:?} in the middle of the deep zone {deep:?}");
        }
        // And the first choice the chest has: `deep_only` refuses a footprint outside a deep zone.
        let shallow = t.zones().iter().find(|z| !z.deep && z.x1 - z.x0 > 200.0).unwrap();
        let sm = (shallow.x0 + shallow.x1) / 2.0;
        let screens: Vec<usize> = (0..w.screens.len()).filter(|&s| !w.screens[s].mirror).collect();
        let any = |deep_only: bool, c: f64| screens.iter().any(|&s| fit(&w, &t, &[], PieceKind::Chest, s, deep_only, c - 25.0, c + 25.0).is_some());
        assert!(any(false, sm) && !any(true, sm));
        assert!(any(true, mid));
    }

    #[test]
    fn a_neighbour_at_another_level_is_refused_unless_there_is_room_to_ease() {
        let w = world_of("docked");
        let t = Terrain::new(&w, 3);
        // A spot on the first external where two 150 mm arches fit side by side.
        let v = w.screens[0].visible;
        let mut x = v.x + 60.0;
        let (mut a0, mut found) = (0.0, false);
        while x < v.right() - 400.0 && !found {
            let b = x + 150.0 + 5.0;
            if fit(&w, &t, &[], PieceKind::Arch, 0, false, x, x + 150.0).is_some() && fit(&w, &t, &[], PieceKind::Arch, 0, false, b, b + 150.0).is_some() {
                (a0, found) = (x, true);
            }
            x += 7.0;
        }
        assert!(found, "no spot for two arches");
        let (b0, b1) = (a0 + 155.0, a0 + 305.0);
        let (lo, hi) = t.ground_range(b0, b1).unwrap();
        let near = |level: f64| [Flat { x0: a0, x1: a0 + 150.0, level }];
        // Same height as the ground there: shares it. Far above or below: a step with no room to ease.
        assert!(fit(&w, &t, &near((lo + hi) / 2.0), PieceKind::Arch, 0, false, b0, b1).is_some());
        assert!(fit(&w, &t, &near(hi + 40.0), PieceKind::Arch, 0, false, b0, b1).is_none());
        assert!(fit(&w, &t, &near(lo - 40.0), PieceKind::Arch, 0, false, b0, b1).is_none());
        // Far enough away (beyond two shoulders) nothing is checked.
        assert!(fit(&w, &t, &[Flat { x0: a0 - 400.0, x1: a0 - 250.0, level: hi + 40.0 }], PieceKind::Arch, 0, false, b0, b1).is_some());
    }

    #[test]
    fn stacked_monitors_have_one_floor_and_never_lose_their_anemone() {
        let st = world_of("stacked");
        let (mut clusters, n) = (0, 100u64);
        for seed in 0..n {
            let (sc, _) = scene_of(&st, seed);
            assert!(sc.pieces.len() <= wanted(&st) && !sc.anemones.is_empty(), "s{seed}: {} pieces, {} anemones", sc.pieces.len(), sc.anemones.len());
            clusters += sc.clusters.len();
        }
        // The reef was 0.2 clusters a tank when three pieces filled the one floor.
        assert!(clusters as f64 / n as f64 >= 0.8, "{clusters} clusters in {n} tanks");
    }

    #[test]
    fn a_laptop_below_one_screen_keeps_two_pieces() {
        let w = world_of("below-one");
        assert_eq!(wanted(&w), 2);
        let two = (0..100u64).filter(|&s| scene_of(&w, s).0.pieces.len() == 2).count();
        assert!(two >= 90, "two pieces in only {two} of 100 seeds");
        // tiny also wants two, but its 169 mm screens are too short for any piece but the chest:
        // an arch drawn in 1.88 mm art pixels is 137 mm tall and would be cut at the top.
        let t = world_of("tiny");
        assert_eq!(wanted(&t), 2);
        assert!((0..100u64).all(|s| scene_of(&t, s).0.pieces.len() == 1));
    }

    fn flat_world(w: f64) -> World {
        testkit::sized_world(w, 200.0, 1000)
    }

    #[test]
    fn a_small_floor_gives_up_animals_and_pieces_before_its_one_anemone() {
        // Chest 50, eels 45, crab 80, anemone 25 with gaps: from 120 mm up, something must give.
        for w in (120..=460).step_by(10) {
            let world = flat_world(w as f64);
            for seed in 0..30u64 {
                let sc = scene_of(&world, seed).0;
                assert!(!sc.anemones.is_empty(), "{w} mm s{seed}: no anemone, pieces {:?} crab {:?} eels {}", sc.pieces, sc.crab, sc.eels.len());
                assert!(!sc.pieces.is_empty(), "{w} mm s{seed}: no piece");
            }
        }
    }

    const BIG: [&str; 3] = ["docked", "wide-right", "row3"];

    fn overlaps(a: (f64, f64), b: (f64, f64)) -> bool {
        a.0 < b.1 && b.0 < a.1
    }

    fn eel_span(sc: &Scene) -> Option<(f64, f64)> {
        let lo = sc.eels.iter().cloned().reduce(f64::min)?;
        let hi = sc.eels.iter().cloned().reduce(f64::max)?;
        Some((lo, hi))
    }

    #[test]
    fn crab_and_eels_are_on_nearly_every_big_layout() {
        for name in BIG {
            let w = world_of(name);
            let (mut crabs, mut eels) = (0, 0);
            for seed in 0..50u64 {
                let sc = scene_of(&w, seed).0;
                if let Some((a, b)) = sc.crab {
                    crabs += 1;
                    assert!((b - a - 80.0).abs() < 1e-6, "{name} s{seed}: crab {a}..{b}");
                }
                if !sc.eels.is_empty() {
                    eels += 1;
                    assert!((4..=6).contains(&sc.eels.len()), "{name} s{seed}: {} eels", sc.eels.len());
                    let (lo, hi) = eel_span(&sc).unwrap();
                    assert!(hi - lo <= 45.0, "{name} s{seed}: colony {}", hi - lo);
                    let mut xs = sc.eels.clone();
                    xs.sort_by(|a, b| a.total_cmp(b));
                    assert!(xs.windows(2).all(|p| p[1] - p[0] >= 6.0), "{name} s{seed}: {xs:?}");
                }
            }
            assert!(crabs >= 45 && eels >= 45, "{name}: crab {crabs} eels {eels} of 50");
        }
    }

    #[test]
    fn eels_and_crab_stand_before_a_big_piece_when_there_is_one() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let (mut eels, mut crabs, mut bows, mut wrecks) = (0, 0, 0, 0);
            let mut with_big = 0;
            for seed in 0..50u64 {
                let sc = scene_of(&w, seed).0;
                let big: Vec<&Piece> = sc.pieces.iter().filter(|p| p.kind != PieceKind::Chest).collect();
                let (Some(e), Some(c)) = (eel_span(&sc), sc.crab) else { continue };
                if big.is_empty() {
                    continue;
                }
                with_big += 1;
                let before = |a: (f64, f64)| big.iter().position(|p| a.0 >= span(p).0 && a.1 <= span(p).1);
                eels += before(e).is_some() as usize;
                crabs += before(c).is_some() as usize;
                if let Some(p) = big.iter().find(|p| p.kind == PieceKind::Wreck) {
                    wrecks += 1;
                    // Under the bow, which points right unless the wreck is flipped.
                    let mid = (e.0 + e.1) / 2.0 - p.x;
                    bows += (if p.flip { -mid } else { mid } > 30.0 && before(e) == before((p.x, p.x))) as usize;
                }
                if big.len() >= 2 {
                    assert_ne!(before(e), before(c), "{name} s{seed}: crab and eels share a piece with another one free");
                }
            }
            // The footprints are levelled, so a piece always has room in front of it.
            assert_eq!((eels, crabs), (with_big, with_big), "{name}: eels {eels} and crab {crabs} before a piece of {with_big}");
            assert_eq!(bows, wrecks, "{name}: eels under the bow");
        }
    }

    /// Runs of free floor between things (and bezel ends, cliffs), by 1 mm columns: (x0, x1).
    fn bare_runs(w: &World, t: &Terrain, taken: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let mut runs: Vec<(f64, f64)> = Vec::new();
        for x in testkit::shown_floor(w, t) {
            if taken.iter().any(|&(a, b)| x >= a && x < b) {
                continue;
            }
            match runs.last_mut() {
                Some(r) if x - r.1 < 1.0 => r.1 = x + 0.5,
                _ => runs.push((x - 0.5, x + 0.5)),
            }
        }
        runs
    }

    #[test]
    fn pieces_leave_seams_or_room_for_a_cluster() {
        for name in BIG {
            let w = world_of(name);
            let (mut slivers, mut runs) = (0, 0);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                let pieces: Vec<(f64, f64)> = sc.pieces.iter().map(span).collect();
                for r in bare_runs(&w, &t, &pieces) {
                    // A wreck on the laptop leaves 64 mm whatever its place.
                    let hopeless = |p: &Piece| span(p).0 - r.1 < 1.0 && r.0 - span(p).1 < 1.0 && w.screens.iter().any(|s| s.visible.contains_x(p.x) && s.visible.w - 280.0 < 78.0) && p.kind == PieceKind::Wreck;
                    if sc.pieces.iter().any(hopeless) {
                        continue;
                    }
                    let wide = r.1 - r.0;
                    runs += 1;
                    slivers += (wide > 27.0 && wide < 76.0) as usize;
                }
            }
            println!("{name}: {slivers} slivers in {runs} gaps");
            assert!(runs > 50 && slivers * 20 <= runs, "{name}: {slivers} useless slivers in {runs} gaps");
        }
    }

    #[test]
    fn no_big_layout_has_a_long_bare_floor() {
        for name in BIG {
            let w = world_of(name);
            let (mut long, mut worst) = (0, 0.0f64);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                let mut taken: Vec<(f64, f64)> = sc.pieces.iter().map(span).collect();
                taken.extend(&sc.clusters);
                taken.extend(sc.anemones.iter().map(|&a| (a - 12.5, a + 12.5)));
                let most = bare_runs(&w, &t, &taken).into_iter().map(|r| r.1 - r.0).fold(0.0, f64::max);
                worst = worst.max(most);
                long += (most > 170.0) as usize;
            }
            println!("{name}: {long} of 50 have a bare run over 170 mm, worst {worst}");
            assert!(long <= 5, "{name}: {long} of 50 tanks have a bare run over 170 mm, worst {worst}");
        }
    }

    #[test]
    fn anemones_one_per_600mm_at_least_one() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let shown: f64 = w.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum();
            let owned = testkit::shown_floor(&w, &Terrain::new(&w, 0)).len() as f64;
            let wanted = ((shown / 600.0).round() as usize).max(1).min(((owned / 350.0).round() as usize).max(1));
            for seed in 0..50u64 {
                let n = scene_of(&w, seed).0.anemones.len();
                assert!(n >= 1 && n <= wanted, "{name} s{seed}: {n} of {wanted}");
                if BIG.contains(&name) {
                    assert_eq!(n, wanted, "{name} s{seed}");
                }
            }
        }
    }

    #[test]
    fn nothing_overlaps_what_it_may_not() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let sc = scene_of(&w, seed).0;
                let pieces: Vec<(f64, f64)> = sc.pieces.iter().map(span).collect();
                let anem: Vec<(f64, f64)> = sc.anemones.iter().map(|&a| (a - 12.5, a + 12.5)).collect();
                let colony = eel_span(&sc).map(|(a, b)| (a - 2.5, b + 2.5));
                let animals: Vec<(f64, f64)> = sc.crab.into_iter().chain(colony).collect();
                let chests: Vec<(f64, f64)> = sc.pieces.iter().filter(|p| p.kind == PieceKind::Chest).map(span).collect();
                let tag = format!("{name} s{seed}");
                // Clusters keep clear of everything.
                for (i, &c) in sc.clusters.iter().enumerate() {
                    for (what, list) in [("piece", &pieces), ("anemone", &anem), ("animal", &animals)] {
                        assert!(list.iter().all(|&o| !overlaps(c, o)), "{tag}: cluster {c:?} on a {what}");
                    }
                    assert!(sc.clusters[i + 1..].iter().all(|&o| !overlaps(c, o)), "{tag}: clusters overlap");
                }
                // Anemones keep clear of pieces, animals and each other.
                for (i, &a) in anem.iter().enumerate() {
                    assert!(pieces.iter().chain(&animals).all(|&o| !overlaps(a, o)), "{tag}: anemone on something");
                    assert!(anem[i + 1..].iter().all(|&o| !overlaps(a, o)), "{tag}: anemones overlap");
                }
                // Crab and eels may stand before a piece, but never the chest or each other.
                for &a in &animals {
                    assert!(chests.iter().all(|&c| !overlaps(a, c)), "{tag}: animal on the chest");
                }
                if let (Some(c), Some(e)) = (sc.crab, colony) {
                    assert!(!overlaps(c, e), "{tag}: crab in the colony");
                }
            }
        }
    }

    #[test]
    fn animals_and_anemones_stand_on_open_level_floor() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                let tag = format!("{name} s{seed}");
                let mut runs: Vec<((f64, f64), f64, f64)> = sc.anemones.iter().map(|&a| ((a - 12.5, a + 12.5), 15.0, 8.0)).collect();
                runs.extend(sc.crab.map(|c| (c, 15.0, 16.0)));
                runs.extend(eel_span(&sc).map(|(a, b)| ((a - 2.5, b + 2.5), 30.0, 12.0)));
                for ((x0, x1), h, var) in runs {
                    let (lo, hi) = t.ground_range(x0, x1).unwrap();
                    assert!(hi - lo <= var + 1e-9, "{tag}: ground varies {} across {x0}..{x1}", hi - lo);
                    assert!(t.cliffs().iter().all(|c| c.x < x0 || c.x > x1), "{tag}: across a cliff");
                    let mut x = x0;
                    while x <= x1 {
                        let mut y = 0.0;
                        while y <= h {
                            assert!(t.wall(x, t.ground(x) - y).is_none(), "{tag}: under a wall at {x}");
                            y += 3.0;
                        }
                        x += 3.0;
                    }
                }
            }
        }
    }

    #[test]
    fn everything_stands_on_shown_floor_inside_the_world() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t) = scene_of(&w, seed);
                let shown: std::collections::BTreeSet<i64> = testkit::shown_floor(&w, &t).iter().map(|x| x.floor() as i64).collect();
                let mut spans: Vec<(f64, f64)> = sc.clusters.clone();
                spans.extend(sc.anemones.iter().map(|&a| (a - 12.5, a + 12.5)));
                spans.extend(sc.crab);
                spans.extend(eel_span(&sc));
                spans.extend(sc.vents.iter().map(|&v| (v - 1.0, v + 1.0)));
                for (a, b) in spans {
                    assert!(a >= w.x_min && b <= w.x_max, "{name} s{seed}: {a}..{b} outside the world");
                    let mut x = a.ceil();
                    while x + 0.5 < b {
                        assert!(shown.contains(&(x as i64)), "{name} s{seed}: {a}..{b} off the shown floor at {x}");
                        x += 1.0;
                    }
                }
            }
        }
    }

    #[test]
    fn reef_takes_at_most_60_percent_and_on_big_layouts_at_least_40_on_average() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let mut sum = 0.0;
            for seed in 0..50u64 {
                let s = new_scene(&w, seed, 0);
                let free = testkit::free_floor(&w, &s.terrain, &s.scene);
                let used: f64 = s.scene.clusters.iter().map(|c| c.1 - c.0).sum();
                assert!(used <= 0.6 * free + 1e-6, "{name} s{seed}: {used} of {free}");
                sum += if free > 0.0 { used / free } else { 0.0 };
            }
            if BIG.contains(&name) {
                assert!(sum / 50.0 >= 0.40, "{name}: average {:.3}", sum / 50.0);
            }
        }
    }

    #[test]
    fn a_chest_has_a_vent_and_the_other_vents_stand_on_free_floor() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50u64 {
                let sc = scene_of(&w, seed).0;
                for chest in sc.pieces.iter().filter(|p| p.kind == PieceKind::Chest) {
                    assert!(sc.vents.iter().any(|&v| (v - chest.x).abs() <= 25.0), "{name} s{seed}: chest without a vent");
                }
                let others: Vec<f64> = sc.vents.iter().copied().filter(|&v| !sc.pieces.iter().any(|p| p.kind == PieceKind::Chest && (v - p.x).abs() <= 25.0)).collect();
                for v in others {
                    let o = (v - 3.0, v + 3.0);
                    assert!(sc.pieces.iter().map(span).chain(sc.clusters.iter().copied()).all(|b| !overlaps(o, b)), "{name} s{seed}: vent {v} on something");
                }
            }
        }
    }

    #[test]
    fn same_inputs_same_scene_everywhere_and_the_hash_covers_the_new_lists() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in [1u64, 2, 3] {
                assert_eq!(new_scene(&w, seed, 0).scene, new_scene(&w, seed, 0).scene, "{name} s{seed}");
            }
        }
        let w = world_of("row3");
        let base = new_scene(&w, 5, 0);
        assert!(!base.scene.corals.is_empty() && !base.scene.boulders.is_empty() && !base.scene.anemones.is_empty() && !base.scene.eels.is_empty() && base.scene.crab.is_some() && !base.scene.visits.is_empty());
        let edits: [(&str, fn(&mut Scene)); 18] = [
            ("piece scale", |s| s.pieces[0].scale += 0.1),
            ("piece seed", |s| s.pieces[0].seed ^= 1),
            ("piece flip", |s| s.pieces[0].flip = !s.pieces[0].flip),
            ("piece kind", |s| s.pieces[0].kind = if s.pieces[0].kind == PieceKind::Chest { PieceKind::Arch } else { PieceKind::Chest }),
            ("coral", |s| s.corals[0].x += 1.0),
            ("glow", |s| s.corals[0].glows = !s.corals[0].glows),
            ("boulder", |s| s.boulders[0].rx += 1.0),
            ("cluster", |s| s.clusters[0].0 += 1.0),
            ("anemone", |s| s.anemones[0] += 1.0),
            ("eel", |s| s.eels[0] += 1.0),
            ("crab", |s| s.crab.as_mut().unwrap().0 += 1.0),
            ("palette", |s| s.corals[0].palette = (s.corals[0].palette + 1) % 6),
            ("visit kind", |s| s.visits[0].kind = if s.visits[0].kind == crate::sim::VisitorKind::Whale { crate::sim::VisitorKind::Turtle } else { crate::sim::VisitorKind::Whale }),
            ("visit start", |s| s.visits[0].start_step += 1),
            ("visit y", |s| s.visits[0].y += 1.0),
            ("visit direction", |s| s.visits[0].left_to_right ^= true),
            ("visit bob", |s| s.visits[0].bob += 1.0),
            ("visit detail", |s| s.visits[0].detail = crate::sim::Detail::Bottle { x: 100.0 }),
        ];
        for (what, edit) in edits {
            let mut st = new_scene(&w, 5, 0);
            let mut sc = (*st.scene).clone();
            edit(&mut sc);
            st.scene = Arc::new(sc);
            assert_ne!(base.hash(), st.hash(), "hash ignores {what}");
        }
        let with_bottle_at = |x: f64| {
            let mut st = base.clone();
            let mut sc = (*st.scene).clone();
            sc.visits[0].detail = crate::sim::Detail::Bottle { x };
            st.scene = Arc::new(sc);
            st.hash()
        };
        assert_ne!(with_bottle_at(100.0), with_bottle_at(101.0), "hash ignores the bottle's x");
        use crate::sim::{Anchor, Detail};
        let with = |detail: Detail| {
            let mut st = base.clone();
            let mut sc = (*st.scene).clone();
            sc.visits[0].detail = detail;
            st.scene = Arc::new(sc);
            st.hash()
        };
        let boat = |x: f64, stay: u64| with(Detail::Boat { anchor: Some(Anchor { x, stay }) });
        assert_ne!(with(Detail::Boat { anchor: None }), with(Detail::None), "hash ignores that it is a boat");
        assert_ne!(boat(100.0, 1200), with(Detail::Boat { anchor: None }), "hash ignores the anchor");
        assert_ne!(boat(100.0, 1200), boat(101.0, 1200), "hash ignores the anchor's x");
        assert_ne!(boat(100.0, 1200), boat(100.0, 1201), "hash ignores the anchor's stay");
        let dives = [100.0, 200.0, 300.0];
        for k in 0..3 {
            let mut moved = dives;
            moved[k] += 1.0;
            assert_ne!(with(Detail::Dolphins { cx: dives }), with(Detail::Dolphins { cx: moved }), "hash ignores dive {k}");
        }
        use crate::geom::V2;
        let diver = |piece: usize, at: [f64; 6]| {
            let [a, b, c, d, e, f] = at;
            with(Detail::Diver { piece, enter: V2::new(a, b), hover: V2::new(c, d), leave: V2::new(e, f) })
        };
        let at = [100.0, -8.0, 200.0, 150.0, 300.0, -8.0];
        assert_ne!(diver(0, at), diver(1, at), "hash ignores the diver's chest");
        for k in 0..6 {
            let mut moved = at;
            moved[k] += 1.0;
            assert_ne!(diver(0, at), diver(0, moved), "hash ignores coordinate {k} of the diver's way");
        }
    }
}
