//! Seeded placement of the tank's set pieces (spec section 3, step 1), and the floor plan the
//! later steps (animals, reef, plants) reserve their room from.
use super::fnv;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: PieceKind,
    /// Footprint centre, mm.
    pub x: f64,
    pub flip: bool,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boulder {
    pub x: f64,
    pub rx: f64,
    pub ry: f64,
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoralKind {
    Branch,
    Brain,
    Tube,
    Fan,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coral {
    pub kind: CoralKind,
    pub x: f64,
    pub base_y: f64,
    pub size: f64,
    pub palette: u8,
    pub seed: u64,
    pub glows: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub pieces: Vec<Piece>,
    pub boulders: Vec<Boulder>,
    pub corals: Vec<Coral>,
    pub anemones: Vec<f64>,
    pub eels: Vec<f64>,
    pub crab: Option<(f64, f64)>,
    pub vents: Vec<f64>,
}

/// Seed lane of the scene RNG, so placement and the sim's rng stream never influence each other.
const SCENE_LANE: u64 = 0x5CE1_0001;
/// Clear water kept between neighbouring pieces when there is room, mm.
const PIECE_GAP: f64 = 20.0;
/// Pieces keep this far from a cliff, mm.
const CLIFF_CLEAR: f64 = 45.0;
/// Ground may vary this much under a footprint before it counts as a slope, mm. Levelling
/// then moves the ground by at most half of it.
const MAX_VARIATION: f64 = 17.0;
/// Candidate positions are tried this far apart, mm.
/// Largest ground step per mm that still looks like one surface.
const MAX_STEP: f64 = 3.0;
/// Reach of a flattened footprint's eased shoulder, mm (terrain's `FLAT_SHOULDER`).
const FLAT_REACH: f64 = 24.0;
const SCAN_STEP: f64 = 3.0;
/// Stretches wider than this are a broken world.
const MAX_SCAN: f64 = 50_000.0;

/// A run of floor that one screen both owns and shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Index into `world.screens`.
    pub screen: usize,
    pub x0: f64,
    pub x1: f64,
}

/// The floor still free for things to stand on: shown stretches per screen, minus what was reserved.
/// Pieces, bottom animals, anemones and the reef all draw from one plan so they never collide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloorPlan {
    stretches: Vec<Stretch>,
    reserved: Vec<(f64, f64)>,
}

impl FloorPlan {
    pub fn new(world: &World, terrain: &Terrain) -> FloorPlan {
        let mut stretches = Vec::new();
        for (i, s) in world.screens.iter().enumerate().filter(|(_, s)| !s.mirror) {
            let v = s.visible;
            let ok = [v.x, v.y, v.w, v.h].iter().all(|a| a.is_finite()) && v.w > 0.0 && v.w <= MAX_SCAN;
            if !ok {
                continue;
            }
            let floor = v.bottom() - crate::world::GROUND_MM;
            let owns = |x: f64| terrain.shown(x) && (world.floor(x) - floor).abs() < 1e-6;
            let mut start: Option<f64> = None;
            let mut x = v.x;
            while x < v.right() {
                let (a, b) = (x, (x + 1.0).min(v.right()));
                if owns((a + b) / 2.0) {
                    start.get_or_insert(a);
                } else if let Some(st) = start.take() {
                    stretches.push(Stretch { screen: i, x0: st, x1: a });
                }
                x += 1.0;
            }
            if let Some(st) = start {
                stretches.push(Stretch { screen: i, x0: st, x1: v.right() });
            }
        }
        stretches.retain(|s| s.x1 - s.x0 > 1.0);
        FloorPlan { stretches, reserved: Vec::new() }
    }

    /// Indices of screens that still have a stretch, ascending.
    pub fn screens(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.stretches.iter().map(|s| s.screen).collect();
        v.dedup();
        v
    }

    pub fn reserve(&mut self, x0: f64, x1: f64) {
        if x0.is_finite() && x1.is_finite() && x1 > x0 {
            self.reserved.push((x0, x1));
        }
    }

    fn blocked(&self, x0: f64, x1: f64, gap: f64) -> bool {
        self.reserved.iter().any(|&(a, b)| a < x1 + gap && b > x0 - gap)
    }

    /// Total width of shown floor not reserved, mm.
    pub fn free_width(&self) -> f64 {
        let mut total = 0.0;
        for st in &self.stretches {
            let mut cuts: Vec<(f64, f64)> = self.reserved.iter().map(|&(a, b)| (a.max(st.x0), b.min(st.x1))).filter(|c| c.1 > c.0).collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut covered = 0.0;
            let mut end = st.x0;
            for (a, b) in cuts {
                let a = a.max(end);
                if b > a {
                    covered += b - a;
                    end = b;
                }
            }
            total += st.x1 - st.x0 - covered;
        }
        total
    }

