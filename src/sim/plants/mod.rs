//! Plants placed by rules (spec section 3, step 5): kelp, giant kelp, broad-leaf and grass tufts.
//! Everything draws from its own RNG lane, so nothing else in the scene shifts when a rule changes.
//! The floor is scanned every few mm for roots that are legal (shown ground, clear of what the
//! earlier steps put there, no rock hanging over the stem); kelp then stands in loose groups,
//! half of them beside the ends of pieces and reef clusters, the rest spread by strata over all
//! the floor, so no stretch of sand stays bare.
use super::floor_plan::FloorPlan;
use super::place::{shown_width, PieceKind, Scene};
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::{Screen, World};
use std::f64::consts::TAU;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlantKind {
    Kelp,
    GiantKelp,
    Broad,
    Tuft,
}

#[derive(Clone, Debug)]
pub struct Plant {
    pub kind: PlantKind,
    pub x: f64,
    /// `terrain.ground(x)`.
    pub base_y: f64,
    /// Root to tip, mm.
    pub height: f64,
    pub phase: f64,
    /// Colour variant: 0..=2 for tufts, 0..=1 for broad-leaf, 0 for kelp.
    pub palette: u8,
    /// Per-plant noise for the drawing (blade count, stem width, leaf spacing).
    pub seed: u64,
}

const PLANT_LANE: u64 = 0x91A4_0001;
/// Roots are tried this far apart, mm.
const SCAN: f64 = 3.0;
/// Shown width per kelp or broad-leaf (together) and per tuft, mm.
const PER_BIG: f64 = 70.0;
const PER_TUFT: f64 = 45.0;
/// Share of kelp + broad-leaf that is broad-leaf.
const BROAD_SHARE: f64 = 0.3;
/// Footprints, mm: what must stay clear of the things that are not to be hidden.
const KELP_FOOT: f64 = 15.0;
const BROAD_FOOT: f64 = 30.0;
const TUFT_FOOT: f64 = 12.0;
/// Least distance between roots, mm.
const KELP_GAP: f64 = 14.0;
const BROAD_GAP: f64 = 40.0;
const KELP_BROAD_GAP: f64 = 20.0;
const TUFT_GAP: f64 = 14.0;
/// Anemones keep this much clear to either side of their centre, mm.
const ANEMONE_CLEAR: f64 = 14.0;
/// Rock-free margin beside the stem, and how far up it is checked, mm.
const SIDE: f64 = 3.5;
const KELP_UP: f64 = 25.0;
const SMALL_UP: f64 = 20.0;
/// Kelp heights, mm, and the share of the water column they may take.
const KELP_H: (f64, f64) = (93.0, 177.0);
const KELP_MIN: f64 = 40.0;
const KELP_COLUMN: f64 = 0.7;
const BROAD_H: (f64, f64) = (30.0, 51.0);
const TUFT_H: (f64, f64) = (12.0, 30.0);
/// How far giant kelp sways near its top, mm, and how far its top may be from the screen's edge.
pub const SWAY: f64 = 25.0;
/// Most giant stems on one side of the trench.
const GIANT_PER_SIDE: usize = 3;
/// A giant's top reaches this far up the screen above, as a share of its height.
const GIANT_TOP: (f64, f64) = (0.4, 0.7);
/// The screen above must end at least this far over the root, mm.
const GIANT_ABOVE: f64 = 100.0;
/// Gaps between the stems of a kelp group, mm.
const GROUP_GAP: (f64, f64) = (18.0, 45.0);
/// Gaps between giant stems of a group, mm: irregular, so the group does not read as a fence.
const GIANT_GAP: (f64, f64) = (18.0, 35.0);
/// A kelp group is framed to a piece or cluster end when its anchor is this near it, mm.
const FRAME_REACH: f64 = 30.0;

