//! What pushes a fish, worked out every third step (10 Hz) and held in `Fish::force`: its school
//! or its neighbours, the ground and walls, its home's edges, and, when it has been out of sight
//! too long, the way back to visible water. Accelerations are mm/s^2.

use super::depth;
use super::species::MAX_SPEED;
use super::visitors::fear;
use super::water::{Water, SLOPE};
use super::{Fish, Species};
use crate::geom::{RectMm, V2};
use crate::terrain::Terrain;

/// Steps in a row out of sight (4 s) before a fish heads back to visible water.
pub const HIDDEN_AFTER: u32 = 120;
/// A fish out of sight for half a second is already nudged back toward visible water, this hard
/// (mm/s^2): it stops wandering into hidden bands, where the later hurry would only push it down.
const NUDGE_AFTER: u32 = 15;
const NUDGE: f64 = 180.0;
/// A hidden fish swims this much faster than it would: nobody can see it.
pub const HIDDEN_BOOST: f64 = 3.0;

/// School rules (the mockup's, in mm): pull to the mates' centre, match their velocity, keep apart.
const COHESION: (f64, f64) = (0.7, 0.9);
const ALIGN: f64 = 1.2;
const APART: f64 = 19.5;
const APART_K: f64 = 4.0;
/// A school in fear of the shark (`fear` at its centre, 0..=1) pulls together this many times harder on top,
/// and lets its fish this share closer: a bait ball, about 9.5 mm from its centre on average. Packed closer (0.5: 6.4 mm)
/// the fish cover each other and it is a blob.
const BAIT_PULL: f64 = 3.0;
const BAIT_PACK: f64 = 0.25;
/// Loners keep this far from every fish but a clownfish, and shove away at this strength.
const SPACE: f64 = 45.0;
const SPACE_K: V2 = V2 { x: 21.0, y: 27.0 };
/// The two clownfish of an anemone (they share a home box) keep this far apart, as an ellipse
/// (fish are about 31 mm long and 18 mm tall), and shove away at this strength, so they read as
/// a pair bobbing over the anemone and not as one striped blob.
const PAIR_SPACE: V2 = V2 { x: 32.0, y: 16.0 };
const PAIR_K: V2 = V2 { x: 30.0, y: 40.0 };
/// Each of the pair also leans toward its own lane in the box (the lower index the upper one),
/// at this many mm/s^2 per mm off it: two lanes are 18 mm apart, so the fish pass instead of
/// overlapping.
const LANE_GAIN: f64 = 6.0;
const LANES: (f64, f64) = (0.2, 0.8);
/// Home edges: the push starts this far in (at most a quarter of the region) and is this strong.
const EDGE: f64 = 30.0;
/// The side push starts this far inside the shown water: a fast fish carries on a while.
const SIDE_INSET: f64 = 22.0;
/// The band under the surface and above the floor is thinner, so fish also swim near the top.
const EDGE_Y: f64 = 15.0;
const EDGE_K: V2 = V2 { x: 39.0, y: 21.0 };
/// Ground: a fish keeps this far above it, pushed up at `GROUND_K`; it looks 1.5 body lengths
/// ahead for cliffs and rising ground and turns away at `SIDE_K`. Gentle enough that a 10 mm/s
/// fish takes a second or so to turn, not a snap.
const GROUND_GAP: f64 = 28.0;
const GROUND_K: f64 = 36.0;
const SIDE_K: f64 = 36.0;
const SIDE_GAP: f64 = 14.0;
/// Nothing solid within this far below means the fish is in open water.
const OPEN_BELOW: f64 = 34.0;
/// A hidden fish this much closer than this in x does not turn round to reach its target, mm.
const TURN_MIN_DX: f64 = 15.0;
/// How hard a hidden fish steers onto its course, per second.
const SEEK_GAIN: f64 = 3.0;

/// 0 at `m` mm from an edge, 1 from a third of the way in (and beyond the edge itself).
fn ramp(gap: f64, m: f64) -> f64 {
    if gap >= m {
        0.0
    } else {
        (3.0 * (1.0 - gap / m)).min(1.0)
    }
}

/// Soft push back inside `r`: it starts `EDGE` mm from each edge, at most a quarter of `r`.
fn edge_push(r: &RectMm, p: V2) -> V2 {
    let (mx, my) = (EDGE.min(r.w / 4.0), EDGE_Y.min(r.h / 4.0));
    V2::new(
        EDGE_K.x * (ramp(p.x - r.x, mx) - ramp(r.right() - p.x, mx)),
        EDGE_K.y * (ramp(p.y - r.y, my) - ramp(r.bottom() - p.y, my)),
    )
}

