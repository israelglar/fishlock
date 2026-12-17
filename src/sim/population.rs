//! Who lives in the tank and where each one belongs: schools of small fish, loners, two clownfish
//! per anemone, an angler per deep zone. Spawning only; how they move is `step`.
//! Everything draws from its own RNG lane, so it never shifts the plants or the bubbles.

use super::{shuffle, Fish, Scene, Species};
use crate::geom::{RectMm, V2};
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::{World, GROUND_MM};

const POP_LANE: u64 = 0xF15B_0002;
/// The swim phase has a lane of its own so it never shifts where the fish go.
const PHASE_LANE: u64 = 0xF15B_0001;
/// Share of the swimmers that are small schooling fish.
const SMALL_SHARE: f64 = 0.7;
/// Schools hold 6 to 12 fish.
const SCHOOL_MIN: usize = 6;
const SCHOOL_MAX: usize = 12;
/// Longer than this is a "long" fish: it needs a screen tall enough to swim on.
const LONG_MM: f64 = 45.0;
/// A screen must be this tall to be a home for long fish, mm.
const LONG_SCREEN_MM: f64 = 250.0;
/// Two side-by-side screens count as one run when their outer rects are this close in x, mm.
const RUN_GAP_MM: f64 = 2.0;
/// Clearance from ground and walls tried in turn, mm (v1's): the last is for very short screens.
const MARGINS: [f64; 3] = [30.0, 15.0, 6.0];
const CLOWN_MARGINS: [f64; 2] = [3.0, 1.0];
/// A spawn point is the farthest of this many valid candidates from the fish already placed.
const CANDIDATES: usize = 4;
const TRIES: usize = 80;
/// The clownfish box over an anemone (the mockup's): 70 mm wide, 30 tall, its bottom this far
/// above the anemone's base.
const CLOWN_HALF_W: f64 = 36.0;
const CLOWN_H: f64 = 30.0;
const CLOWN_LIFT: f64 = 19.5;
/// Narrower than this, the box is no home.
const CLOWN_MIN_W: f64 = 25.0;
/// School members sit this far from the school's centre, mm.
const SPREAD_X: f64 = 45.0;
const SPREAD_Y: f64 = 24.0;
/// The five medium and large loners, dealt from a shuffled deck.
const SINGLES: [Species; 5] = [Species::Tang, Species::Butterfly, Species::Idol, Species::Parrot, Species::Puffer];

fn is_long(s: Species) -> bool {
    s.spec().len() > LONG_MM
}

/// What spawning looks at: the ground and the visible rects fish may be placed in.
struct Cx<'a> {
    terrain: &'a Terrain,
    views: Vec<RectMm>,
}

fn overlap(a: &RectMm, b: &RectMm) -> Option<RectMm> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (w, h) = (a.right().min(b.right()) - x, a.bottom().min(b.bottom()) - y);
    (w > 0.0 && h > 0.0).then_some(RectMm { x, y, w, h })
}

fn bounds(rects: impl Iterator<Item = RectMm>) -> Option<RectMm> {
    rects.reduce(|a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        RectMm { x, y, w: a.right().max(b.right()) - x, h: a.bottom().max(b.bottom()) - y }
    })
}