/// Which x-ranges of the finished scene plants may not stand over.
struct Exclusions {
    /// Every plant: the central half of a wreck or temple, the chest, the crab's path, the anemones
    /// and the eel colony.
    all: Vec<(f64, f64)>,
    /// Kelp, giant kelp and broad-leaf only (tufts may stand at their feet): a temple's standing
    /// part with the clearance its stems need, and an arch's footprint but for its very edge.
    tall: Vec<(f64, f64)>,
}

/// Stem to temple column, mm: kelp leaves reach 18-20 mm sideways, so the stem stands this far out
/// for the columns to show.
const COLUMN_CLEAR: f64 = 12.0;
/// How far in from its footprint's edge an arch lets kelp stand, mm.
const ARCH_EDGE: f64 = 8.0;

fn exclusions(scene: &Scene) -> Exclusions {
    let mut all = Vec::new();
    let mut tall = Vec::new();
    for p in &scene.pieces {
        let (a, b) = p.span();
        if p.kind == PieceKind::Chest {
            all.push((a, b));
        } else {
            let q = (b - a) / 4.0;
            all.push((a + q, b - q));
        }
        // `overlaps` adds half a footprint to each side, so these ranges are narrower by that much.
        if let Some((sa, sb)) = p.standing_span() {
            tall.push((sa - COLUMN_CLEAR + KELP_FOOT / 2.0, sb + COLUMN_CLEAR - KELP_FOOT / 2.0));
        } else if p.kind == PieceKind::Arch {
            tall.push((a + ARCH_EDGE + KELP_FOOT / 2.0, b - ARCH_EDGE - KELP_FOOT / 2.0));
        }
    }
    all.extend(scene.anemones.iter().map(|&a| (a - ANEMONE_CLEAR, a + ANEMONE_CLEAR)));
    all.extend(scene.crab);
    if let (Some(lo), Some(hi)) = (scene.eels.iter().cloned().reduce(f64::min), scene.eels.iter().cloned().reduce(f64::max)) {
        all.push((lo, hi));
    }
    Exclusions { all, tall }
}

/// Top of the water column shown at `x`: the highest visible edge of a screen over it, mm.
fn column_top(world: &World, x: f64) -> f64 {
    let top = world.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(x)).map(|s| s.visible.y).fold(f64::INFINITY, f64::min);
    top.max(world.surface)
}

/// No rock beside or over the stem for `up` mm above the root.
fn clear_above(t: &Terrain, x: f64, base: f64, up: f64) -> bool {
    let mut d = 0.5;
    loop {
        let y = base - d;
        if [-SIDE, 0.0, SIDE].iter().any(|&dx| t.wall(x + dx, y).is_some()) {
            return false;
        }
        if d >= up {
            return true;
        }
        d = (d + 1.0).min(up);
    }
}

/// The screen a giant at `x` grows up towards: the nearest one above whose visible x-range holds
/// the stem and its sway.
fn upper_screen(world: &World, x: f64, base: f64) -> Option<&Screen> {
    let fits = |s: &&Screen| {
        let v = &s.visible;
        !s.mirror && v.h.is_finite() && v.h > 0.0 && v.contains_x(x - SWAY) && v.contains_x(x + SWAY) && v.bottom() < base - GIANT_ABOVE
    };
    world.screens.iter().filter(fits).max_by(|a, b| a.visible.bottom().total_cmp(&b.visible.bottom()))
}

/// Where the top of a giant at `x` is for `k` (a share of the upper screen's height), if it has a screen above.
fn giant_top(world: &World, x: f64, base: f64, k: f64) -> Option<f64> {
    let s = upper_screen(world, x, base)?;
    Some((s.visible.bottom() - k * s.visible.h).max(world.surface + 5.0))
}

/// No wall anywhere on the way up to `top`: the sway grows from `SIDE` at the root to `SWAY` at the tip.
fn giant_clear(t: &Terrain, x: f64, base: f64, top: f64) -> bool {
    let h = base - top;
    if !(h > 0.0) {
        return false;
    }
    let mut y = base - 1.0;
    while y >= top {
        let fr = (base - y) / h;
        let w = SIDE + (SWAY - SIDE) * fr * fr;
        if [-w, 0.0, w].iter().any(|&dx| t.wall(x + dx, y).is_some()) {
            return false;
        }
        y -= 4.0;
    }
    true
}