/// Away from the ground, cliff walls and rising ground ahead.
fn ground_push(t: &Terrain, p: V2, len: f64) -> V2 {
    let below = [-0.5 * len, 0.0, 0.5 * len].iter().map(|dx| t.ground(p.x + dx) - p.y).fold(f64::INFINITY, f64::min);
    let mut a = V2::new(0.0, -GROUND_K * ramp(below, GROUND_GAP));
    for dx in [-1.5 * len, 1.5 * len] {
        let x = p.x + dx;
        if t.solid(x, p.y) || t.solid(x, p.y + 0.4 * len) || t.ground(x) - p.y < SIDE_GAP {
            a.x -= dx.signum() * SIDE_K;
        }
    }
    a
}

/// Pair forces inside one school (`g` is all of it).
fn school(g: &mut [Fish], shark: Option<V2>) {
    let n = g.len();
    if n < 2 {
        g.iter_mut().for_each(|f| f.force = V2::ZERO);
        return;
    }
    let m = (n - 1) as f64;
    let (mut sp, mut sv) = (V2::ZERO, V2::ZERO);
    for f in g.iter() {
        sp = sp + f.pos;
        sv = sv + f.vel;
    }
    let k = fear(shark, sp * (1.0 / n as f64));
    let pull = 1.0 + BAIT_PULL * k;
    let apart = APART * (1.0 - BAIT_PACK * k);
    for i in 0..n {
        let (p, v) = (g[i].pos, g[i].vel);
        let (mx, my) = ((sp.x - p.x) / m - p.x, (sp.y - p.y) / m - p.y);
        let mut a = V2::new(mx * (COHESION.0 * pull), my * (COHESION.1 * pull)) + ((sv - v) * (1.0 / m) - v) * ALIGN;
        for (j, o) in g.iter().enumerate() {
            let d = o.pos - p;
            let dist = d.len();
            if j != i && dist < apart && dist > 1e-6 {
                a = a - d * (APART_K * (apart - dist) / dist);
            }
        }
        g[i].force = a;
    }
}

fn home_lane(f: &Fish, upper: bool) -> f64 {
    f.home.y + f.home.h * if upper { LANES.0 } else { LANES.1 }
}

/// A loner's personal space against everyone but the clownfish, which only keep their own
/// anemone's other clownfish at a distance.
fn space(fish: &[Fish], i: usize) -> V2 {
    let (me, p) = (&fish[i], fish[i].pos);
    let mut a = V2::ZERO;
    for (j, o) in fish.iter().enumerate() {
        let d = o.pos - p;
        let dist2 = d.x * d.x + d.y * d.y;
        if j == i {
            continue;
        }
        if o.species != Species::Clown && dist2 < SPACE * SPACE {
            let dist = dist2.sqrt() + 0.01;
            a = a - V2::new(d.x / dist * SPACE_K.x, d.y / dist * SPACE_K.y);
        } else if me.species == Species::Clown && me.hidden_steps == 0 && o.species == Species::Clown && o.home == me.home {
            // (Not while out of sight: a box may reach above the water, and nobody sees the pair
            // overlap there; the way back to the water is not to be held up by it.)
            a.y -= LANE_GAIN * (p.y - home_lane(me, i < j));
            // On top of each other, the lower index goes left.
            let e = if d.len() < 1e-6 { V2::new(if i < j { 0.01 } else { -0.01 }, 0.0) } else { d };
            let e = V2::new(e.x / PAIR_SPACE.x, e.y / PAIR_SPACE.y);
            let r = e.len();
            if r < 1.0 {
                let k = (1.0 - r) / r;
                a = a - V2::new(e.x * k * PAIR_K.x, e.y * k * PAIR_K.y);
            }
        }
    }
    a
}

/// Course of a fish that has been out of sight: toward the nearest visible water in its home,
/// as a velocity that lets it get there as fast as `HIDDEN_BOOST` allows (dives are slower).
fn seek(t: &Terrain, w: &Water, f: &Fish) -> V2 {
    let Some(q) = w.nearest_view(t, &f.home, f.pos) else { return V2::ZERO };
    let d = q - f.pos;
    let vmax = HIDDEN_BOOST * f.cruise * MAX_SPEED;
    let time = (d.x.abs().max(d.y.abs() / SLOPE) / vmax).max(0.5);
    let mut want = d * (1.0 / time);
    // Straight up or down it keeps the way it faces instead of flickering left and right.
    if d.x.abs() < TURN_MIN_DX {
        want.x = f.vel.x.signum() * want.x.abs().max(0.5 * f.cruise);
    }
    (want - f.vel) * SEEK_GAIN
}

