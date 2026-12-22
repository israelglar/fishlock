use super::{bottom, jelly};
use super::species::{MAX_SPEED, MIN_SPEED};
use super::steer::{hold_forces, HIDDEN_AFTER, HIDDEN_BOOST};
use super::water::Water;
use super::residents::cleaner;
use super::visitors::shark_at;
use super::{Bubble, Fish, State, DT};
use crate::geom::V2;
use crate::rng::Rng;
use crate::terrain::Terrain;
use crate::world::ART_MM;

/// Margin kept between a fish and the ground or a wall, mm.
const M: f64 = 2.0;
/// Keeps `ground - M` strictly above the ground line, which `clear` tests with `solid`.
const LIFT_EPS: f64 = 1e-6;
/// Ground that rises by at most this much in one step is a gentle slope or dune: the fish is
/// lifted over it. A fish moves at most ~2.5 mm per step and slopes are 35 degrees (<= 1.8 mm
/// rise per step), so anything above 3 mm is a cliff and bounces instead of teleporting up.
const LIFT_MAX: f64 = 3.0;
/// Forces are worked out every third step (10 Hz) and held in between.
const FORCE_DIV: u64 = 3;
/// Random nudge per axis per step, mm/s^2 (the mockup's 9 px/s^2).
const WANDER: f64 = 13.5;
/// A fish climbs or dives at most this share of its cruise speed.
const MAX_VY: f64 = 0.45;
/// Vertical speed bleeds off at this rate per second.
const VY_DAMP: f64 = 0.5;
/// Turning round (-1 to 1) takes 0.4 s.
const TURN_PER_STEP: f64 = 5.0 * DT;

pub fn step(s: &mut State) {
    let State { terrain, water, fish, eels, crab, rng, scene, local_step, scene_seed, heart: run, cleaning, babies, .. } = s;
    if *local_step % FORCE_DIV == 0 {
        note_hidden(water, fish);
        hold_forces(terrain, water, fish, *scene_seed, *local_step, shark_at(&scene.visits, terrain, *local_step));
        bottom::step_eels(eels, fish, FORCE_DIV as f64 * DT);
    }
    let step = *local_step;
    let driven = |i| run.as_ref().is_some_and(|h| h.has(i)) || cleaning.as_ref().is_some_and(|c| c.drives(i, step));
    move_fish(terrain, water, fish, rng, driven);
    if let Some(h) = run.as_ref() {
        super::heart::drive(h, terrain, water, fish, *local_step);
    }
    if let Some(c) = cleaning.as_ref() {
        cleaner::drive(c, terrain, water, fish, *local_step);
    }
    // After both drives: the parent has moved for this step.
    if babies.as_mut().is_some_and(|b| !b.follow(fish)) {
        *babies = None;
    }
    if let (Some(c), Some(range)) = (crab.as_mut(), scene.crab) {
        bottom::step_crab(c, range, *local_step as f64 * DT);
    }
    let terrain = s.terrain.clone();
    step_bubbles(&terrain, s);
    s.local_step += 1;
    super::heart::update(s);
    cleaner::update(s);
    // On the plant tick, with the plants: position and pulse change on the same frame.
    if s.local_step.is_multiple_of(super::PLANT_DIV) {
        let t = s.plant_time();
        jelly::step(&mut s.jellies, t);
    }
}

/// No ground or wall at, just below, or 2 mm to either side of the point.
fn clear(t: &Terrain, p: V2) -> bool {
    !t.solid(p.x, p.y) && !t.solid(p.x, p.y + M) && t.wall(p.x - M, p.y).is_none() && t.wall(p.x + M, p.y).is_none()
}