fn overlaps(ex: &[(f64, f64)], x: f64, foot: f64) -> bool {
    ex.iter().any(|&(a, b)| a < x + foot / 2.0 && b > x - foot / 2.0)
}

/// The legal root positions per kind, ascending.
struct Pools {
    kelp: Vec<f64>,
    broad: Vec<f64>,
    tuft: Vec<f64>,
    /// Giant kelp: deep floor with a screen above and no wall on the way up.
    giant: Vec<f64>,
}

fn pools(world: &World, t: &Terrain, scene: &Scene, roots: &[f64]) -> Pools {
    let ex = exclusions(scene);
    let tall_clear = |x: f64, foot: f64| !overlaps(&ex.all, x, foot) && !overlaps(&ex.tall, x, foot);
    let mut p = Pools { kelp: Vec::new(), broad: Vec::new(), tuft: Vec::new(), giant: Vec::new() };
    for (i, &x) in roots.iter().enumerate() {
        let base = t.ground(x);
        let deep = t.zone_at(x).is_some_and(|z| z.deep);
        let col = base - column_top(world, x);
        // Kelp that is not giant is rare in a trench: one root in four stays.
        let few = !deep || i % 4 == 0;
        // Never in the middle third of a trench, where it would hide the view across.
        let middle = t.zone_at(x).is_some_and(|z| deep && z.x0.is_finite() && z.x1.is_finite() && (x - z.x0) / (z.x1 - z.x0) > 1.0 / 3.0 && (x - z.x0) / (z.x1 - z.x0) < 2.0 / 3.0);
        if tall_clear(x, KELP_FOOT) {
            if deep && upper_screen(world, x, base).is_some() {
                let top = giant_top(world, x, base, GIANT_TOP.1).unwrap_or(base);
                if giant_clear(t, x, base, top) {
                    p.giant.push(x);
                }
            }
            if few && !middle && col * KELP_COLUMN >= KELP_MIN && clear_above(t, x, base, KELP_UP) {
                p.kelp.push(x);
            }
        }
        if few && tall_clear(x, BROAD_FOOT) && col * KELP_COLUMN >= BROAD_H.0 / 2.0 && clear_above(t, x, base, SMALL_UP) {
            p.broad.push(x);
        }
        if !overlaps(&ex.all, x, TUFT_FOOT) && col * 0.5 >= TUFT_H.0 / 2.0 && clear_above(t, x, base, SMALL_UP) {
            p.tuft.push(x);
        }
    }
    p
}

/// Every plant standing so far, to keep roots apart.
struct Garden<'a> {
    world: &'a World,
    terrain: &'a Terrain,
    rng: Rng,
    plants: Vec<Plant>,
}

