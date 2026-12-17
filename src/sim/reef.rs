//! Reef clusters (spec section 3, step 4): a boulder with two to four corals, placed on the floor
//! the earlier steps left free until about 60% of it is used.
use super::place::{open_ground, FloorPlan};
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
const ATTEMPTS: usize = 24;
const MAX_CLUSTERS: usize = 400;
/// Corals of one cluster keep their roots at least this far apart, so none hides another, mm.
const MIN_ROOT_GAP: f64 = 9.0;
/// A boulder is sunk this far below the lowest ground under its middle, mm.
const BOULDER_SINK: f64 = 3.0;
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

/// Branch bounds in units of the first segment length: the mockup recurses 3 to 4 levels (4 to 5
/// segments) with length x0.62..0.85, children turning at most 0.97 rad from their parent and the
/// first segment at most 0.18 rad off vertical. Searching every such path gives a reach of 2.82
/// and a rise of 3.71 (all segments at 0.85, straight up). The renderer must use the mockup's angle rules.
const BRANCH_REACH: f64 = 2.82;
const BRANCH_RISE: f64 = 3.71;

impl Coral {
    /// Conservative (half width about `x`, height above `base_y`) in mm of what the mockup function
    /// draws for this size, line thickness included.
    pub fn extent(&self) -> (f64, f64) {
        let s = self.size;
        match self.kind {
            CoralKind::Branch => (BRANCH_REACH * s + 3.0, BRANCH_RISE * s + 3.0),
            // x in -r-2..r+2, y in -r..2
            CoralKind::Brain => (s + 2.0 * PX, s + PX),
            // 3-5 tubes of 5 px with a 1 px cap on each side and 1 px jitter; each up to 24 px plus 2 cap rows.
            CoralKind::Tube => (s / 2.0 + 2.0 * PX, 26.0 * PX),
            // Rays up to 1.06 r at angles -2.75..-0.4 rad (cos 0.924); the stem is 5 px.
            CoralKind::Fan => (0.98 * s + PX, 1.06 * s + PX),
            // Lower plate half width w, upper plate shifted 3 px; 18 px up with the plate's curve.
            CoralKind::Table => (s + 2.0 * PX, 19.0 * PX),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reef {
    pub boulders: Vec<Boulder>,
    pub clusters: Vec<(f64, f64)>,
    pub corals: Vec<Coral>,
}

fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        v.swap(i, (rng.next_u64() % (i as u64 + 1)) as usize);
    }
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

/// One cluster inside [x0, x1] of the screen whose visible top is `top`, or None when this try
/// finds no arrangement (a boulder that is too tall, no room for corals).
fn try_cluster(terrain: &Terrain, rng: &mut Rng, top: f64, x0: f64, x1: f64) -> Option<(Boulder, Vec<Coral>)> {
    let w = x1 - x0;
    let rx = rng.range(11.0 * PX, (0.3 * w).clamp(11.0 * PX + 0.1, 22.0 * PX));
    let ry = rng.range(8.0 * PX, 24.0 * PX);
    let bx = rng.range(x0 + rx, x1 - rx);
    let boulder = Boulder { x: bx, rx, ry, seed: rng.next_u64() };
    let by = boulder.base_y(terrain);
    if by - ry < top + 2.0 {
        return None;
    }
    let mut kinds = [CoralKind::Branch, CoralKind::Brain, CoralKind::Tube, CoralKind::Fan, CoralKind::Table];
    shuffle(&mut kinds, rng);
    let n = 2 + (rng.next_u64() % 3) as usize;
    let mut kinds: Vec<CoralKind> = kinds[..n].to_vec();
    if !kinds.iter().any(|k| k.rockable()) {
        kinds[0] = [CoralKind::Branch, CoralKind::Tube, CoralKind::Fan][(rng.next_u64() % 3) as usize];
    }
    let mut palettes: Vec<u8> = (0..PALETTES).collect();
    shuffle(&mut palettes, rng);
    let mut want_rock = 1 + (rng.next_u64() % 2) as usize;
    let mut corals: Vec<Coral> = Vec::new();
    let mut on_rock = 0;
    for (i, &kind) in kinds.iter().enumerate() {
        let mut c = Coral { kind, x: 0.0, base_y: 0.0, size: coral_size(kind, rng), palette: palettes[i], seed: rng.next_u64(), glows: false };
        let (hw, h) = c.extent();
        let rock = kind.rockable() && want_rock > 0;
        for _ in 0..8 {
            let placed = if rock { root_on_rock(&boulder, by, hw, x0, x1, rng) } else { root_on_sand(terrain, &boulder, hw, x0, x1, rng) };
            let Some((x, base_y)) = placed else { continue };
            if base_y - h < top + 1.0 || corals.iter().any(|o| (o.x - x).abs() < MIN_ROOT_GAP) {
                continue;
            }
            (c.x, c.base_y) = (x, base_y);
            corals.push(c);
            if rock {
                want_rock -= 1;
                on_rock += 1;
            }
            break;
        }
    }
    (corals.len() >= 2 && on_rock >= 1).then_some((boulder, corals))
}

/// Root inside the boulder's silhouette, near its top, with the whole coral inside the cluster.
fn root_on_rock(b: &Boulder, by: f64, hw: f64, x0: f64, x1: f64, rng: &mut Rng) -> Option<(f64, f64)> {
    let (lo, hi) = ((b.x - 0.55 * b.rx).max(x0 + hw), (b.x + 0.55 * b.rx).min(x1 - hw));
    if lo >= hi {
        return None;
    }
    let x = rng.range(lo, hi);
    let u = (x - b.x) / b.rx;
    let up = b.ry * (ROOT_ELLIPSE - u * u).max(0.0).sqrt() * rng.range(0.55, 0.95);
    Some((x, by - up))
}

/// Root on the sand beside the boulder, the whole coral inside the cluster.
fn root_on_sand(terrain: &Terrain, b: &Boulder, hw: f64, x0: f64, x1: f64, rng: &mut Rng) -> Option<(f64, f64)> {
    let left = (x0 + hw, (b.x - 0.9 * b.rx).min(x1 - hw));
    let right = ((b.x + 0.9 * b.rx).max(x0 + hw), x1 - hw);
    let (wl, wr) = ((left.1 - left.0).max(0.0), (right.1 - right.0).max(0.0));
    if wl + wr <= 0.0 {
        return None;
    }
    let t = rng.range(0.0, wl + wr);
    let x = if t < wl { left.0 + t } else { right.0 + (t - wl) };
    Some((x, terrain.ground(x) + 3.0))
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
    let mut found: Vec<(Boulder, Vec<Coral>, (f64, f64))> = Vec::new();
    let ok = site_ok(terrain);
    for _ in 0..MAX_CLUSTERS {
        let left = budget - used;
        if left < CLUSTER_MIN {
            break;
        }
        // The last cluster takes exactly what is left, so the budget is reached rather than undershot.
        let first = if left < CLUSTER_MAX + 10.0 { left.min(CLUSTER_MAX) } else { rng.range(CLUSTER_MIN, CLUSTER_MAX.min(left - CLUSTER_MIN)) };
        let widths = [first, CLUSTER_MIN];
        let mut placed = false;
        'widths: for w in widths {
            let mut order: Vec<(f64, usize)> = plan.screens().into_iter().map(|s| (used_on[s] / free0[s].max(1.0) + 0.05 * rng.f64(), s)).collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, s) in order {
                let top = world.screens[s].visible.y;
                let slots = plan.slots(w, CLUSTER_GAP, Some(s), &ok);
                for _ in 0..4.min(slots.len()) {
                    let x0 = slots[(rng.next_u64() % slots.len() as u64) as usize];
                    let Some((b, cs)) = (0..ATTEMPTS).find_map(|_| try_cluster(terrain, rng, top, x0, x0 + w)) else { continue };
                    plan.reserve(x0, x0 + w);
                    used += w;
                    used_on[s] += w;
                    found.push((b, cs, (x0, x0 + w)));
                    placed = true;
                    break 'widths;
                }
            }
        }
        if !placed {
            break;
        }
    }
    found.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    let mut reef = Reef::default();
    let mut owner: Vec<usize> = Vec::new();
    for (i, (b, cs, span)) in found.into_iter().enumerate() {
        reef.boulders.push(b);
        reef.clusters.push(span);
        owner.extend(std::iter::repeat(i).take(cs.len()));
        reef.corals.extend(cs);
    }
    separate_neighbours(&mut reef.corals, &owner);
    let mut order: Vec<usize> = (0..reef.corals.len()).collect();
    order.sort_by(|&a, &b| reef.corals[a].x.total_cmp(&reef.corals[b].x));
    reef.corals = order.iter().map(|&i| reef.corals[i]).collect();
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

