//! Reef clusters (spec section 3, step 4): a boulder (sometimes with a smaller one leaning on it)
//! and two to four corals, placed on the floor the earlier steps left free until about 60% of it
//! is used.
use super::floor_plan::FloorPlan;
use super::place::open_ground;
use super::shuffle;
use crate::rng::Rng;
use crate::terrain::Terrain;
use crate::world::World;

/// Art pixel in mm.
const PX: f64 = 1.5;
/// Cluster widths, mm.
const CLUSTER_MIN: f64 = 70.0;
const CLUSTER_MAX: f64 = 130.0;
/// Clear floor between a cluster and its neighbours, mm.
const CLUSTER_GAP: f64 = 4.0;
/// Share of the free floor the reef may take. Slightly under 60% so rounding never crosses it.
const REEF_SHARE: f64 = 0.595;
/// Ground may vary this much under a cluster, mm.
const MAX_VARIATION: f64 = 24.0;
/// Tallest thing in a cluster is checked against walls up to this height, mm.
const SITE_HEIGHT: f64 = 45.0;
/// Arrangements tried per site; the fullest one is kept.
const ATTEMPTS: usize = 40;
/// Most corals in a cluster.
const MAX_CORALS: usize = 4;
/// Clusters this wide may hold a second, smaller boulder, mm.
const PAIR_MIN: f64 = 84.0;
const MAX_CLUSTERS: usize = 400;
/// Corals of one cluster may overlap, but their roots stay this far apart, mm, and no more than
/// this share of the smaller one is covered, so each still reads as itself.
const MIN_ROOT_GAP: f64 = 9.0;
const MAX_COVERED: f64 = 0.45;
/// A boulder is sunk this far below the lowest ground under its middle, mm.
const BOULDER_SINK: f64 = 3.0;
/// The renderer heaps sand this far beyond a boulder's flanks, mm.
pub const SAND_SKIRT: f64 = 6.0;
/// A rock coral's root lies inside the ellipse scaled by this; the noisy silhouette never
/// shrinks below `SILHOUETTE_INNER`.
const ROOT_ELLIPSE: f64 = 0.8;
pub const SILHOUETTE_INNER: f64 = 0.89;
pub const PALETTES: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boulder {
    /// Centre x, mm.
    pub x: f64,
    /// Half width and height above its base, mm (mockup rx 11-22, ry 8-24 art px).
    pub rx: f64,
    pub ry: f64,
    pub seed: u64,
}

impl Boulder {
    /// y of the base line: the lowest ground under the middle of the boulder plus a few mm of
    /// sinking, so it never floats over a dip. Renderer and placement both use this.
    pub fn base_y(&self, terrain: &Terrain) -> f64 {
        let low = terrain.ground_range(self.x - 0.6 * self.rx, self.x + 0.6 * self.rx).map_or_else(|| terrain.ground(self.x), |(_, low)| low);
        low + BOULDER_SINK
    }

    /// The point (x, y) lies inside the silhouette whatever the edge noise does, given base `by`.
    pub fn holds(&self, by: f64, x: f64, y: f64) -> bool {
        let (u, v) = ((x - self.x) / self.rx, (y - by) / self.ry);
        y <= by && u * u + v * v < SILHOUETTE_INNER
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoralKind {
    Branch,
    Brain,
    Tube,
    Fan,
    Table,
}

impl CoralKind {
    /// Can grow on a boulder (the rest stand on sand only).
    pub fn rockable(self) -> bool {
        matches!(self, CoralKind::Branch | CoralKind::Tube | CoralKind::Fan)
    }
}

/// `size` is mm and means the main dimension of the mockup function:
/// Branch = length of the first segment (mockup l 6-9 px); Brain = radius (6-10 px);
/// Tube = total width of the group (3-5 tubes of 5 px; `x` is the group's centre);
/// Fan = radius (15-19 px); Table = half width of the lower plate (14-16 px).
/// `x` is the centre, `base_y` the y of the root (the sand plus 3 mm, or a point inside its boulder).
/// `palette` is 0..6: pink, orange, violet, red, teal, gold (mockup `CS` order).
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

/// One stroke of a branch coral in art px about its root (y grows down).
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub width: i32,
    /// The last stroke of its arm: the renderer lights its tip.
    pub tip: bool,
}

/// What a coral draws, in mm: `left` and `right` of its `x`, `up` above its `base_y`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f64,
    pub right: f64,
    pub up: f64,
}

impl Bounds {
    /// What the same drawing takes on a screen whose art pixels are `k` times the nominal ones.
    pub fn scaled(self, k: f64) -> Bounds {
        Bounds { left: self.left * k, right: self.right * k, up: self.up * k }
    }
}