impl Cx<'_> {
    /// Some screen shows this point (half-open rects).
    fn in_view(&self, p: V2) -> bool {
        self.views.iter().any(|v| p.x >= v.x && p.x < v.right() && p.y >= v.y && p.y < v.bottom())
    }

    /// Water a school member may start in: shown, with a little room to the ground and walls.
    fn valid(&self, p: V2) -> bool {
        let t = self.terrain;
        self.in_view(p) && p.y >= t.surface + 2.0 && ![(0.0, 0.0), (0.0, 6.0), (-2.0, 0.0), (2.0, 0.0)].iter().any(|&(dx, dy)| t.solid(p.x + dx, p.y + dy))
    }

    /// A shown, free water point in `home` with `margins` of clearance (the first that works),
    /// the farthest of a few candidates from `placed`. Screens weigh by their water in `home`.
    fn pick(&self, rng: &mut Rng, home: &RectMm, margins: &[f64], placed: &[V2]) -> Option<V2> {
        let parts: Vec<(RectMm, f64)> = self
            .views
            .iter()
            .filter_map(|v| overlap(v, home))
            .map(|r| (r, r.w * (r.h - GROUND_MM).max(0.2 * r.h)))
            .collect();
        let total: f64 = parts.iter().map(|p| p.1).sum();
        if !(total > 0.0) {
            return None;
        }
        let t = self.terrain;
        for &m in margins {
            let (mut best, mut found): (Option<(V2, f64)>, usize) = (None, 0);
            for _ in 0..TRIES {
                let mut left = rng.f64() * total;
                let r = parts.iter().find(|p| {
                    left -= p.1;
                    left < 0.0
                });
                let r = r.unwrap_or(&parts[parts.len() - 1]).0;
                let x = rng.range(r.x, r.right());
                let (lo, hi) = (r.y.max(t.surface + m), r.bottom().min(t.ground(x) - m));
                if hi <= lo {
                    continue;
                }
                let p = V2::new(x, rng.range(lo, hi));
                let side = m / 3.0;
                if t.solid(p.x, p.y) || t.solid(p.x - side, p.y) || t.solid(p.x + side, p.y) {
                    continue;
                }
                let d = placed.iter().map(|q| (*q - p).len()).fold(f64::INFINITY, f64::min);
                if best.is_none_or(|b| d > b.1) {
                    best = Some((p, d));
                }
                found += 1;
                if found == CANDIDATES {
                    break;
                }
            }
            if let Some((p, _)) = best {
                return Some(p);
            }
        }
        None
    }

    /// Around a school's centre: a valid spot, else the centre nudged, else the centre itself.
    fn member_point(&self, rng: &mut Rng, c: V2) -> V2 {
        for (rx, ry) in [(SPREAD_X, SPREAD_Y), (6.0, 6.0)] {
            for _ in 0..8 {
                let p = V2::new(c.x + rng.range(-rx, rx), c.y + rng.range(-ry, ry));
                if self.valid(p) {
                    return p;
                }
            }
        }
        c
    }
}

/// Side-by-side runs of tall screens, as the rect each run's fish may swim in: the first visible
/// left to the last visible right (bezels between included), top to bottom of the tallest extent.
fn long_homes(world: &World) -> Vec<RectMm> {
    let mut tall: Vec<_> = world.screens.iter().filter(|s| !s.mirror && s.visible.h >= LONG_SCREEN_MM && s.visible.w > 0.0).collect();
    tall.sort_by(|a, b| a.outer.x.total_cmp(&b.outer.x));
    let mut runs: Vec<Vec<&crate::world::Screen>> = Vec::new();
    for s in tall {
        let beside = |l: &&crate::world::Screen| (s.outer.x - l.outer.right()).abs() <= RUN_GAP_MM && l.outer.y < s.outer.bottom() && s.outer.y < l.outer.bottom();
        match runs.iter_mut().find(|r| r.last().is_some_and(beside)) {
            Some(r) => r.push(s),
            None => runs.push(vec![s]),
        }
    }
    runs.iter().filter_map(|r| bounds(r.iter().map(|s| s.visible))).collect()
}

/// The 70 x 30 mm box over an anemone, trimmed in x where a wall or rising ground would enter it.
/// None when less than `CLOWN_MIN_W` of it is water.
fn clown_box(t: &Terrain, anemone_x: f64) -> Option<RectMm> {
    let top = t.ground(anemone_x) - CLOWN_LIFT - CLOWN_H;
    let free = |x: f64| (0..=10).all(|i| !t.solid(x, top + CLOWN_H * f64::from(i) / 10.0));
    if !free(anemone_x) {
        return None;
    }
    let (mut l, mut r) = (anemone_x, anemone_x);
    while l > anemone_x - CLOWN_HALF_W && free(l - 0.5) {
        l -= 0.5;
    }
    while r < anemone_x + CLOWN_HALF_W && free(r + 0.5) {
        r += 0.5;
    }
    // A trimmed side keeps 1 mm off whatever stopped it: the checks were on a 0.5 mm grid.
    let (l, r) = (if l > anemone_x - CLOWN_HALF_W { l + 1.0 } else { l }, if r < anemone_x + CLOWN_HALF_W { r - 1.0 } else { r });
    (r - l >= CLOWN_MIN_W).then_some(RectMm { x: l, y: top, w: r - l, h: CLOWN_H })
}