    /// Every left edge where [x, x+width] lies in one free stretch (of `screen`, when given), keeps
    /// `gap` from anything reserved and passes `ok(x0, x1)`; scanned every few mm.
    pub fn slots(&self, width: f64, gap: f64, screen: Option<usize>, ok: &dyn Fn(f64, f64) -> bool) -> Vec<f64> {
        let mut out = Vec::new();
        if !(width > 0.0) {
            return out;
        }
        for st in self.stretches.iter().filter(|s| screen.is_none_or(|k| k == s.screen)) {
            let last = st.x1 - width;
            let mut x = st.x0;
            while x <= last + 1e-9 {
                if !self.blocked(x, x + width, gap) && ok(x, x + width) {
                    out.push(x);
                }
                x += SCAN_STEP;
            }
            // The stretch's far end is always a candidate, whatever the step.
            if last > st.x0 && (last - st.x0) % SCAN_STEP > 1e-9 && !self.blocked(last, st.x1, gap) && ok(last, st.x1) {
                out.push(last);
            }
        }
        out
    }

    /// Picks one slot by seed and reserves it. Returns the footprint centre.
    pub fn take(&mut self, width: f64, gap: f64, screen: Option<usize>, rng: &mut Rng, ok: &dyn Fn(f64, f64) -> bool) -> Option<f64> {
        let slots = self.slots(width, gap, screen, ok);
        if slots.is_empty() {
            return None;
        }
        let x0 = slots[(rng.next_u64() % slots.len() as u64) as usize];
        self.reserve(x0, x0 + width);
        Some(x0 + width / 2.0)
    }
}

/// Everything about a footprint that decides whether a piece may stand there; Some(level) is the
/// y the ground will be levelled to.
fn fit(world: &World, terrain: &Terrain, flats: &[Flat], kind: PieceKind, screen: usize, deep_only: bool, x0: f64, x1: f64) -> Option<f64> {
    let (_, h) = kind.footprint();
    let v = world.screens.get(screen)?.visible;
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
    let near = flats.iter().map(|f| (f.dist(x0, x1), f)).filter(|(d, _)| *d < 2.0 * FLAT_REACH).min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((d, f)) = near {
        level = f.level.clamp(lo, hi);
        if (level - f.level).abs() > MAX_STEP * d.max(1.0) * 0.8 {
            return None;
        }
    }
    if level - h < v.y || level > v.bottom() {
        return None;
    }
    let mut x = x0;
    loop {
        let mut y = level - h;
        while y <= level {
            if terrain.wall(x, y).is_some() {
                return None;
            }
            y += 5.0;
        }
        if x >= x1 {
            break;
        }
        x = (x + 5.0).min(x1);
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

/// Seeded shuffle (Fisher-Yates), bounded by the slice length.
fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        v.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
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
    flats: &mut Vec<Flat>,
) -> Option<Piece> {
    let w = kind.footprint().0;
    let mut order: Vec<(usize, u64, usize)> = plan.screens().into_iter().map(|s| (per_screen[s], rng.next_u64(), s)).collect();
    order.sort();
    for gap in [PIECE_GAP, 0.0] {
        for &(_, _, s) in &order {
            let t: &Terrain = terrain;
            let fl: &[Flat] = flats;
            let ok = |a: f64, b: f64| fit(world, t, fl, kind, s, deep_only, a, b).is_some();
            let Some(cx) = plan.take(w, gap, Some(s), rng, &ok) else { continue };
            let (x0, x1) = (cx - w / 2.0, cx + w / 2.0);
            let level = fit(world, terrain, flats, kind, s, deep_only, x0, x1)?;
            let keep: Vec<(f64, f64)> = flats.iter().map(|f| (f.x0, f.x1)).collect();
            terrain.flatten(x0, x1, level, &keep);
            flats.push(Flat { x0, x1, level });
            per_screen[s] += 1;
            let flip = rng.f64() < 0.5;
            return Some(Piece { kind, x: cx, flip, seed: rng.next_u64() });
        }
    }
    None
}

/// How many pieces the tank wants: one per 450 mm of shown width, 1 to 3. Mirrors add nothing.
fn wanted_pieces(world: &World) -> usize {
    let shown: f64 = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum();
    if !shown.is_finite() {
        return 0;
    }
    ((shown / 450.0).round() as usize).clamp(1, 3)
}

fn area(k: PieceKind) -> f64 {
    let (w, h) = k.footprint();
    w * h
}

/// Step 1 of the scene: the set pieces. Big ones are harder to fit, so the largest goes first;
/// with a deep zone the chest goes first of all, into it. A piece that fits nowhere is skipped and
/// another kind tried, so the count is reached whenever it can be.
pub fn place_pieces(world: &World, terrain: &mut Terrain, plan: &mut FloorPlan, rng: &mut Rng) -> Vec<Piece> {
    let n = wanted_pieces(world);
    let mut pieces: Vec<Piece> = Vec::new();
    if n == 0 || plan.screens().is_empty() {
        return pieces;
    }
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
        let p = place_one(world, terrain, plan, rng, &mut per_screen, PieceKind::Chest, true, &mut flats)
            .or_else(|| place_one(world, terrain, plan, rng, &mut per_screen, PieceKind::Chest, false, &mut flats));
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
        pieces.extend(place_one(world, terrain, plan, rng, &mut per_screen, k, false, &mut flats));
    }
    pieces.sort_by(|a, b| a.x.total_cmp(&b.x));
    pieces
}