impl Coral {
    /// The strokes of a branch coral: the mockup's `branch` with this coral's own seed. Renderer
    /// and placement share it, so a coral is fitted by what it really draws. The worst case over
    /// all seeds is 2.8 times the first segment to each side, which left room for few corals.
    pub fn branch_strokes(&self, draw: &mut dyn FnMut(Stroke)) {
        let mut rng = Rng::new(self.seed);
        // Mockup angle -1.4..-1.75, width 3-4, depth 3-4.
        let angle = rng.range(-1.75, -1.4);
        let (width, depth) = (3 + ((self.seed >> 8) % 2) as i32, 3 + ((self.seed >> 16) % 2) as i32);
        grow(&mut rng, (0.0, 0.0), angle, (self.size / PX + 0.5).floor(), width, depth, draw);
    }

    /// Conservative bounds in mm of what the mockup function draws for this coral, line thickness
    /// included.
    pub fn bounds(&self) -> Bounds {
        let s = self.size;
        let even = |half: f64, up: f64| Bounds { left: half, right: half, up };
        match self.kind {
            CoralKind::Branch => {
                let mut b = even(0.0, 0.0);
                self.branch_strokes(&mut |s| {
                    let pad = f64::from(s.width) / 2.0 + 1.0;
                    for (x, y) in [s.from, s.to] {
                        b.left = b.left.max((pad - x) * PX);
                        b.right = b.right.max((pad + x) * PX);
                        b.up = b.up.max((1.0 - y) * PX);
                    }
                });
                b
            }
            // x in -r-2..r+2, y in -r..3, lying on the ground line 2-3 px above `base_y`.
            CoralKind::Brain => even(s + 2.0 * PX, s + 3.0 * PX),
            // 3-5 tubes of 5 px with a 1 px cap on each side and 1 px jitter; each up to 24 px plus 2 cap rows.
            CoralKind::Tube => even(s / 2.0 + 2.0 * PX, 26.0 * PX),
            // Rays up to 1.06 r at angles -2.75..-0.4 rad (cos 0.924); the stem is 5 px.
            CoralKind::Fan => even(0.98 * s + PX, 1.06 * s + PX),
            // Lower plate half width w, upper plate shifted 3 px; 18 px up with the plate's curve.
            CoralKind::Table => even(s + 2.0 * PX, 19.0 * PX),
        }
    }
}