    fn top_of(w: &World, c: (f64, f64)) -> f64 {
        w.screens.iter().filter(|s| !s.mirror).find(|s| s.visible.x <= c.0 + 1e-9 && c.1 <= s.visible.right() + 1e-9).map(|s| s.visible.y).expect("cluster inside one screen")
    }

    /// Mockup `branch`, walked with the given choices; returns (max |dx|, max rise) in art px over
    /// every segment end. `dev` picks each child's turn, `ratio` its length factor.
    fn branch_walk(x: f64, y: f64, a: f64, l: f64, d: u32, dev: &dyn Fn(usize, usize) -> f64, ratio: f64, out: &mut (f64, f64)) {
        let (x1, y1) = (x + a.cos() * l, y + a.sin() * l);
        out.0 = out.0.max(x1.abs());
        out.1 = out.1.max(-y1);
        if d > 0 {
            for n in [2usize, 3] {
                for i in 0..n {
                    branch_walk(x1, y1, a + dev(i, n), l * ratio, d - 1, dev, ratio, out);
                }
            }
        }
    }

    #[test]
    fn extents_bound_what_the_mockup_functions_draw() {
        // Branch: every path of turns the mockup allows (+-0.97 rad, children 2 or 3, length x0.62..0.85).
        for l_px in [6.0, 9.0] {
            let mut worst = (0.0, 0.0);
            for start in [-1.75, -1.4] {
                for ratio in [0.62, 0.85] {
                    for turn in [-0.97, -0.5, 0.0, 0.5, 0.97] {
                        for d in [3, 4] {
                            // One turn for every child of every level, the extreme the mockup allows.
                            branch_walk(0.0, 0.0, start, l_px, d, &|i, n| if i == 0 { turn } else if i == n - 1 { -turn } else { 0.0 }, ratio, &mut worst);
                            branch_walk(0.0, 0.0, start, l_px, d, &|_, _| turn, ratio, &mut worst);
                        }
                    }
                }
            }
            let (hw, h) = coral(CoralKind::Branch, l_px * PX).extent();
            assert!(worst.0 * PX + 1.5 <= hw && worst.1 * PX + 1.5 <= h, "branch l {l_px}: drew {worst:?} px, extent {hw} {h}");
        }
        for (kind, lo, hi) in [(CoralKind::Brain, 6.0, 10.0), (CoralKind::Fan, 15.0, 19.0), (CoralKind::Table, 14.0, 16.0)] {
            for r in [lo, hi] {
                let (hw, h) = coral(kind, r * PX).extent();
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
            let (hw, h) = coral(CoralKind::Tube, n as f64 * 5.0 * PX).extent();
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
        for name in fixtures::ALL {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let s = new_scene(&w, seed, 0);
                let sc = &s.scene;
                let tag = format!("{name} s{seed}");
                assert_eq!(sc.boulders.len(), sc.clusters.len());
                let mut owned = 0;
                for (i, (&(x0, x1), b)) in sc.clusters.iter().zip(&sc.boulders).enumerate() {
                    assert!(x1 - x0 >= 70.0 - 1e-6 && x1 - x0 <= 130.0 + 1e-6, "{tag}: width {}", x1 - x0);
                    assert!(b.x - b.rx >= x0 && b.x + b.rx <= x1, "{tag}: boulder outside its cluster");
                    assert!((16.5..=33.0).contains(&b.rx) && (12.0..=36.0).contains(&b.ry), "{tag}: boulder {b:?}");
                    assert!(b.base_y(&s.terrain) - b.ry >= top_of(&w, (x0, x1)), "{tag}: boulder above the screen");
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
                }
                assert_eq!(owned, sc.corals.len(), "{tag}: a coral outside every cluster");
                assert!(sc.corals.windows(2).all(|p| p[0].x <= p[1].x), "{tag}: corals not sorted");
                assert!(sc.boulders.windows(2).all(|p| p[0].x <= p[1].x), "{tag}: boulders not sorted");
            }
        }
    }

    #[test]
    fn extents_stay_inside_the_cluster_and_under_the_screen_top() {
        for name in fixtures::ALL {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let sc = new_scene(&w, seed, 0).scene;
                for c in &sc.corals {
                    let span = sc.clusters[cluster_of(&sc, c.x)];
                    let (hw, h) = c.extent();
                    assert!(c.x - hw >= span.0 - 1e-9 && c.x + hw <= span.1 + 1e-9, "{name} s{seed}: {c:?} sticks out of {span:?}");
                    assert!(c.base_y - h >= top_of(&w, span), "{name} s{seed}: {c:?} above the screen");
                }
            }
        }
    }