impl Garden<'_> {
    fn apart(&self, kind: PlantKind, x: f64) -> bool {
        let big = |k: PlantKind| matches!(k, PlantKind::Kelp | PlantKind::GiantKelp);
        self.plants.iter().all(|p| {
            let gap = match (kind, p.kind) {
                (PlantKind::Tuft, PlantKind::Tuft) => TUFT_GAP,
                (PlantKind::Tuft, _) | (_, PlantKind::Tuft) => 0.0,
                (PlantKind::Broad, PlantKind::Broad) => BROAD_GAP,
                (a, b) if big(a) && big(b) => KELP_GAP,
                _ => KELP_BROAD_GAP,
            };
            (p.x - x).abs() >= gap
        })
    }

    /// Plants `kind` at `x` if it is clear of the others; `top` is a giant's tip.
    fn add(&mut self, kind: PlantKind, x: f64, top: Option<f64>) -> bool {
        if !self.apart(kind, x) {
            return false;
        }
        let base_y = self.terrain.ground(x);
        let col = base_y - column_top(self.world, x);
        let r = &mut self.rng;
        let height = match kind {
            PlantKind::Kelp => r.range(KELP_H.0, KELP_H.1).min(col * KELP_COLUMN),
            PlantKind::GiantKelp => top.map_or(0.0, |t| base_y - t),
            PlantKind::Broad => r.range(BROAD_H.0, BROAD_H.1).min(col * KELP_COLUMN),
            PlantKind::Tuft => r.range(TUFT_H.0, TUFT_H.1).min(col * 0.5),
        };
        let min = match kind {
            PlantKind::Kelp => KELP_MIN,
            PlantKind::Broad => BROAD_H.0 / 2.0,
            PlantKind::Tuft => TUFT_H.0 / 2.0,
            PlantKind::GiantKelp => 1.0,
        };
        if !(height >= min) {
            return false;
        }
        let palette = match kind {
            PlantKind::Tuft => match r.next_u64() % 100 {
                0..=69 => 0,
                70..=84 => 1,
                _ => 2,
            },
            PlantKind::Broad => (r.next_u64() % 2) as u8,
            _ => 0,
        };
        let (phase, seed) = (r.range(0.0, TAU), r.next_u64());
        self.plants.push(Plant { kind, x, base_y, height, phase, palette, seed });
        true
    }

    fn count(&self, kinds: &[PlantKind]) -> usize {
        self.plants.iter().filter(|p| kinds.contains(&p.kind)).count()
    }

    /// A random entry of `pool[lo..hi]` that `ok` accepts, a few tries.
    fn pick(&mut self, pool: &[f64], lo: usize, hi: usize, ok: &dyn Fn(&Garden, f64) -> bool) -> Option<f64> {
        if lo >= hi {
            return None;
        }
        for _ in 0..8 {
            let x = pool[lo + (self.rng.next_u64() % (hi - lo) as u64) as usize];
            if ok(self, x) {
                return Some(x);
            }
        }
        None
    }

    /// One root per stratum of `pool`, `n` strata of equal numbers of positions: the whole floor
    /// gets its share, whatever pieces stand on it.
    fn strata(&mut self, pool: &[f64], n: usize, ok: &dyn Fn(&Garden, f64) -> bool) -> Vec<f64> {
        let mut out = Vec::new();
        for i in 0..n {
            let (lo, hi) = (i * pool.len() / n.max(1), (i + 1) * pool.len() / n.max(1));
            if let Some(x) = self.pick(pool, lo, hi, ok) {
                out.push(x);
            }
        }
        out
    }
}

/// The pool entry nearest `x` if within one scan step.
fn snap(pool: &[f64], x: f64) -> Option<f64> {
    let i = pool.partition_point(|&p| p < x);
    [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|j| pool.get(j)).copied().filter(|p| (p - x).abs() <= SCAN).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
}

/// Walks from `anchor` in `dir`, one stem per `gap`, up to `size` stems; `plant` takes the root
/// it is offered and says whether it stood. Roots that are not in the pool end the walk.
fn walk(g: &mut Garden, pool: &[f64], anchor: f64, dir: f64, size: usize, gap: (f64, f64), plant: &mut dyn FnMut(&mut Garden, f64) -> bool) -> usize {
    let (mut x, mut stood) = (anchor, 0);
    for i in 0..size {
        if i > 0 {
            x += dir * g.rng.range(gap.0, gap.1);
        }
        let Some(s) = snap(pool, x) else { break };
        if plant(g, s) {
            stood += 1;
        } else if i == 0 {
            break;
        }
    }
    stood
}

/// The part of a deep zone's width that holds giant kelp on each side; the middle 30% stays open
/// so the chest, the fish and the view across the trench are not hidden.
const GIANT_SIDE: f64 = 0.35;
/// Stems of one side stand low and high in turn, as shares of the screen above: no two neighbours
/// end at nearly the same height, which would read as a fence.
const GIANT_LOW: (f64, f64) = (GIANT_TOP.0, 0.5);
const GIANT_HIGH: (f64, f64) = (0.6, GIANT_TOP.1);