/// Hard invariant: fish stay strictly inside the water and their home. `prev` was valid.
/// Order: tank and home first, then the terrain; whatever still breaks either goes back to `prev`.
pub(super) fn confine(t: &Terrain, w: &Water, f: &mut Fish, prev: V2) {
    if !(f.pos.x.is_finite() && f.pos.y.is_finite() && f.vel.x.is_finite() && f.vel.y.is_finite()) {
        f.pos = prev;
        f.vel = V2::ZERO;
        return;
    }
    let h = f.home;
    let (x0, x1) = ((t.x_min + M).max(h.x), (t.x_max - M).min(h.right()));
    let y0 = (t.surface + M).max(h.y);
    if f.pos.x < x0 {
        f.pos.x = x0;
        f.vel.x = f.vel.x.abs();
    }
    if f.pos.x > x1 {
        f.pos.x = x1;
        f.vel.x = -f.vel.x.abs();
    }
    if f.pos.y < y0 {
        f.pos.y = y0;
        f.vel.y = f.vel.y.abs();
    }
    if f.pos.y > h.bottom() {
        f.pos.y = h.bottom();
        f.vel.y = -f.vel.y.abs();
    }
    let ok = |p: V2| clear(t, p) && p.x >= h.x && p.x <= h.right() && p.y >= h.y && p.y <= h.bottom();
    if w.open_near(f.pos, M) || ok(f.pos) {
        return;
    }
    // Gentle rise (slope, dune): lift the fish over it.
    let g = t.ground(f.pos.x) - M - LIFT_EPS;
    if f.pos.y > g && t.ground(prev.x) - t.ground(f.pos.x) <= LIFT_MAX {
        f.pos.y = g;
        f.vel.y = -f.vel.y.abs();
        if ok(f.pos) {
            return;
        }
    }
    // Cliff or wall: bounce back sideways instead of teleporting up.
    f.pos.x = prev.x;
    f.vel.x = -f.vel.x;
    f.pos.y = f.pos.y.min(t.ground(prev.x) - M - LIFT_EPS);
    if ok(f.pos) {
        return;
    }
    // Both failed: `prev` was valid.
    f.pos = prev;
    f.vel = f.vel * -1.0;
}

/// Counts how long each fish has been out of sight, in the steps since the last count (the force
/// rate): reset the moment a screen shows it.
fn note_hidden(w: &Water, fish: &mut [Fish]) {
    for f in fish {
        f.hidden_steps = if w.shown(f.pos) { 0 } else { f.hidden_steps.saturating_add(FORCE_DIV as u32) };
    }
}

/// Held force plus a little wander, then speed limits, the move, the hard limits and the turn.
fn move_fish(t: &Terrain, w: &Water, fish: &mut [Fish], rng: &mut Rng, driven: impl Fn(usize) -> bool) {
    for (i, f) in fish.iter_mut().enumerate() {
        // One draw feeds both axes: its two halves are two uniform numbers.
        let r = rng.next_u64();
        // A fish in the birthday heart or at the cleaner station is moved by its own drive (specs 3.4, 2.7); it still
        // draws its number, so the others' wander is unchanged.
        if driven(i) {
            continue;
        }
        let unit = |bits: u64| bits as f64 / (1u64 << 32) as f64 * 2.0 - 1.0;
        let wander = V2::new(unit(r >> 32), unit(r & 0xFFFF_FFFF)) * WANDER;
        // Out of sight for long, a fish hurries back: nobody sees it swim fast.
        let boost = if f.hidden_steps >= HIDDEN_AFTER { HIDDEN_BOOST } else { 1.0 };
        let prev = f.pos;
        f.vel = f.vel + (f.force + wander) * DT;
        f.vel.y *= 1.0 - VY_DAMP * DT;
        // Climb rate first, then the speed limits on what is left of the speed: clamping the
        // climb afterwards would leave a fish that swims mostly up or down with a sideways speed
        // near zero, flipping left and right with every nudge. A fish hurrying back turns round at
        // once when its force is against it: the speed floor would otherwise hold it to its way.
        let max_vy = MAX_VY * f.cruise * boost;
        f.vel.y = f.vel.y.clamp(-max_vy, max_vy);
        let want = f.vel.len().clamp(f.cruise * MIN_SPEED, f.cruise * MAX_SPEED * boost);
        let vx = (want * want - f.vel.y * f.vel.y).max(0.0).sqrt();
        let dir = if boost > 1.0 && f.vel.x.abs() < 0.5 * want && f.force.x.abs() > 1.0 { f.force.x } else if f.vel.x != 0.0 { f.vel.x } else { f.facing };
        f.vel.x = vx.copysign(dir);
        f.pos = f.pos + f.vel * DT;
        confine(t, w, f, prev);
        turn_to(f, if f.vel.x < 0.0 { -1.0 } else { 1.0 });
    }
}