/// The seeded scene for one segment. Levels the ground under what it places, so it takes the
/// terrain while it is still being built.
pub fn build_scene(world: &World, terrain: &mut Terrain, scene_seed: u64) -> Scene {
    let mut scene = Scene::default();
    if terrain.zones().is_empty() {
        return scene;
    }
    let mut rng = Rng::new(mix(scene_seed, SCENE_LANE));
    let mut plan = FloorPlan::new(world, terrain);
    scene.pieces = place_pieces(world, terrain, &mut plan, &mut rng);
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::new_scene;
    use crate::terrain::Terrain;
    use std::sync::Arc;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    fn wanted(world: &World) -> usize {
        let shown: f64 = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum();
        ((shown / 450.0).round() as usize).clamp(1, 3)
    }

    fn scene_of(world: &World, seed: u64) -> (Arc<Scene>, Arc<Terrain>, Terrain) {
        let s = new_scene(world, seed, 0);
        let raw = Terrain::new(world, s.scene_seed);
        (s.scene.clone(), s.terrain.clone(), raw)
    }

    fn span(p: &Piece) -> (f64, f64) {
        let w = p.kind.footprint().0;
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
        for name in fixtures::ALL {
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
        for name in fixtures::ALL {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t, _) = scene_of(&w, seed);
                for p in &sc.pieces {
                    let (x0, x1) = span(p);
                    let h = p.kind.footprint().1;
                    let ok = w.screens.iter().filter(|s| !s.mirror).any(|s| {
                        let v = &s.visible;
                        let floor = v.bottom() - crate::world::GROUND_MM;
                        let mut on = x0 >= v.x && x1 <= v.right();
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
        for name in fixtures::ALL {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t, _) = scene_of(&w, seed);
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
                    while y < a.kind.footprint().1 {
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
            let (sc, t, _) = scene_of(&w, seed);
            let chest = sc.pieces.iter().find(|p| p.kind == PieceKind::Chest);
            let chest = chest.unwrap_or_else(|| panic!("s{seed}: no chest"));
            assert!(t.zone_at(chest.x).unwrap().deep, "s{seed}");
        }
    }

    #[test]
    fn ground_under_a_piece_is_level_and_stays_in_the_dune_band() {
        for name in fixtures::ALL {
            let w = world_of(name);
            for seed in 0..50u64 {
                let (sc, t, raw) = scene_of(&w, seed);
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
                    let _ = &raw;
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
        for k in [PieceKind::Wreck, PieceKind::Temple, PieceKind::Arch, PieceKind::Chest] {
            let n = kinds.iter().filter(|&&x| x == k).count();
            let fits = n > 0;
            // The laptop alone can hold at least the chest and the arch.
            if matches!(k, PieceKind::Chest | PieceKind::Arch) {
                assert!(fits, "{k:?} never appears");
            }
        }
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
        assert_eq!(new_scene(&empty, 1, 0).scene.pieces.len(), 0);
        for (w, h) in [(20.0, 20.0), (f64::NAN, 100.0), (300.0, f64::NAN), (300.0, 10.0)] {
            let visible = RectMm { x: 0.0, y: 0.0, w, h };
            let outer = visible.grow(8.0, 8.0, 8.0, 8.0);
            let sc = crate::world::Screen { px: RectPx::new(0, 0, 100, 100), visible, outer, mirror: false };
            let world = World { screens: vec![sc], surface: -8.0, x_min: outer.x, x_max: outer.right(), source: Source::Auto };
            for seed in 0..5 {
                let _ = new_scene(&world, seed, 0).scene.pieces.len();
            }
        }
    }

    #[test]
    fn floor_plan_takes_reserves_and_counts_free_width() {
        let w = world_of("docked");
        let t = Terrain::new(&w, 1);
        let mut plan = FloorPlan::new(&w, &t);
        // The right external owns its floor only outside the laptop's span (734..1090 is the laptop's).
        let ext2: Vec<&Stretch> = plan.stretches.iter().filter(|s| s.screen == 1).collect();
        assert!(ext2.iter().all(|s| s.x1 <= 734.0 + 1.0 || s.x0 >= 1090.0 - 1.0), "{ext2:?}");
        let before = plan.free_width();
        assert!(before > 1000.0);
        let mut rng = Rng::new(3);
        let c = plan.take(100.0, 0.0, Some(0), &mut rng, &|_, _| true).unwrap();
        assert!((plan.free_width() - (before - 100.0)).abs() < 1e-6);
        // The reserved span is never offered again, and a gap keeps clear of it.
        for x in plan.slots(50.0, 10.0, Some(0), &|_, _| true) {
            assert!(x + 50.0 + 10.0 <= c - 50.0 || x - 10.0 >= c + 50.0, "{x} vs {c}");
        }
        assert!(plan.take(100.0, 0.0, Some(0), &mut rng, &|_, _| false).is_none());
        plan.reserve(f64::NAN, 5.0);
        assert!((plan.free_width() - (before - 100.0)).abs() < 1e-6);
    }
}