    #[test]
    fn corals_are_rooted_on_sand_or_inside_their_boulder() {
        let (mut sand, mut rock) = (0, 0);
        for name in fixtures::ALL {
            let w = testkit::world_of(name);
            for seed in 0..50u64 {
                let s = new_scene(&w, seed, 0);
                let sc = &s.scene;
                let mut on_rock = vec![0; sc.clusters.len()];
                for c in &sc.corals {
                    let i = cluster_of(sc, c.x);
                    let b = &sc.boulders[i];
                    if (c.base_y - (s.terrain.ground(c.x) + 3.0)).abs() < 1e-9 {
                        sand += 1;
                        assert!((c.x - b.x).abs() >= 0.9 * b.rx - 1e-9, "{name} s{seed}: sand coral hidden by its boulder");
                    } else {
                        rock += 1;
                        on_rock[i] += 1;
                        assert!(c.kind.rockable(), "{name} s{seed}: {:?} on a rock", c.kind);
                        assert!(b.holds(b.base_y(&s.terrain), c.x, c.base_y), "{name} s{seed}: {c:?} floats off {b:?}");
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
        for name in fixtures::ALL {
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

    #[test]
    fn no_floor_no_reef() {
        let w = testkit::world_of("docked");
        let t = Terrain::new(&w, 1);
        let mut plan = FloorPlan::default();
        let reef = build_reef(&w, &t, &mut plan, &mut Rng::new(1));
        assert_eq!(reef, Reef::default());
    }
}