/// Recompute every fish's held force.
pub fn hold_forces(t: &Terrain, w: &Water, fish: &mut [Fish], seed: u64, step: u64, shark: Option<V2>) {
    let n = fish.len();
    let mut a = 0;
    while a < n {
        let id = fish[a].school;
        let mut b = a + 1;
        while id != 0 && b < n && fish[b].school == id {
            b += 1;
        }
        if id != 0 {
            school(&mut fish[a..b], shark);
        } else {
            fish[a].force = space(fish, a);
        }
        a = b;
    }
    // The tank's own edges are the screens' outer edges; the push starts inside what they show.
    let b = w.bounds();
    let tank = RectMm { x: b.x.max(t.x_min) + SIDE_INSET, y: b.y.max(t.surface), w: (b.w - 2.0 * SIDE_INSET).max(0.0), h: 1e6 };
    for (i, f) in fish.iter_mut().enumerate() {
        // A clownfish's box and an angler's zone are their whole world: only their own edges count.
        let bounds = if matches!(f.species, Species::Clown | Species::Angler) { f.home } else { tank.clip(&f.home) };
        let mut a = f.force + edge_push(&bounds, f.pos);
        // Clownfish live in a box that is water to its edges: nothing to avoid.
        if f.species != Species::Clown && !w.open_far(f.pos, OPEN_BELOW) {
            a = a + ground_push(t, f.pos, f.len);
        }
        if f.hidden_steps >= HIDDEN_AFTER {
            a = a + seek(t, w, f);
        } else if f.hidden_steps >= NUDGE_AFTER && f.species != Species::Clown {
            if let Some(q) = w.nearest_view(t, &f.home, f.pos) {
                let d = q - f.pos;
                a = a + d * (NUDGE / (d.len() + 1e-6));
            }
        } else if let Some(key) = depth::key(f, i) {
            let epoch = depth::epoch_of(seed, key, step);
            if epoch != f.pref_epoch {
                (f.pref, f.pref_epoch) = (depth::preferred_y(w, t, &f.home, seed, key, epoch), epoch);
            }
            if let Some(y) = f.pref {
                a.y += depth::pull(w, t, f.pos, y);
            }
        }
        f.force = a;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{shark_at, Sim, VisitorKind};
    use std::sync::Arc;
    use crate::world::World;

    fn setup(name: &str) -> (World, Terrain, Water) {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let t = Terrain::new(&world, 1);
        let w = Water::new(&world, &t);
        (world, t, w)
    }

    fn force_on(t: &Terrain, w: &Water, f: Fish) -> V2 {
        let mut v = vec![f];
        hold_forces(t, w, &mut v, 1, 0, None);
        v[0].force
    }

    #[test]
    fn ground_pushes_up_gently_and_only_when_close() {
        let (_, t, w) = setup("docked");
        let x = 300.0;
        let g = t.ground(x);
        let at = |gap: f64| force_on(&t, &w, Fish::new(Species::Angler, V2::new(x, g - gap), V2::new(15.0, 0.0)));
        assert_eq!(at(60.0), V2::ZERO, "open water pushes nothing");
        let (near, close) = (at(20.0), at(8.0));
        assert!(near.y < 0.0 && close.y <= near.y, "{near:?} {close:?}");
        assert!(close.y > -40.0, "a calm push, not a snap: {close:?}");
    }

    #[test]
    fn a_cliff_ahead_turns_the_fish_away() {
        let (_, t, w) = setup("docked");
        let c = t.cliffs().iter().max_by(|a, b| (a.bottom_y - a.top_y).total_cmp(&(b.bottom_y - b.top_y))).unwrap();
        let y = c.bottom_y - 60.0;
        let mut d = 0.0;
        while t.wall(c.x + c.low_side * d, y).is_some() {
            d += 0.5;
        }
        let f = Fish::new(Species::Tang, V2::new(c.x + c.low_side * (d + 15.0), y), V2::new(-c.low_side * 15.0, 0.0));
        let a = force_on(&t, &w, f);
        assert!(a.x * c.low_side > 0.0, "should be pushed off the wall: {a:?}");
    }

    #[test]
    fn school_mates_keep_apart_and_come_together() {
        let (_, t, w) = setup("docked");
        let mk = |x: f64, y: f64| Fish { school: 1, ..Fish::new(Species::Tetra, V2::new(x, y), V2::new(30.0, 0.0)) };
        let mut close = vec![mk(300.0, 100.0), mk(310.0, 100.0)];
        hold_forces(&t, &w, &mut close, 1, 0, None);
        assert!(close[0].force.x < 0.0 && close[1].force.x > 0.0, "too close: {:?}", close.iter().map(|f| f.force).collect::<Vec<_>>());
        let mut far = vec![mk(300.0, 100.0), mk(380.0, 100.0)];
        hold_forces(&t, &w, &mut far, 1, 0, None);
        assert!(far[0].force.x > 0.0 && far[1].force.x < 0.0, "too far");
    }

    #[test]
    fn a_shark_out_of_reach_changes_no_bit_of_any_force() {
        let (world, t, w) = setup("docked");
        let fish = Sim::new(world, 1, 300).state.fish;
        assert!(fish.iter().any(|f| f.school != 0));
        let forces = |shark| {
            let mut v = fish.clone();
            hold_forces(&t, &w, &mut v, 1, 300, shark);
            v.iter().map(|f| (f.force.x.to_bits(), f.force.y.to_bits())).collect::<Vec<_>>()
        };
        // Every fish is under the surface, so this is at least 300 mm from each.
        assert_eq!(forces(None), forces(Some(V2::new(fish[0].pos.x, t.surface - 300.0))));
    }

    /// Each school's centre and how far each of its fish is from it, mm.
    fn schools(fish: &[Fish]) -> Vec<(V2, Vec<f64>)> {
        fish.chunk_by(|a, b| a.school == b.school)
            .filter(|g| g[0].school != 0 && g.len() > 1)
            .map(|g| {
                let c = g.iter().fold(V2::ZERO, |s, f| s + f.pos) * (1.0 / g.len() as f64);
                (c, g.iter().map(|f| (f.pos - c).len()).collect())
            })
            .collect()
    }

    /// The rules that hold whatever the schools do: out of the rock, at home, and not out of sight for long.
    fn assert_fish_are_fine(sim: &Sim, at: &str) {
        for f in &sim.state.fish {
            let (p, h) = (f.pos, f.home);
            assert!(!sim.state.terrain.solid(p.x, p.y), "{at}: in rock: {f:?}");
            assert!(p.x >= h.x && p.x <= h.right() && p.y >= h.y && p.y <= h.bottom(), "{at}: outside its home: {f:?}");
            if !matches!(f.species, Species::Clown | Species::Angler) {
                assert!(f.hidden_steps <= 15 * 30, "{at}: hidden for {} s: {f:?}", f.hidden_steps / 30);
            }
        }
    }

    #[test]
    fn schools_bunch_into_a_ball_near_the_shark_and_spread_again() {
        // (sum of distances from the school's centre, samples): with the shark near, and a minute after it.
        let (mut near, mut after, mut calm) = ((0.0, 0), (0.0, 0), (0.0, 0));
        let add = |sum: &mut (f64, usize), d: &[f64]| *sum = (sum.0 + d.iter().sum::<f64>(), sum.1 + d.len());
        for name in ["docked", "row3", "wide-right"] {
            let (world, ..) = setup(name);
            for seed in 1..=8 {
                let forced = Sim::with_forced_visit(world.clone(), seed, 300, VisitorKind::Shark, 0.0).expect("a shark");
                let visit = forced.state.scene.visits[0].clone();
                // Both from step 0: the fear starts before the visit does.
                let mut with = Sim::new(world.clone(), seed, 0);
                with.state.scene = forced.state.scene.clone();
                let mut without = Sim::new(world.clone(), seed, 0);
                Arc::make_mut(&mut without.state.scene).visits.clear();
                let later = visit.start_step + visit.steps(&with.state.terrain) + 60 * 30;
                let mut held = Vec::new();
                for step in 1..=later {
                    with.advance_to(step);
                    assert_fish_are_fine(&with, &format!("{name} seed {seed} step {step}"));
                    let shark = shark_at(&with.state.scene.visits, &with.state.terrain, step);
                    let now = schools(&with.state.fish);
                    held.resize(now.len(), 0);
                    for ((c, d), n) in now.iter().zip(&mut held) {
                        *n = if shark.is_some_and(|s| (s - *c).len() <= 156.0) { *n + 1 } else { 0 };
                        if *n >= 2 * 30 {
                            add(&mut near, d);
                        }
                    }
                }
                without.advance_to(later);
                schools(&with.state.fish).iter().for_each(|(_, d)| add(&mut after, d));
                schools(&without.state.fish).iter().for_each(|(_, d)| add(&mut calm, d));
            }
        }
        let mean = |(sum, n): (f64, usize)| sum / n as f64;
        assert!(near.1 > 1000 && mean(near) < 15.0, "no ball: {} mm over {} samples", mean(near), near.1);
        assert!(mean(near) > 8.0, "a blob, no fish to be told apart: {} mm", mean(near));
        assert!((mean(after) / mean(calm) - 1.0).abs() < 0.25, "not itself again: {} against {} mm", mean(after), mean(calm));
    }

    #[test]
    fn a_shark_leaves_stepping_and_building_at_a_step_the_same() {
        let (world, ..) = setup("docked");
        let mut stepped = Sim::new(world.clone(), 85, 0);
        let v = stepped.state.scene.visits.iter().find(|v| v.kind == VisitorKind::Shark).expect("seed 85 has a shark");
        let half = v.start_step + v.steps(&stepped.state.terrain) / 2;
        for step in 1..=half {
            stepped.advance_to(step);
        }
        assert_eq!(stepped.state.hash(), Sim::new(world, 85, half).state.hash());
    }

    #[test]
    fn loners_shove_each_other_but_ignore_clownfish() {
        let (_, t, w) = setup("docked");
        let tang = || Fish::new(Species::Tang, V2::new(300.0, 100.0), V2::new(15.0, 0.0));
        let other = |sp| Fish::new(sp, V2::new(320.0, 100.0), V2::new(15.0, 0.0));
        let mut with_tang = vec![tang(), other(Species::Butterfly)];
        hold_forces(&t, &w, &mut with_tang, 1, 0, None);
        assert!(with_tang[0].force.x < 0.0);
        let mut with_clown = vec![tang(), other(Species::Clown)];
        hold_forces(&t, &w, &mut with_clown, 1, 0, None);
        assert_eq!(with_clown[0].force.x, 0.0);
    }

    #[test]
    fn home_edge_pushes_back_from_30_mm_but_never_more_than_a_quarter() {
        let r = RectMm { x: 100.0, y: 100.0, w: 400.0, h: 40.0 };
        assert_eq!(edge_push(&r, V2::new(300.0, 120.0)), V2::ZERO);
        assert!(edge_push(&r, V2::new(110.0, 120.0)).x > 0.0);
        assert!(edge_push(&r, V2::new(490.0, 120.0)).x < 0.0);
        // 40 mm tall: the soft band is 10 mm, so 15 mm from the top edge is outside it.
        assert_eq!(edge_push(&r, V2::new(300.0, 115.0)).y, 0.0);
        assert!(edge_push(&r, V2::new(300.0, 104.0)).y > 0.0);
    }

    /// On a 72 mm tall tank the inset water leaves no 20 mm of room above the sand, so the
    /// way back used to be None and a hidden fish stayed hidden for as long as it liked.
    #[test]
    fn fish_on_a_very_short_tank_still_find_their_way_back() {
        use crate::sim::testkit::sized_world;
        for h in [55.0, 72.0] {
            let world = sized_world(120.0, h, 400);
            let mut sim = Sim::new(world, 3, 0);
            assert!(!sim.state.fish.is_empty(), "height {h}: no fish");
            let mut hidden = vec![0u32; sim.state.fish.len()];
            for step in 1..=60 * 30u64 {
                sim.advance_to(step);
                for (f, n) in sim.state.fish.iter().zip(hidden.iter_mut()) {
                    // A resident lives in its own box, which on a tank this short may lie mostly above the water.
                    if matches!(f.species, Species::Clown | Species::Angler) {
                        continue;
                    }
                    *n = if sim.state.water.shown(f.pos) { 0 } else { *n + 1 };
                    assert!(*n <= 15 * 30, "height {h} step {step}: {f:?} hidden for {} s", *n / 30);
                }
            }
        }
    }

    #[test]
    fn a_fish_just_out_of_sight_is_nudged_back_but_a_clownfish_is_left_alone() {
        let (_, t, w) = setup("wide-right");
        // Above the laptop (shown only from y=118), under the wide screen's right edge.
        let at = |sp| Fish { hidden_steps: NUDGE_AFTER, ..Fish::new(sp, V2::new(1000.0, 60.0), V2::new(0.0, 0.0)) };
        let a = force_on(&t, &w, at(Species::Tang));
        assert!(a.y > 0.5 * NUDGE, "should be nudged down toward the laptop's water: {a:?}");
        let c = force_on(&t, &w, at(Species::Clown));
        assert!(c.y.abs() < 1.0, "clownfish are not nudged: {c:?}");
        let seen = force_on(&t, &w, Fish { hidden_steps: 0, ..at(Species::Tang) });
        assert!(seen.y.abs() < NUDGE * 0.5, "not nudged before it has been hidden: {seen:?}");
    }
}