/// One side's group: starts at the wall end of `band` and grows inward (`dir`), up to `size` stems.
/// A first root that is not legal moves the start on into the band, a few times.
fn giant_group(g: &mut Garden, band: &[f64], dir: f64, size: usize) -> usize {
    let mut starts: Vec<f64> = band.to_vec();
    if dir < 0.0 {
        starts.reverse();
    }
    // The wall end of the band, within 15 mm of the first root; later tries start further in.
    let mut high = g.rng.next_u64() % 2 == 0;
    for t in 0..6 {
        let reach = if t == 0 { 5 } else { 40 };
        let Some(&start) = starts.get((g.rng.next_u64() % reach.min(starts.len().max(1)) as u64) as usize) else { return 0 };
        let stood = walk(g, band, start, dir, size, GIANT_GAP, &mut |g, x| {
            let (lo, hi) = if high { GIANT_HIGH } else { GIANT_LOW };
            let (k, base) = (g.rng.range(lo, hi), g.terrain.ground(x));
            let top = giant_top(g.world, x, base, k);
            let ok = top.is_some_and(|t| giant_clear(g.terrain, x, base, t)) && g.add(PlantKind::GiantKelp, x, top);
            high ^= ok;
            ok
        });
        if stood > 0 {
            return stood;
        }
    }
    0
}

/// Giant kelp frames the deepest trench: 4 to 6 stems, at most 3 a side, each side a group that
/// starts near its wall and grows inward. Only legal roots in the outer 35% of the zone are used,
/// a side without any gets fewer stems (none is made up elsewhere), and the middle stays open.
fn giants(g: &mut Garden, pool: &[f64]) {
    // The deep zone with the most legal roots.
    let mut best: Option<(&crate::terrain::Zone, usize)> = None;
    for z in g.terrain.zones().iter().filter(|z| z.deep && z.x0.is_finite() && z.x1.is_finite()) {
        let n = pool.iter().filter(|&&x| x >= z.x0 && x <= z.x1).count();
        if n > best.map_or(0, |b| b.1) {
            best = Some((z, n));
        }
    }
    let Some((z, _)) = best else { return };
    let w = z.x1 - z.x0;
    let side = |lo: f64, hi: f64| -> Vec<f64> { pool.iter().copied().filter(|&x| x >= lo && x <= hi).collect() };
    let left = side(z.x0, z.x0 + GIANT_SIDE * w);
    let right = side(z.x1 - GIANT_SIDE * w, z.x1);
    let want = (4 + g.rng.next_u64() % 3) as usize;
    let first_left = g.rng.next_u64() % 2 == 0;
    let (a, b) = (want / 2, want - want / 2);
    let sizes = if first_left { [a, b] } else { [b, a] };
    let sides = if first_left { [(&left, 1.0), (&right, -1.0)] } else { [(&right, -1.0), (&left, 1.0)] };
    for (j, &(band, dir)) in sides.iter().enumerate() {
        giant_group(g, band, dir, sizes[j].min(GIANT_PER_SIDE));
    }
}