/// An angler's range: its deep zone from the (deeper) higher neighbour's floor down to its own,
/// cut to what the screens show.
fn angler_home(cx: &Cx, i: usize) -> Option<RectMm> {
    let zones = cx.terrain.zones();
    let z = &zones[i];
    if !z.deep {
        return None;
    }
    let neighbours = [i.checked_sub(1), i.checked_add(1)].into_iter().flatten().filter_map(|j| zones.get(j)).map(|n| n.floor_y);
    let top = neighbours.filter(|&f| f < z.floor_y).fold(f64::NEG_INFINITY, f64::max);
    let top = if top.is_finite() { top } else { z.floor_y - 150.0 }.max(cx.terrain.surface);
    let zone = RectMm { x: z.x0, y: top, w: z.x1 - z.x0, h: z.floor_y - top };
    bounds(cx.views.iter().filter_map(|v| overlap(v, &zone)))
}

/// Group sizes for `small` schooling fish: 6..=12 each, as even as they go. Fewer than 6: none.
fn group_sizes(small: usize) -> Vec<usize> {
    if small < SCHOOL_MIN {
        return Vec::new();
    }
    let k = ((small as f64 / 9.0).round() as usize).clamp(small.div_ceil(SCHOOL_MAX), small / SCHOOL_MIN);
    (0..k).map(|i| small / k + usize::from(i < small % k)).collect()
}

/// A shuffled deck of the singles, refilled when empty, so a tank shows every kind.
struct Deck(Vec<Species>);

impl Deck {
    /// Next card; `long_ok` false skips the long ones (bounded: three of the five are short).
    fn draw(&mut self, rng: &mut Rng, long_ok: bool) -> Species {
        for _ in 0..4 * SINGLES.len() {
            if self.0.is_empty() {
                self.0 = SINGLES.to_vec();
                shuffle(&mut self.0, rng);
            }
            if let Some(s) = self.0.pop() {
                if long_ok || !is_long(s) {
                    return s;
                }
            }
        }
        Species::Butterfly
    }
}

/// One fish heading `left` or right (within 0.4 rad) at its own cruise speed.
fn make(species: Species, pos: V2, school: u16, left: bool, home: RectMm, rng: &mut Rng, phase: &mut Rng) -> Fish {
    let flip = if left { std::f64::consts::PI } else { 0.0 };
    let angle = rng.range(-0.4, 0.4) + flip;
    let cruise = species.spec().speed * rng.range(0.85, 1.15);
    let vel = V2::new(angle.cos(), angle.sin()) * cruise;
    Fish { school, home, cruise, phase: phase.range(0.0, 9.0), ..Fish::new(species, pos, vel) }
}