/// One segment and everything growing out of its end. The depth falls by one per level, so the
/// recursion ends after at most five.
fn grow(rng: &mut Rng, from: (f64, f64), angle: f64, len: f64, width: i32, depth: i32, draw: &mut dyn FnMut(Stroke)) {
    let to = (from.0 + angle.cos() * len, from.1 + angle.sin() * len);
    draw(Stroke { from, to, width, tip: depth <= 0 });
    if depth <= 0 {
        return;
    }
    let n = 2 + usize::from(rng.f64() > 0.6);
    for i in 0..n {
        let turn = (i as f64 - (n as f64 - 1.0) / 2.0) * rng.range(0.55, 0.85) + rng.range(-0.12, 0.12);
        let next = len * rng.range(0.62, 0.85);
        grow(rng, to, angle + turn, next, (width - 1).max(1), depth - 1, draw);
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reef {
    /// One or two per cluster, ascending by x.
    pub boulders: Vec<Boulder>,
    pub clusters: Vec<(f64, f64)>,
    pub corals: Vec<Coral>,
}

fn coral_size(kind: CoralKind, rng: &mut Rng) -> f64 {
    match kind {
        CoralKind::Branch => rng.range(6.0, 9.0) * PX,
        CoralKind::Brain => rng.range(6.0, 10.0) * PX,
        CoralKind::Tube => (3 + rng.next_u64() % 3) as f64 * 5.0 * PX,
        CoralKind::Fan => rng.range(15.0, 19.0) * PX,
        CoralKind::Table => rng.range(14.0, 16.0) * PX,
    }
}

/// One arranged cluster: its boulders, the biggest first, and its corals.
type Cluster = (Vec<Boulder>, Vec<Coral>);

/// The site a cluster is arranged on: [x0, x1] of a screen whose visible top is `top`, mm. Boulders
/// and corals are fitted at the size they are drawn, `scale` times their mm.
#[derive(Clone, Copy)]
struct Site<'a> {
    terrain: &'a Terrain,
    /// How much bigger than its mm size everything is drawn on this screen (`Screen::art_scale`).
    scale: f64,
    top: f64,
    x0: f64,
    x1: f64,
}

/// The fullest of a few dozen random arrangements, or None when none works (a boulder that is too
/// tall, no room for two corals).
fn arrange(site: Site, rng: &mut Rng) -> Option<Cluster> {
    let want = MAX_CORALS - usize::from(rng.f64() < 0.4);
    let mut best: Option<Cluster> = None;
    for _ in 0..ATTEMPTS {
        let Some(c) = try_cluster(site, rng, want) else { continue };
        let full = c.1.len() >= want;
        if best.as_ref().is_none_or(|b| c.1.len() > b.1.len()) {
            best = Some(c);
        }
        if full {
            break;
        }
    }
    best
}

/// The main boulder, off centre but with room for corals on both sides of it, and in wide
/// clusters often a smaller one leaning on its roomier side.
fn boulders(site: Site, rng: &mut Rng) -> Vec<Boulder> {
    let (x0, x1) = (site.x0, site.x1);
    let w = x1 - x0;
    // Big enough to carry the cluster: a lower one drowns behind its own corals.
    let rx = rng.range(13.0 * PX, (0.32 * w).clamp(13.0 * PX + 0.1, 22.0 * PX));
    let ry = rng.range(12.0 * PX, 24.0 * PX);
    // The side margin also covers the boulder drawn up to a third wider (scale 1.33, the coarsest
    // screens there are); likewise the sand skirt beside the second one.
    let side = 0.3 * (w - 2.0 * rx).max(0.0);
    let x = rng.range(x0 + rx + side, x1 - rx - side);
    let mut out = vec![Boulder { x, rx, ry, seed: rng.next_u64() }];
    if w >= PAIR_MIN && rng.f64() < 0.6 {
        let (rx2, ry2) = (rng.range(11.0, 13.0) * PX, rng.range(8.0, 10.0) * PX);
        let dir = if x - x0 > x1 - x { -1.0 } else { 1.0 };
        let x2 = x + dir * (rx + rx2) * rng.range(0.7, 0.9);
        // The sand heaped against it stays inside the cluster too.
        if x2 - rx2 >= x0 + SAND_SKIRT && x2 + rx2 <= x1 - SAND_SKIRT && ry > ry2 + 2.0 * PX {
            out.push(Boulder { x: x2, rx: rx2, ry: ry2, seed: rng.next_u64() });
        }
    }
    out
}

/// One random arrangement aiming at `want` corals of different kinds and colours: one or two on
/// the rock, the others on the sand. `reads_beside` alone spreads them over both sides.
fn try_cluster(site: Site, rng: &mut Rng, want: usize) -> Option<Cluster> {
    let rocks = boulders(site, rng);
    if rocks.iter().any(|b| b.base_y(site.terrain) - b.ry * site.scale < site.top + 2.0) {
        return None;
    }
    let mut kinds = [CoralKind::Branch, CoralKind::Brain, CoralKind::Tube, CoralKind::Fan, CoralKind::Table];
    shuffle(&mut kinds, rng);
    // The first coral goes on the rock, so it must be one that can.
    let first = kinds.iter().position(|k| k.rockable()).unwrap_or(0);
    kinds.swap(0, first);
    let mut palettes: Vec<u8> = (0..PALETTES).collect();
    shuffle(&mut palettes, rng);
    let mut want_rock = 1 + (rng.next_u64() % 2) as usize;
    let mut corals: Vec<Coral> = Vec::new();
    for (i, &kind) in kinds.iter().enumerate() {
        if corals.len() >= want {
            break;
        }
        let rock = kind.rockable() && want_rock > 0;
        // Only the narrowest group of tubes has a whole boulder top to stand on.
        let size = if rock && kind == CoralKind::Tube { 15.0 * PX } else { coral_size(kind, rng) };
        let mut c = Coral { kind, x: 0.0, base_y: 0.0, size, palette: palettes[i], seed: rng.next_u64(), glows: false };
        let b = c.bounds().scaled(site.scale);
        for _ in 0..8 {
            let root = if rock { root_on_rock(site, &rocks, &c, b, rng) } else { root_on_sand(site, &rocks, &c, b, rng) };
            let Some((x, base_y)) = root else { continue };
            (c.x, c.base_y) = (x, base_y);
            if base_y - b.up < site.top + 1.0 || corals.iter().any(|o| !reads_beside(&c, o)) {
                continue;
            }
            corals.push(c);
            want_rock -= usize::from(rock);
            break;
        }
        if i == 0 && corals.is_empty() {
            return None;
        }
    }
    (corals.len() >= 2).then_some((rocks, corals))
}

/// Two corals of a cluster can overlap and still be told apart: roots clear of each other, and
/// not too much of the smaller one's box inside the other's.
fn reads_beside(a: &Coral, b: &Coral) -> bool {
    if (a.x - b.x).abs() < MIN_ROOT_GAP {
        return false;
    }
    let (p, q) = (a.bounds(), b.bounds());
    let w = (a.x + p.right).min(b.x + q.right) - (a.x - p.left).max(b.x - q.left);
    let h = a.base_y.min(b.base_y) - (a.base_y - p.up).max(b.base_y - q.up);
    let area = |r: Bounds| (r.left + r.right) * r.up;
    w.max(0.0) * h.max(0.0) <= MAX_COVERED * area(p).min(area(q))
}

/// Half the width a coral stands on, mm: tubes side by side all need rock under them, the others
/// have one stem.
pub(super) fn stand(c: &Coral) -> f64 {
    if c.kind == CoralKind::Tube {
        c.size / 2.0 - PX
    } else {
        0.0
    }
}

/// Root inside a boulder's silhouette, near its top, with the whole coral inside the cluster.
fn root_on_rock(site: Site, rocks: &[Boulder], coral: &Coral, c: Bounds, rng: &mut Rng) -> Option<(f64, f64)> {
    let b = rocks.get((rng.next_u64() % rocks.len().max(1) as u64) as usize)?;
    let (lo, hi) = ((b.x - 0.55 * b.rx).max(site.x0 + c.left), (b.x + 0.55 * b.rx).min(site.x1 - c.right));
    if lo >= hi {
        return None;
    }
    let x = rng.range(lo, hi);
    let u = (x - b.x) / b.rx;
    let up = b.ry * (ROOT_ELLIPSE - u * u).max(0.0).sqrt() * rng.range(0.55, 0.95);
    let (by, half) = (b.base_y(site.terrain), stand(coral));
    [x - half, x + half].iter().all(|&e| b.holds(by, e, by - up)).then_some((x, by - up))
}

/// How close to a boulder's middle a coral may stand on the sand, in half widths: beside it, or
/// for a brain coral lower than the boulder, in front of its shoulder.
pub(super) fn sand_clear(c: &Coral, b: &Boulder) -> f64 {
    if c.kind == CoralKind::Brain && c.size < 0.75 * b.ry {
        0.5
    } else {
        0.9
    }
}

/// Root on the sand beside the boulders, the whole coral inside the cluster.
fn root_on_sand(site: Site, rocks: &[Boulder], c: &Coral, b: Bounds, rng: &mut Rng) -> Option<(f64, f64)> {
    let (lo, hi) = (site.x0 + b.left, site.x1 - b.right);
    // Free runs left of, between and right of the boulders.
    let mut walls: Vec<(f64, f64)> = rocks.iter().map(|r| (r.x - sand_clear(c, r) * r.rx, r.x + sand_clear(c, r) * r.rx)).collect();
    walls.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut runs: Vec<(f64, f64)> = Vec::new();
    let mut from = lo;
    for (a, b) in walls {
        runs.push((from, a.min(hi)));
        from = from.max(b);
    }
    runs.push((from, hi));
    runs.retain(|r| r.1 > r.0);
    let total: f64 = runs.iter().map(|r| r.1 - r.0).sum();
    let mut t = rng.range(0.0, total.max(0.0));
    for (a, b) in runs {
        if t <= b - a {
            return Some((a + t, site.terrain.ground(a + t) + 3.0));
        }
        t -= b - a;
    }
    None
}

fn site_ok(terrain: &Terrain) -> impl Fn(f64, f64) -> bool + '_ {
    move |a, b| open_ground(terrain, a, b, SITE_HEIGHT, MAX_VARIATION)
}