/// Kelp (not giant): `want` stems in groups of two or three. Half the groups are anchored beside the
/// end of a piece or cluster and grow away from it; the rest start in strata over all the floor.
fn kelp(g: &mut Garden, pool: &[f64], scene: &Scene, want: usize) {
    if want == 0 || pool.is_empty() {
        return;
    }
    let mut left = want;
    let groups = (want as f64 / 2.5).ceil() as usize;
    let framed = groups / 2;
    let mut ends: Vec<(f64, f64)> = Vec::new();
    for (a, b) in scene.pieces.iter().filter(|p| p.kind != PieceKind::Chest).map(|p| p.span()).chain(scene.clusters.iter().copied()) {
        ends.push((a, -1.0));
        ends.push((b, 1.0));
    }
    super::shuffle(&mut ends, &mut g.rng);
    let mut anchors: Vec<(f64, f64)> = Vec::new();
    for &(end, dir) in &ends {
        if anchors.len() >= framed {
            break;
        }
        let near: Vec<f64> = pool.iter().copied().filter(|x| (x - end).abs() <= FRAME_REACH).collect();
        if let Some(x) = g.pick(&near, 0, near.len(), &|g, x| g.apart(PlantKind::Kelp, x)) {
            anchors.push((x, dir));
        }
    }
    let spread = g.strata(pool, groups - framed.min(groups), &|g, x| g.apart(PlantKind::Kelp, x));
    for x in spread {
        let dir = if g.rng.next_u64() % 2 == 0 { -1.0 } else { 1.0 };
        anchors.push((x, dir));
    }
    for (x, dir) in anchors {
        let size = 2 + (g.rng.next_u64() % 2) as usize;
        let want = size.min(left);
        left -= walk(g, pool, x, dir, want, GROUP_GAP, &mut |g, x| g.add(PlantKind::Kelp, x, None));
    }
    // Stems that did not fit their group go singly into the floor, strata first.
    for _ in 0..4 {
        if left == 0 {
            break;
        }
        for x in g.strata(pool, left, &|g, x| g.apart(PlantKind::Kelp, x)) {
            if left > 0 && g.add(PlantKind::Kelp, x, None) {
                left -= 1;
            }
        }
    }
    sweep(g, pool, PlantKind::Kelp, left);
}

/// What strata could not place: the roots of `pool` in random order until `left` more stand.
fn sweep(g: &mut Garden, pool: &[f64], kind: PlantKind, left: usize) -> usize {
    let mut order = pool.to_vec();
    super::shuffle(&mut order, &mut g.rng);
    let mut stood = 0;
    for x in order {
        if stood >= left {
            break;
        }
        stood += usize::from(g.add(kind, x, None));
    }
    stood
}

/// `want` singles of `kind` spread by strata over `pool`, retried a few times for what did not fit.
fn singles(g: &mut Garden, pool: &[f64], kind: PlantKind, want: usize) {
    let mut left = want;
    for _ in 0..4 {
        if left == 0 || pool.is_empty() {
            return;
        }
        for x in g.strata(pool, left, &|g, x| g.apart(kind, x)) {
            if left > 0 && g.add(kind, x, None) {
                left -= 1;
            }
        }
    }
    sweep(g, pool, kind, left);
}

/// Step 5 of the scene: the plants. Pure in `(world, terrain, scene, scene_seed)`.
pub fn place_plants(world: &World, terrain: &Terrain, scene: &Scene, scene_seed: u64) -> Vec<Plant> {
    let plan = FloorPlan::new(world, terrain);
    let mut roots: Vec<f64> = plan.slots(1.0, 0.0, None, &|_, _| true).into_iter().map(|x| x + 0.5).collect();
    roots.sort_by(f64::total_cmp);
    roots.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let pool = pools(world, terrain, scene, &roots);
    let room = shown_width(world).min(roots.len() as f64 * SCAN);
    let n_big = (room / PER_BIG).round() as usize;
    let n_broad = (n_big as f64 * BROAD_SHARE).round() as usize;
    let mut g = Garden { world, terrain, rng: Rng::new(mix(scene_seed, PLANT_LANE)), plants: Vec::new() };
    giants(&mut g, &pool.giant);
    let n_kelp = (n_big - n_broad).saturating_sub(g.count(&[PlantKind::GiantKelp]));
    kelp(&mut g, &pool.kelp, scene, n_kelp);
    singles(&mut g, &pool.broad, PlantKind::Broad, n_broad);
    singles(&mut g, &pool.tuft, PlantKind::Tuft, (room / PER_TUFT).round() as usize);
    let mut plants = g.plants;
    plants.sort_by(|a, b| (a.kind, a.x).partial_cmp(&(b.kind, b.x)).unwrap_or(std::cmp::Ordering::Equal));
    plants
}