/// The fish of a fresh scene. `population` forces the total (a test hook).
pub fn spawn(world: &World, terrain: &Terrain, scene: &Scene, scene_seed: u64, population: Option<usize>) -> Vec<Fish> {
    let mut rng = Rng::new(mix(scene_seed, POP_LANE));
    let mut phase = Rng::new(mix(scene_seed, PHASE_LANE));
    let cx = Cx { terrain, views: world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect() };
    let deepest = terrain.ground_range(world.x_min, world.x_max).map_or(world.surface, |r| r.1);
    let tank = RectMm { x: world.x_min, y: world.surface, w: world.x_max - world.x_min, h: (deepest - world.surface).max(0.0) };
    let mut fish = Vec::new();

    // Residents first: how many there are decides how many swimmers a forced total leaves.
    for &a in &scene.anemones {
        let Some(home) = clown_box(terrain, a) else { continue };
        let mut placed = Vec::new();
        for _ in 0..2 {
            let Some(p) = cx.pick(&mut rng, &home, &CLOWN_MARGINS, &placed) else { continue };
            placed.push(p);
            fish.push(make(Species::Clown, p, 0, rng.f64() < 0.5, home, &mut rng, &mut phase));
        }
    }
    for i in 0..terrain.zones().len() {
        let Some(home) = angler_home(&cx, i) else { continue };
        let Some(p) = cx.pick(&mut rng, &home, &MARGINS, &[]) else { continue };
        fish.push(make(Species::Angler, p, 0, rng.f64() < 0.5, home, &mut rng, &mut phase));
    }

    let n = match population {
        Some(total) => total.saturating_sub(fish.len()),
        None => ((world.water_area_mm2() / 1e6 * 100.0).round() as usize).clamp(10, 60),
    };
    let small = (n as f64 * SMALL_SHARE).round() as usize;
    let sizes = group_sizes(small);
    let singles = n - sizes.iter().sum::<usize>();
    let mut placed: Vec<V2> = Vec::new();
    let mut swimmers = Vec::with_capacity(n);

    // The first two schools are one of each kind, the rest are drawn.
    let first = if rng.f64() < 0.5 { Species::Tetra } else { Species::Silver };
    for (g, &size) in sizes.iter().enumerate() {
        let species = match g {
            0 => first,
            1 if first == Species::Tetra => Species::Silver,
            1 => Species::Tetra,
            _ if rng.f64() < 0.5 => Species::Silver,
            _ => Species::Tetra,
        };
        let Some(c) = cx.pick(&mut rng, &tank, &MARGINS, &placed) else { continue };
        placed.push(c);
        let left = rng.f64() < 0.5;
        for _ in 0..size {
            let p = cx.member_point(&mut rng, c);
            swimmers.push(make(species, p, g as u16 + 1, left, tank, &mut rng, &mut phase));
        }
    }

    // Long fish swim on the tall screens; with none, at most one lives in the whole tank.
    let homes = long_homes(world);
    let (mut deck, mut longs) = (Deck(Vec::new()), 0usize);
    for _ in 0..singles {
        let species = deck.draw(&mut rng, !homes.is_empty() || longs == 0);
        let home = if is_long(species) {
            longs += 1;
            let areas: Vec<f64> = homes.iter().map(|h| h.w * h.h).collect();
            let mut left = rng.f64() * areas.iter().sum::<f64>();
            homes.iter().zip(&areas).find(|(_, a)| { left -= **a; left < 0.0 }).map_or(tank, |(h, _)| *h)
        } else {
            tank
        };
        let Some(p) = cx.pick(&mut rng, &home, &MARGINS, &placed) else { continue };
        placed.push(p);
        let left = rng.f64() < 0.5;
        swimmers.push(make(species, p, 0, left, home, &mut rng, &mut phase));
    }
    swimmers.append(&mut fish);
    swimmers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::testkit::{sized_world, world_of};
    use crate::sim::{new_scene, new_scene_with, State};

    const SEEDS: u64 = 30;

    fn count(s: &State, f: impl Fn(&Fish) -> bool) -> usize {
        s.fish.iter().filter(|x| f(x)).count()
    }

    fn swimmers(s: &State) -> usize {
        count(s, |f| !matches!(f.species, Species::Clown | Species::Angler))
    }

    fn inside(r: &RectMm, p: V2) -> bool {
        p.x >= r.x && p.x <= r.right() && p.y >= r.y && p.y <= r.bottom()
    }

    fn shown(w: &World, p: V2) -> bool {
        w.screens.iter().filter(|s| !s.mirror).any(|s| inside(&s.visible, p) && p.x < s.visible.right() && p.y < s.visible.bottom())
    }

    #[test]
    fn swimmer_counts_follow_the_water() {
        for (name, want) in [("docked", 49), ("row3", 51), ("wide-right", 36), ("mobile", 10)] {
            let w = world_of(name);
            for seed in 0..SEEDS {
                let n = swimmers(&new_scene(&w, seed, 0));
                assert!(n.abs_diff(want) <= 2, "{name} seed {seed}: {n} swimmers, want {want} +-2");
            }
        }
    }

    #[test]
    fn schools_are_6_to_12_and_most_of_the_swimmers() {
        for name in ["docked", "row3", "wide-right", "mobile"] {
            let w = world_of(name);
            for seed in 0..SEEDS {
                let s = new_scene(&w, seed, 0);
                let mut sizes = std::collections::BTreeMap::new();
                for f in s.fish.iter().filter(|f| f.school != 0) {
                    assert!(matches!(f.species, Species::Tetra | Species::Silver), "{name}: {:?} in a school", f.species);
                    *sizes.entry((f.school, f.species as u8)).or_insert(0usize) += 1;
                }
                let ids: std::collections::BTreeSet<u16> = sizes.keys().map(|k| k.0).collect();
                assert_eq!(ids.len(), sizes.len(), "{name} seed {seed}: a school mixes species");
                assert!(sizes.values().all(|&n| (6..=12).contains(&n)), "{name} seed {seed}: sizes {sizes:?}");
                let share = sizes.values().sum::<usize>() as f64 / swimmers(&s) as f64;
                assert!((0.6..=0.8).contains(&share), "{name} seed {seed}: share {share}");
                if sizes.len() >= 2 {
                    assert!(sizes.keys().any(|k| k.1 == Species::Tetra as u8) && sizes.keys().any(|k| k.1 == Species::Silver as u8), "{name} seed {seed}: {sizes:?}");
                }
            }
        }
        // 10 swimmers: one group of 7 and 3 loners.
        let s = new_scene(&world_of("mobile"), 1, 0);
        assert_eq!((count(&s, |f| f.school == 1), count(&s, |f| f.school != 0)), (7, 7));
    }

    #[test]
    fn a_full_tank_shows_all_five_loner_kinds() {
        let w = world_of("docked");
        for seed in 0..SEEDS {
            let s = new_scene(&w, seed, 0);
            for sp in SINGLES {
                assert!(s.fish.iter().any(|f| f.species == sp && f.school == 0), "seed {seed}: no {sp:?}");
            }
        }
    }

    #[test]
    fn a_forced_population_is_exact() {
        for name in ["docked", "row3"] {
            let w = world_of(name);
            for seed in 0..SEEDS {
                let n = new_scene_with(&w, seed, 0, Some(67)).fish.len();
                assert_eq!(n, 67, "{name} seed {seed}");
            }
        }
    }

    #[test]
    fn two_clownfish_per_anemone_each_inside_its_water_box() {
        let (mut anemones, mut skipped, mut lost) = (0, 0, 0);
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..50 {
                let s = new_scene(&w, seed, 0);
                let t = &s.terrain;
                for &a in &s.scene.anemones {
                    anemones += 1;
                    let Some(b) = clown_box(t, a) else {
                        skipped += 1;
                        continue;
                    };
                    assert!(b.w >= CLOWN_MIN_W && b.w <= 2.0 * CLOWN_HALF_W + 1e-9 && (b.h - CLOWN_H).abs() < 1e-9, "{name} seed {seed}: {b:?}");
                    let mut x = b.x;
                    while x <= b.right() {
                        let mut y = b.y;
                        while y <= b.bottom() {
                            assert!(!t.solid(x, y), "{name} seed {seed}: rock at {x},{y} in clown box {b:?}");
                            y += 3.0;
                        }
                        assert!(!t.solid(x, b.bottom()), "{name} seed {seed}: rock at the box floor");
                        x += 1.0;
                    }
                    let mine: Vec<_> = s.fish.iter().filter(|f| f.species == Species::Clown && f.home == b).collect();
                    assert!(mine.len() <= 2 && mine.iter().all(|f| inside(&b, f.pos)), "{name} seed {seed}");
                }
                let boxes = s.scene.anemones.iter().filter(|&&a| clown_box(t, a).is_some()).count();
                let clowns = count(&s, |f| f.species == Species::Clown);
                assert!(clowns <= 2 * boxes, "{name} seed {seed}");
                lost += 2 * boxes - clowns;
            }
        }
        assert!(anemones > 100, "{anemones}");
        // Skipping is for the rare dead end.
        assert!(skipped * 20 <= anemones, "{skipped} of {anemones} anemones lost their clownfish");
        assert_eq!(lost, 0, "{lost} clownfish found no spot in a usable box");
    }

    #[test]
    fn one_angler_per_deep_zone_and_only_there() {
        for (name, want) in [("docked", 1), ("row3", 0), ("wide-right", 0), ("mobile", 0)] {
            let w = world_of(name);
            for seed in 0..SEEDS {
                let s = new_scene(&w, seed, 0);
                let anglers: Vec<_> = s.fish.iter().filter(|f| f.species == Species::Angler).collect();
                assert_eq!(anglers.len(), want, "{name} seed {seed}");
                for f in anglers {
                    // Home: the zone's x-range, from a neighbouring floor down to its own.
                    let z = s.terrain.zone_at(f.pos.x).unwrap();
                    assert!(f.home.x >= z.x0 - 1e-9 && f.home.right() <= z.x1 + 1e-9 && (f.home.bottom() - z.floor_y).abs() < 1e-9, "{name}: {:?} vs {z:?}", f.home);
                    let higher = s.terrain.zones().iter().filter(|n| n.floor_y < z.floor_y).map(|n| n.floor_y).fold(f64::NEG_INFINITY, f64::max);
                    assert!(f.home.y >= higher - 1e-9 && f.home.y < z.floor_y, "{name}: home top {} floor {higher}", f.home.y);
                    assert!(s.terrain.zone_at(f.pos.x).is_some_and(|z| z.deep), "{name} seed {seed}: angler outside a deep zone at {:?}", f.pos);
                }
            }
        }
    }

    #[test]
    fn every_fish_spawns_in_shown_free_water_inside_its_home() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..SEEDS {
                let s = new_scene(&w, seed, 0);
                for f in &s.fish {
                    assert!(shown(&w, f.pos), "{name} seed {seed}: {:?} not shown at {:?}", f.species, f.pos);
                    assert!(!s.terrain.solid(f.pos.x, f.pos.y), "{name} seed {seed}: {:?} in rock at {:?}", f.species, f.pos);
                    assert!(inside(&f.home, f.pos), "{name} seed {seed}: {:?} at {:?} outside home {:?}", f.species, f.pos, f.home);
                    assert_eq!(f.facing, if f.vel.x < 0.0 { -1.0 } else { 1.0 });
                }
            }
        }
    }

    #[test]
    fn long_fish_live_on_the_tall_screens() {
        let w = world_of("docked");
        let ext: Vec<RectMm> = w.screens.iter().filter(|s| s.visible.h >= LONG_SCREEN_MM).map(|s| s.visible).collect();
        assert_eq!(ext.len(), 2);
        let union = bounds(ext.into_iter()).unwrap();
        assert_eq!(long_homes(&w), vec![union]);
        let mut longs = 0;
        for seed in 0..SEEDS {
            for f in new_scene(&w, seed, 0).fish.iter().filter(|f| f.len > LONG_MM) {
                longs += 1;
                assert_eq!(f.home, union, "seed {seed}: {:?}", f.species);
            }
        }
        assert!(longs > 0);
        // Short singles and everyone else may roam the whole tank.
        assert!(new_scene(&w, 1, 0).fish.iter().any(|f| f.len <= LONG_MM && f.home.w > union.w));
        // No tall screen: at most one long fish, in the whole tank.
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            if !long_homes(&w).is_empty() {
                continue;
            }
            for seed in 0..SEEDS {
                let s = new_scene(&w, seed, 0);
                assert!(count(&s, |f| f.len > LONG_MM) <= 1, "{name} seed {seed}");
            }
        }
        assert!(long_homes(&world_of("mobile")).is_empty());
    }

    #[test]
    fn odd_worlds_do_not_panic() {
        let empty = World::build(&[], &crate::config::Config::default());
        assert!(new_scene_with(&empty, 1, 0, Some(40)).fish.is_empty());
        for (w, h) in [(120.0, 72.0), (100.0, 10.0), (30.0, 30.0)] {
            for seed in 0..10 {
                let world = sized_world(w, h, 600);
                let s = new_scene(&world, seed, 0);
                let forced = new_scene_with(&world, seed, 0, Some(30));
                for st in [&s, &forced] {
                    assert!(st.fish.iter().all(|f| !st.terrain.solid(f.pos.x, f.pos.y) && inside(&f.home, f.pos)), "{w}x{h} seed {seed}");
                }
            }
        }
    }

    #[test]
    fn same_seed_same_fish_and_home_is_hashed() {
        let w = world_of("docked");
        let a = new_scene(&w, 4, 0);
        assert_eq!(a.hash(), new_scene(&w, 4, 0).hash());
        let mut b = a.clone();
        b.fish[0].home.w += 1.0;
        assert_ne!(a.hash(), b.hash());
        let mut c = a.clone();
        c.fish[0].cruise += 1.0;
        assert_ne!(a.hash(), c.hash());
        let mut d = a.clone();
        d.fish[0].school += 1;
        assert_ne!(a.hash(), d.hash());
    }
}