/// Turns `f` toward `want` (-1 left, 1 right), by at most `TURN_PER_STEP`.
pub(super) fn turn_to(f: &mut Fish, want: f64) {
    f.facing = (f.facing + (want - f.facing).clamp(-TURN_PER_STEP, TURN_PER_STEP)).clamp(-1.0, 1.0);
}

/// Vents blow this many bubbles a second; the chest's is steadier and faster than the floor's.
const CHEST_RATE: f64 = 1.2;
const VENT_RATES: [f64; 3] = [0.5, 0.4, 0.35];
/// The chest bursts for `BURST_LEN` s out of every `BURST_EVERY` s at 26 times its rate.
const BURST_EVERY: f64 = 9.0;
const BURST_LEN: f64 = 0.7;
const BURST_BOOST: f64 = 26.0;
/// A bubble starts within this many mm of its vent, mm.
const VENT_SPREAD: f64 = 7.5;
/// Bubbles rise `(BASE + PER_SIZE * size)` art pixels a second.
pub(crate) const RISE_BASE: f64 = 20.0 * ART_MM;
pub(crate) const RISE_PER_SIZE: f64 = 5.0 * ART_MM;
/// A bubble pops this far under the surface, mm.
pub(crate) const POP_DEPTH: f64 = 12.0;
/// Hard bound on live bubbles: the vents' own rates never reach it.
const MAX_BUBBLES: usize = 400;