/// Clusters until 60% of the free floor is used, never above. Screens that hold the least of
/// their own free floor come first, so the reef spreads instead of piling on one.
pub fn build_reef(world: &World, terrain: &Terrain, plan: &mut FloorPlan, rng: &mut Rng) -> Reef {
    let n = world.screens.len();
    let free0: Vec<f64> = (0..n).map(|i| plan.free_width_on(Some(i))).collect();
    let budget = plan.free_width() * REEF_SHARE;
    let (mut used, mut used_on) = (0.0, vec![0.0; n]);
    let mut found: Vec<(Cluster, (f64, f64))> = Vec::new();
    let ok = site_ok(terrain);
    for _ in 0..MAX_CLUSTERS {
        let left = budget - used;
        if left < CLUSTER_MIN {
            break;
        }
        // The last cluster takes exactly what is left, so the budget is reached rather than
        // undershot. The others lean to the narrow end: more clusters, less bare sand between.
        let first = if left < 2.0 * CLUSTER_MIN { left.min(CLUSTER_MAX) } else { (CLUSTER_MIN + (CLUSTER_MAX - CLUSTER_MIN) * rng.f64().powi(2)).min(left - CLUSTER_MIN) };
        let mut placed = false;
        'widths: for w in [first, 0.5 * (first + CLUSTER_MIN), CLUSTER_MIN] {
            let mut order: Vec<(f64, usize)> = plan.screens().into_iter().map(|s| (used_on[s] / free0[s].max(1.0) + 0.05 * rng.f64(), s)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, s) in order {
                let top = world.screens[s].visible.y;
                let slots = plan.slots(w, CLUSTER_GAP, Some(s), &ok);
                for _ in 0..4.min(slots.len()) {
                    let x0 = slots[(rng.next_u64() % slots.len() as u64) as usize];
                    let Some(c) = arrange(Site { terrain, scale: world.screens[s].art_scale(), top, x0, x1: x0 + w }, rng) else { continue };
                    plan.reserve(x0, x0 + w);
                    used += w;
                    used_on[s] += w;
                    found.push((c, (x0, x0 + w)));
                    placed = true;
                    break 'widths;
                }
            }
        }
        if !placed {
            break;
        }
    }
    found.sort_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
    let mut reef = Reef::default();
    let mut owner: Vec<usize> = Vec::new();
    for (i, ((rocks, corals), span)) in found.into_iter().enumerate() {
        reef.boulders.extend(rocks);
        reef.clusters.push(span);
        owner.extend(std::iter::repeat(i).take(corals.len()));
        reef.corals.extend(corals);
    }
    separate_neighbours(&mut reef.corals, &owner);
    reef.boulders.sort_by(|a, b| a.x.total_cmp(&b.x));
    reef.corals.sort_by(|a, b| a.x.total_cmp(&b.x));
    reef
}