fn step_bubbles(terrain: &Terrain, s: &mut State) {
    let burst = s.time() % BURST_EVERY < BURST_LEN;
    for i in 0..s.scene.vents.len() {
        let rate = match (s.scene.is_chest_vent(i), burst) {
            (true, true) => CHEST_RATE * BURST_BOOST,
            (true, false) => CHEST_RATE,
            (false, _) => VENT_RATES[i % VENT_RATES.len()],
        };
        if s.rng.f64() < (DT * rate).min(1.0) && s.bubbles.len() < MAX_BUBBLES {
            let x = s.scene.vents[i] + s.rng.range(-VENT_SPREAD, VENT_SPREAD);
            let size = if s.rng.f64() < 0.3 { 3 } else if s.rng.f64() < 0.5 { 2 } else { 1 };
            let phase = s.rng.range(0.0, std::f64::consts::TAU);
            let pos = V2::new(x, terrain.ground(x) - 2.0);
            if !terrain.solid(pos.x, pos.y) {
                s.bubbles.push(Bubble { pos, size, phase });
            }
        }
    }
    for b in &mut s.bubbles {
        b.pos.y -= (RISE_BASE + RISE_PER_SIZE * f64::from(b.size)) * DT;
    }
    s.bubbles.retain(|b| b.pos.y > terrain.surface + POP_DEPTH && !terrain.solid(b.pos.x, b.pos.y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{Sim, Species, SEGMENT_STEPS};
    use crate::world::World;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    #[test]
    fn no_upward_teleport_at_cliff() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 1);
        let water = Water::new(&world, &t);
        // Low in the laptop trench, swimming into the wall of the tallest cliff.
        let c = t.cliffs().iter().max_by(|a, b| (a.bottom_y - a.top_y).total_cmp(&(b.bottom_y - b.top_y))).expect("a cliff");
        assert!(c.bottom_y - c.top_y > 100.0, "expected a trench cliff, got {c:?}");
        let y = c.bottom_y - 10.0;
        // First open-water x outside the wall, on the low side.
        let mut d = 0.0;
        while t.wall(c.x + c.low_side * d, y).is_some() {
            d += 0.5;
            assert!(d < 100.0);
        }
        let prev = V2::new(c.x + c.low_side * (d + 2.5), y);
        assert!(clear(&t, prev), "fixture point must start in water");
        let vel = V2::new(-c.low_side * 55.0, 33.0);
        let mut f = Fish::new(Species::Tetra, prev + vel * DT * 3.0, vel);
        confine(&t, &water, &mut f, prev);
        assert!(f.pos.y >= y - 5.0, "teleported up: {:?}", f.pos);
        assert!(!t.solid(f.pos.x, f.pos.y), "in solid: {:?}", f.pos);
        assert!(f.pos.y < t.ground(f.pos.x), "in ground: {:?}", f.pos);
    }

    #[test]
    fn gentle_rise_lifts_without_bounce() {
        let world = world_of("docked");
        // Ground that rises 0.4..2.5 mm over 2 mm of x (dune flank or 35 degree slope) away from any
        // cliff, with a fish gliding into it just above the ground: every such case is a lift.
        let mut candidates = 0;
        for seed in 0..12 {
            let t = Terrain::new(&world, seed);
            let water = Water::new(&world, &t);
            for i in 0..1500 {
                let x = t.x_min + 5.0 + i as f64 * 0.5;
                let rise = t.ground(x) - t.ground(x + 2.0);
                if t.ground(x + 2.0) <= t.surface + 10.0 || !(0.4..2.5).contains(&rise) || t.cliffs().iter().any(|c| (c.x - x).abs() < 60.0) {
                    continue;
                }
                let prev = V2::new(x, t.ground(x) - 2.5);
                let mut f = Fish::new(Species::Tetra, V2::new(x + 2.0, prev.y), V2::new(60.0, 0.0));
                if !clear(&t, prev) || clear(&t, f.pos) {
                    continue; // not a case where the step runs into the rise
                }
                candidates += 1;
                confine(&t, &water, &mut f, prev);
                assert!(f.pos.x == prev.x + 2.0, "seed {seed} x {x}: bounced, now {:?}", f.pos);
                assert!(f.vel.x > 0.0, "seed {seed} x {x}: vx flipped {:?}", f.vel);
                assert!(!t.solid(f.pos.x, f.pos.y), "seed {seed} x {x}: solid {:?}", f.pos);
                assert!(f.pos.y >= prev.y - 3.0 - 2.5, "lifted too far: {:?}", f.pos);
            }
        }
        assert!(candidates >= 50, "only {candidates} candidates");
    }

    /// Steps from the first with the fish swimming the other way until it faces that way fully.
    fn steps_to_turn(vel_x: f64, facing: f64) -> usize {
        let world = world_of("docked");
        let t = Terrain::new(&world, 1);
        let water = Water::new(&world, &t);
        let mut f = Fish::new(Species::Tetra, V2::new(300.0, 100.0), V2::new(vel_x, 0.0));
        f.facing = facing;
        let mut rng = Rng::new(1);
        for n in 1..=60 {
            move_fish(&t, &water, std::slice::from_mut(&mut f), &mut rng, |_| false);
            if f.facing == -facing {
                return n;
            }
        }
        panic!("never finished turning: {}", f.facing);
    }

    #[test]
    fn a_full_turn_takes_twelve_steps_either_way() {
        for (vel, facing) in [(30.0, -1.0), (-30.0, 1.0)] {
            let n = steps_to_turn(vel, facing);
            assert!((11..=13).contains(&n), "turn from {facing} took {n} steps");
        }
    }

    #[test]
    fn nan_position_is_rejected() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 1);
        let water = Water::new(&world, &t);
        let prev = V2::new(300.0, 100.0);
        let mut f = Fish::new(Species::Tetra, V2::new(f64::NAN, 100.0), V2::new(1.0, 1.0));
        confine(&t, &water, &mut f, prev);
        assert_eq!(f.pos, prev);
    }

    /// Fish must keep moving: none may stay inside a 5 mm radius for 20 s, e.g. jittering at a wall.
    #[test]
    fn no_fish_gets_stuck() {
        for name in ["docked", "wide-right", "mobile"] {
            let mut sim = Sim::new(world_of(name), 11, 0);
            let mut anchors: Vec<(V2, u64)> = sim.state.fish.iter().map(|f| (f.pos, 0)).collect();
            for step in 1..=9000u64 {
                sim.advance_to(step);
                for (f, a) in sim.state.fish.iter().zip(anchors.iter_mut()) {
                    if (f.pos - a.0).len() > 5.0 {
                        *a = (f.pos, step);
                    }
                    assert!(step - a.1 < 20 * 30, "{name}: fish stuck at {:?} since step {}", f.pos, a.1);
                }
            }
        }
    }

    /// A seed of `docked` whose tank has a chest, with that chest's vent.
    fn chest_tank() -> (Sim, f64) {
        let world = world_of("docked");
        for seed in 1..40 {
            let sim = Sim::with_population(world.clone(), seed, 0, Some(0));
            if let Some(i) = (0..sim.state.scene.vents.len()).find(|&i| sim.state.scene.is_chest_vent(i)) {
                let x = sim.state.scene.vents[i];
                return (sim, x);
            }
        }
        panic!("no seed has a chest");
    }

    /// Bubbles just born at the chest's vent: still within 45 mm of the ground.
    fn fresh_at(sim: &Sim, x: f64) -> usize {
        let t = &sim.state.terrain;
        sim.state.bubbles.iter().filter(|b| (b.pos.x - x).abs() <= VENT_SPREAD + 0.1 && b.pos.y > t.ground(x) - 45.0).count()
    }

    #[test]
    fn the_chest_bursts_for_a_moment_every_nine_seconds() {
        let (mut sim, x) = chest_tank();
        // End of the first burst (0.7 s), a calm stretch, then the second burst (9.0..9.7 s).
        sim.advance_to(21);
        let burst = fresh_at(&sim, x);
        sim.advance_to(75);
        let calm = fresh_at(&sim, x);
        sim.advance_to(9 * 30 + 21);
        let again = fresh_at(&sim, x);
        assert!(burst >= 12 && again >= 12, "bursts gave {burst} and {again} fresh bubbles");
        assert!(calm <= 4, "{calm} fresh bubbles in a calm second");
    }

    #[test]
    fn bubbles_have_three_sizes_rise_faster_when_bigger_and_pop_at_the_surface() {
        let (mut sim, _) = chest_tank();
        let mut sizes = [0; 4];
        let mut popped = false;
        for step in 1..=30 * 60u64 {
            sim.advance_to(step);
            for b in &sim.state.bubbles {
                assert!((1..=3).contains(&b.size));
                assert!(b.pos.y > sim.state.terrain.surface);
                sizes[usize::from(b.size)] += 1;
            }
            popped |= step > 30 * 50 && sim.state.bubbles.iter().all(|b| b.pos.y > sim.state.terrain.surface + POP_DEPTH);
        }
        assert!(sizes[1] > 0 && sizes[2] > 0 && sizes[3] > 0 && popped, "{sizes:?}");
        let rise = |size: u8| (RISE_BASE + RISE_PER_SIZE * f64::from(size)) * DT;
        assert!(rise(3) > rise(2) && rise(2) > rise(1));
    }

    #[test]
    fn live_bubbles_stay_bounded_over_thirty_minutes() {
        let mut sim = Sim::with_population(world_of("docked"), 3, 0, Some(0));
        let mut most = 0;
        for step in (0..SEGMENT_STEPS).step_by(3) {
            sim.advance_to(step);
            most = most.max(sim.state.bubbles.len());
        }
        assert!(most > 10 && most < MAX_BUBBLES, "most live bubbles: {most}");
    }
}