/// Neighbouring corals (by x) of different clusters that share a palette get a new one, when one
/// is free of both neighbours and the cluster's own corals.
fn separate_neighbours(corals: &mut [Coral], owner: &[usize]) {
    let mut order: Vec<usize> = (0..corals.len()).collect();
    order.sort_by(|&a, &b| corals[a].x.total_cmp(&corals[b].x));
    for k in 1..order.len() {
        let (p, c) = (order[k - 1], order[k]);
        if corals[p].palette != corals[c].palette {
            continue;
        }
        let next = order.get(k + 1).map(|&i| corals[i].palette);
        let free = (0..PALETTES).find(|&q| {
            q != corals[p].palette && Some(q) != next && !(0..corals.len()).any(|j| owner[j] == owner[c] && corals[j].palette == q)
        });
        if let Some(q) = free {
            corals[c].palette = q;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{new_scene, testkit, Scene};
    use crate::terrain::Terrain;

    fn coral(kind: CoralKind, size: f64) -> Coral {
        Coral { kind, x: 0.0, base_y: 0.0, size, palette: 0, seed: 0, glows: false }
    }

    /// Cluster index holding x.
    fn cluster_of(sc: &Scene, x: f64) -> usize {
        sc.clusters.iter().position(|c| x >= c.0 && x <= c.1).unwrap_or_else(|| panic!("coral at {x} is in no cluster"))
    }

    fn screen_of(w: &World, c: (f64, f64)) -> &crate::world::Screen {
        // The screen that owns the floor there: screens of a stack share their x-range.
        let floor = w.floor((c.0 + c.1) / 2.0);
        w.screens
            .iter()
            .filter(|s| !s.mirror)
            .find(|s| s.visible.x <= c.0 + 1e-9 && c.1 <= s.visible.right() + 1e-9 && (s.visible.bottom() - crate::world::GROUND_MM - floor).abs() < 1e-6)
            .expect("cluster inside one screen")
    }

    fn top_of(w: &World, c: (f64, f64)) -> f64 {
        screen_of(w, c).visible.y
    }

    #[test]
    fn a_branch_is_bounded_by_the_strokes_it_draws_for_its_own_seed() {
        let (mut sum, n) = (0.0, 400);
        for seed in 0..n {
            let size = (6.0 + (seed % 4) as f64) * PX;
            let c = Coral { seed: seed * 0x9E37_79B9 + 1, ..coral(CoralKind::Branch, size) };
            let b = c.bounds();
            let (mut strokes, mut tips, mut reach, mut last) = (0, 0, 0.0f64, Vec::new());
            c.branch_strokes(&mut |s| {
                strokes += 1;
                tips += s.tip as usize;
                // Every stroke starts where an earlier one ended, and lies inside the bounds.
                assert!(s.from == (0.0, 0.0) || last.contains(&s.from), "seed {seed}: loose stroke {s:?}");
                last.push(s.to);
                let half = f64::from(s.width) / 2.0;
                assert!((1..=4).contains(&s.width));
                for (x, y) in [s.from, s.to] {
                    assert!((x - half) * PX >= -b.left && (x + half) * PX <= b.right && -y * PX <= b.up, "seed {seed}: {s:?} outside {b:?}");
                    reach = reach.max(x.abs());
                }
            });
            assert!(tips >= 8 && strokes <= 121, "seed {seed}: {strokes} strokes, {tips} tips");
            // Tight: the wider side is what the farthest stroke needs, and no more than 3 px extra.
            assert!(b.left.max(b.right) <= (reach + 3.0) * PX, "seed {seed}: {b:?} for a reach of {reach}");
            // Never beyond the worst case the mockup's angles allow.
            assert!(b.left.max(b.right) <= 2.82 * size + 4.5 && b.up <= 3.71 * size + 4.5, "seed {seed}: {b:?}");
            sum += (b.left + b.right) / size;
        }
        assert!(sum / (n as f64) < 4.2, "branches average {:.2} sizes wide", sum / n as f64);
    }

    #[test]
    fn bounds_hold_what_the_mockup_functions_draw() {
        let extent = |kind, size| {
            let b = coral(kind, size).bounds();
            (b.left.min(b.right), b.up)
        };
        for (kind, lo, hi) in [(CoralKind::Brain, 6.0, 10.0), (CoralKind::Fan, 15.0, 19.0), (CoralKind::Table, 14.0, 16.0)] {
            for r in [lo, hi] {
                let (hw, h) = extent(kind, r * PX);
                let (dx, up) = match kind {
                    // x -r-2..r+2, y -r..2
                    CoralKind::Brain => (r + 2.0, r),
                    // Rays to 1.06 r at angles -2.75..-0.4 rad, 1 px thick.
                    CoralKind::Fan => ((-2.75f64).cos().abs().max((-0.4f64).cos()) * r * 1.06 + 1.0, r * 1.06 + 1.0),
                    // Lower plate +-w, 4 px stem, upper plate 7 px higher bending up 2.4 px.
                    _ => (r + 1.0, 9.0 + 7.0 + 2.4),
                };
                assert!(dx * PX <= hw + 1e-9 && up * PX <= h + 1e-9, "{kind:?} r {r}: drew {dx} {up} px, extent {hw} {h}");
            }
        }
        for n in 3..=5 {
            // Tube i spans x+5i-2n-1 .. x+5i-2n+4 (1 px cap each side, 1 px jitter): the block is
            // 5n+1 px wide plus 2 of jitter, up to 24 px and 2 cap rows tall.
            let (hw, h) = extent(CoralKind::Tube, n as f64 * 5.0 * PX);
            assert!((5.0 * n as f64 + 3.0) / 2.0 * PX <= hw && 26.0 * PX <= h, "tubes {n}: {hw} {h}");
        }
    }

    #[test]
    fn boulder_base_follows_the_lowest_ground_under_its_middle() {
        let w = testkit::world_of("docked");
        for seed in 0..20u64 {
            let t = Terrain::new(&w, seed);
            for k in 0..30 {
                let b = Boulder { x: 20.0 + k as f64 * 37.0, rx: 25.0, ry: 20.0, seed: 0 };
                let mut low = f64::NEG_INFINITY;
                let mut x = b.x - 0.6 * b.rx;
                while x <= b.x + 0.6 * b.rx {
                    low = low.max(t.ground(x));
                    x += 0.5;
                }
                let by = b.base_y(&t);
                assert!(by >= low + BOULDER_SINK - 1e-6 && by <= low + BOULDER_SINK + 1.0, "s{seed} x {}: base {by} low {low}", b.x);
            }
        }
        // Degenerate terrain: finite answer, no panic.
        let t = Terrain::new(&World::build(&[], &crate::config::Config::default()), 1);
        assert!(Boulder { x: 0.0, rx: 20.0, ry: 20.0, seed: 0 }.base_y(&t).is_finite());
    }

    #[test]
    fn clusters_have_the_spec_shape() {
        for name in fixtures::scene_worlds() {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let s = new_scene(&w, seed, 0);
                let sc = &s.scene;
                let tag = format!("{name} s{seed}");
                let (mut owned, mut rocks_owned) = (0, 0);
                for (i, &(x0, x1)) in sc.clusters.iter().enumerate() {
                    assert!(x1 - x0 >= 70.0 - 1e-6 && x1 - x0 <= 130.0 + 1e-6, "{tag}: width {}", x1 - x0);
                    let rocks: Vec<&Boulder> = sc.boulders.iter().filter(|b| b.x >= x0 && b.x <= x1).collect();
                    assert!((1..=2).contains(&rocks.len()), "{tag}: cluster {i} has {} boulders", rocks.len());
                    rocks_owned += rocks.len();
                    // Drawn in whole art pixels of its screen: wider and taller than the mm where they are coarse.
                    let k = screen_of(&w, (x0, x1)).art_scale();
                    for b in &rocks {
                        assert!(b.x - b.rx * k >= x0 && b.x + b.rx * k <= x1, "{tag}: boulder outside its cluster");
                        assert!((16.5..=33.0).contains(&b.rx) && (12.0..=36.0).contains(&b.ry), "{tag}: boulder {b:?}");
                        assert!(b.base_y(&s.terrain) - b.ry * k >= top_of(&w, (x0, x1)), "{tag}: boulder above the screen");
                    }
                    if let [a, b] = rocks[..] {
                        // A pair leans together and is never twins.
                        assert!((a.x - b.x).abs() < a.rx + b.rx && (a.ry - b.ry).abs() > 2.0, "{tag}: pair {a:?} {b:?}");
                    }
                    let cs: Vec<&Coral> = sc.corals.iter().filter(|c| c.x >= x0 && c.x <= x1).collect();
                    assert!((2..=4).contains(&cs.len()), "{tag}: cluster {i} has {} corals", cs.len());
                    owned += cs.len();
                    let mut kinds: Vec<u8> = cs.iter().map(|c| c.kind as u8).collect();
                    let mut pals: Vec<u8> = cs.iter().map(|c| c.palette).collect();
                    kinds.sort();
                    pals.sort();
                    assert!(kinds.windows(2).all(|p| p[0] != p[1]), "{tag}: repeated kind in a cluster");
                    assert!(pals.windows(2).all(|p| p[0] != p[1]) && pals.iter().all(|&p| p < PALETTES), "{tag}: palettes {pals:?}");
                    let mut xs: Vec<f64> = cs.iter().map(|c| c.x).collect();
                    xs.sort_by(|a, b| a.total_cmp(b));
                    assert!(xs.windows(2).all(|p| p[1] - p[0] >= MIN_ROOT_GAP - 1e-9), "{tag}: corals pile up {xs:?}");
                    // Overlap is fine as long as more than half of the smaller one's box is clear of the other.
                    for (k, a) in cs.iter().enumerate() {
                        for b in &cs[k + 1..] {
                            let (p, q) = (a.bounds(), b.bounds());
                            let wide = (a.x + p.right).min(b.x + q.right) - (a.x - p.left).max(b.x - q.left);
                            let high = a.base_y.min(b.base_y) - (a.base_y - p.up).max(b.base_y - q.up);
                            let small = ((p.left + p.right) * p.up).min((q.left + q.right) * q.up);
                            assert!(wide.max(0.0) * high.max(0.0) < 0.5 * small, "{tag}: {a:?} hides {b:?}");
                        }
                    }
                }
                assert_eq!((owned, rocks_owned), (sc.corals.len(), sc.boulders.len()), "{tag}: a coral or boulder outside every cluster");
                assert!(sc.corals.windows(2).all(|p| p[0].x <= p[1].x), "{tag}: corals not sorted");
                assert!(sc.boulders.windows(2).all(|p| p[0].x <= p[1].x), "{tag}: boulders not sorted");
            }
        }
    }

    #[test]
    fn bounds_stay_inside_the_cluster_and_under_the_screen_top() {
        for name in fixtures::scene_worlds() {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let sc = new_scene(&w, seed, 0).scene;
                for c in &sc.corals {
                    let span = sc.clusters[cluster_of(&sc, c.x)];
                    let Bounds { left, right, up: h } = c.bounds().scaled(screen_of(&w, span).art_scale());
                    assert!(c.x - left >= span.0 - 1e-9 && c.x + right <= span.1 + 1e-9, "{name} s{seed}: {c:?} sticks out of {span:?}");
                    assert!(c.base_y - h >= top_of(&w, span), "{name} s{seed}: {c:?} above the screen");
                }
            }
        }
    }

    #[test]
    fn boulders_keep_their_drawn_height_under_the_top_of_a_short_coarse_screen() {
        // 330 px over 300 mm: art pixels of 2 px = 1.82 mm, 21% over nominal; 72 mm tall, so the
        // tallest boulders (36 mm, 44 drawn) would reach the top.
        let w = testkit::sized_world(300.0, 72.0, 330);
        let k = w.screens[0].art_scale();
        assert!(k > 1.2, "{k}");
        let (mut rocks, mut tall) = (0, 0);
        for seed in 0..200u64 {
            let s = new_scene(&w, seed, 0);
            for b in &s.scene.boulders {
                rocks += 1;
                tall += (b.ry > 28.0) as usize;
                assert!(b.base_y(&s.terrain) - b.ry * k >= w.screens[0].visible.y, "s{seed}: {b:?} drawn above the screen");
            }
        }
        assert!(rocks > 50 && tall > 0, "{rocks} boulders, {tall} tall");
    }

    #[test]
    fn corals_are_rooted_on_sand_or_inside_their_boulder() {
        let (mut sand, mut rock) = (0, 0);
        for name in fixtures::scene_worlds() {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let s = new_scene(&w, seed, 0);
                let sc = &s.scene;
                let mut on_rock = vec![0; sc.clusters.len()];
                for c in &sc.corals {
                    let i = cluster_of(sc, c.x);
                    let (x0, x1) = sc.clusters[i];
                    let rocks: Vec<&Boulder> = sc.boulders.iter().filter(|b| b.x >= x0 && b.x <= x1).collect();
                    if (c.base_y - (s.terrain.ground(c.x) + 3.0)).abs() < 1e-9 {
                        sand += 1;
                        for b in rocks {
                            assert!((c.x - b.x).abs() >= sand_clear(c, b) * b.rx - 1e-9, "{name} s{seed}: {c:?} stands in {b:?}");
                            // Only a low brain coral may stand before a boulder.
                            let before = (c.x - b.x).abs() < 0.9 * b.rx - 1e-9;
                            assert!(!before || (c.kind == CoralKind::Brain && c.size < b.ry), "{name} s{seed}: {c:?} covers {b:?}");
                        }
                    } else {
                        rock += 1;
                        on_rock[i] += 1;
                        assert!(c.kind.rockable(), "{name} s{seed}: {:?} on a rock", c.kind);
                        // The whole foot of it, tubes included, stands on one boulder.
                        let half = if c.kind == CoralKind::Tube { c.size / 2.0 - PX } else { 0.0 };
                        let held = |b: &&Boulder| [c.x - half, c.x, c.x + half].iter().all(|&x| b.holds(b.base_y(&s.terrain), x, c.base_y));
                        assert!(rocks.iter().any(held), "{name} s{seed}: {c:?} floats off {rocks:?}");
                    }
                }
                assert!(on_rock.iter().all(|&n| (1..=2).contains(&n)), "{name} s{seed}: rock corals {on_rock:?}");
            }
        }
        assert!(sand > 100 && rock > 100, "sand {sand} rock {rock}");
    }

    #[test]
    fn kinds_and_palettes_vary_and_neighbours_differ() {
        let w = testkit::world_of("row3");
        let (mut kinds, mut pals) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let (mut pairs, mut same) = (0, 0);
        for seed in 0..50u64 {
            let sc = new_scene(&w, seed, 0).scene;
            for c in &sc.corals {
                kinds.insert(c.kind as u8);
                pals.insert(c.palette);
            }
            for p in sc.corals.windows(2) {
                pairs += 1;
                same += (p[0].palette == p[1].palette) as usize;
            }
        }
        assert_eq!((kinds.len(), pals.len()), (5, 6), "{kinds:?} {pals:?}");
        assert!(same * 50 <= pairs, "{same} of {pairs} neighbours share a palette");
    }

    #[test]
    fn glows_are_few_and_only_on_tubes_and_fans() {
        let w = testkit::world_of("row3");
        let mut seen = 0;
        for name in fixtures::scene_worlds() {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let sc = new_scene(&w, seed, 0).scene;
                let g: Vec<&Coral> = sc.corals.iter().filter(|c| c.glows).collect();
                assert!(g.len() <= 6, "{name} s{seed}: {} glows", g.len());
                assert!(g.iter().all(|c| matches!(c.kind, CoralKind::Tube | CoralKind::Fan)), "{name} s{seed}: glowing {g:?}");
            }
        }
        for seed in 0..50u64 {
            seen += new_scene(&w, seed, 0).scene.corals.iter().filter(|c| c.glows).count();
        }
        assert!(seen > 50, "glows never appear: {seen}");
    }

    /// Average (clusters, boulders, corals, share of the free floor) over 50 seeds.
    fn averages(name: &str) -> (f64, f64, f64, f64) {
        let w = testkit::world_of(name);
        let mut sum = (0.0, 0.0, 0.0, 0.0);
        for seed in 0..50u64 {
            let s = new_scene(&w, seed, 0);
            let sc = &s.scene;
            sum.0 += sc.clusters.len() as f64;
            sum.1 += sc.boulders.len() as f64;
            sum.2 += sc.corals.len() as f64;
            sum.3 += sc.clusters.iter().map(|c| c.1 - c.0).sum::<f64>() / testkit::free_floor(&w, &s.terrain, sc).max(1.0);
        }
        (sum.0 / 50.0, sum.1 / 50.0, sum.2 / 50.0, sum.3 / 50.0)
    }

    #[test]
    fn the_big_layouts_get_a_dense_reef() {
        for name in fixtures::scene_worlds() {
            let (clusters, boulders, corals, share) = averages(name);
            println!("{name}: {clusters:.1} clusters, {boulders:.1} boulders, {corals:.1} corals, {:.0}% of the free floor", 100.0 * share);
        }
        for (name, min_clusters, min_corals) in [("docked", 3.5, 11.0), ("wide-right", 3.5, 12.0), ("row3", 6.0, 20.0)] {
            let (clusters, boulders, corals, _) = averages(name);
            assert!(clusters >= min_clusters, "{name}: {clusters} clusters on average");
            assert!(corals >= min_corals, "{name}: {corals} corals on average");
            assert!(corals >= 3.0 * clusters, "{name}: {:.2} corals per cluster", corals / clusters);
            assert!(boulders > clusters, "{name}: no pairs of boulders");
        }
    }

    #[test]
    fn corals_stand_on_both_sides_of_most_boulders() {
        let (mut both, mut all) = (0, 0);
        for name in ["docked", "wide-right", "row3"] {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let sc = new_scene(&w, seed, 0).scene;
                for &(x0, x1) in &sc.clusters {
                    let main = sc.boulders.iter().filter(|b| b.x >= x0 && b.x <= x1).max_by(|a, b| a.ry.total_cmp(&b.ry)).unwrap();
                    let (l, r) = sc.corals.iter().filter(|c| c.x >= x0 && c.x <= x1).fold((0, 0), |n, c| if c.x < main.x { (n.0 + 1, n.1) } else { (n.0, n.1 + 1) });
                    both += (l > 0 && r > 0) as usize;
                    all += 1;
                }
            }
        }
        assert!(both * 20 >= all * 19, "{both} of {all} clusters have corals on both sides");
    }

    #[test]
    fn no_floor_no_reef() {
        let w = testkit::world_of("docked");
        let t = Terrain::new(&w, 1);
        let mut plan = FloorPlan::default();
        let reef = build_reef(&w, &t, &mut plan, &mut Rng::new(1));
        assert_eq!(reef, Reef::default());
    }
}
