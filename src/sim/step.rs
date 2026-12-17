use super::{Bubble, Fish, Species, State, DT};
use crate::geom::V2;
use crate::terrain::Terrain;

/// Margin kept between a fish and the ground or a wall, mm.
const M: f64 = 2.0;
/// Keeps `ground - M` strictly above the ground line, which `clear` tests with `solid`.
const LIFT_EPS: f64 = 1e-6;
/// Ground that rises by at most this much in one step is a gentle slope or dune: the fish is
/// lifted over it. A fish moves at most ~2.5 mm per step and slopes are 35 degrees (<= 1.8 mm
/// rise per step), so anything above 3 mm is a cliff and bounces instead of teleporting up.
const LIFT_MAX: f64 = 3.0;

pub fn step(s: &mut State) {
    let terrain = s.terrain.clone();
    step_fish(&terrain, s);
    step_bubbles(&terrain, s);
    s.local_step += 1;
}

fn avoid(t: &Terrain, p: V2, len: f64) -> V2 {
    const MARGIN: f64 = 40.0;
    const K: f64 = 150.0;
    let push = |gap: f64| if gap < MARGIN { K * (1.0 - gap / MARGIN).min(2.0) } else { 0.0 };
    let mut a = V2::ZERO;
    a.x += push(p.x - t.x_min);
    a.x -= push(t.x_max - p.x);
    a.y += push(p.y - t.surface);
    // Ground below, also just ahead and behind so a rising dune is seen before the fish meets it.
    let gap = [-0.5 * len, 0.0, 0.5 * len].iter().map(|dx| t.ground(p.x + dx) - p.y).fold(f64::INFINITY, f64::min);
    a.y -= push(gap);
    // Cliff walls and higher ground to either side, at the fish's height and at its belly.
    for dx in [-1.5 * len, 1.5 * len] {
        let x = p.x + dx;
        if t.solid(x, p.y) || t.solid(x, p.y + 0.4 * len) || t.ground(x) - p.y < MARGIN * 0.5 {
            a.x -= dx.signum() * K;
        }
    }
    a
}

/// No ground or wall at, just below, or 2 mm to either side of the point.
fn clear(t: &Terrain, p: V2) -> bool {
    !t.solid(p.x, p.y) && !t.solid(p.x, p.y + M) && t.wall(p.x - M, p.y).is_none() && t.wall(p.x + M, p.y).is_none()
}

/// Hard invariant: fish stay strictly inside the water. `prev` was valid.
fn confine(t: &Terrain, f: &mut Fish, prev: V2) {
    if !(f.pos.x.is_finite() && f.pos.y.is_finite() && f.vel.x.is_finite() && f.vel.y.is_finite()) {
        f.pos = prev;
        f.vel = V2::ZERO;
        return;
    }
    if f.pos.x < t.x_min + M {
        f.pos.x = t.x_min + M;
        f.vel.x = f.vel.x.abs();
    }
    if f.pos.x > t.x_max - M {
        f.pos.x = t.x_max - M;
        f.vel.x = -f.vel.x.abs();
    }
    if f.pos.y < t.surface + M {
        f.pos.y = t.surface + M;
        f.vel.y = f.vel.y.abs();
    }
    if clear(t, f.pos) {
        return;
    }
    // Gentle rise (slope, dune): lift the fish over it.
    let g = t.ground(f.pos.x) - M - LIFT_EPS;
    if f.pos.y > g && t.ground(prev.x) - t.ground(f.pos.x) <= LIFT_MAX {
        f.pos.y = g;
        f.vel.y = -f.vel.y.abs();
        if clear(t, f.pos) {
            return;
        }
    }
    // Cliff or wall: bounce back sideways instead of teleporting up.
    f.pos.x = prev.x;
    f.vel.x = -f.vel.x;
    f.pos.y = f.pos.y.min(t.ground(prev.x) - M - LIFT_EPS);
    if clear(t, f.pos) {
        return;
    }
    // Both failed: `prev` was valid.
    f.pos = prev;
    f.vel = f.vel * -1.0;
}

fn step_fish(terrain: &Terrain, s: &mut State) {
    let n = s.fish.len();
    let mut acc = Vec::with_capacity(n);
    for i in 0..n {
        let fi = &s.fish[i];
        let (mut coh, mut ali, mut sep) = (V2::ZERO, V2::ZERO, V2::ZERO);
        let mut mates = 0.0;
        for j in 0..n {
            if i == j {
                continue;
            }
            let fj = &s.fish[j];
            let d = fj.pos - fi.pos;
            let dist = d.len();
            if fj.school == fi.school && dist < 150.0 {
                coh = coh + d;
                ali = ali + fj.vel;
                mates += 1.0;
            }
            let min_d = (fi.len + fj.len) * 0.6;
            if dist < min_d && dist > 1e-6 {
                sep = sep - d * ((min_d - dist) / dist);
            }
        }
        let mut a = sep * 4.0;
        if mates > 0.0 && fi.species == Species::Tetra {
            a = a + coh * (0.6 / mates) + (ali * (1.0 / mates) - fi.vel) * 0.8;
        }
        acc.push(a + avoid(terrain, fi.pos, fi.len));
    }
    for (f, a) in s.fish.iter_mut().zip(acc) {
        let wander = V2::new(s.rng.range(-20.0, 20.0), s.rng.range(-12.0, 12.0));
        let sp = f.species.spec();
        let prev = f.pos;
        f.vel = f.vel + (a + wander) * DT;
        let v = f.vel.len();
        f.vel = if v > 1e-9 { f.vel * (v.clamp(sp.min_speed(), sp.max_speed()) / v) } else { V2::new(sp.min_speed(), 0.0) };
        let max_vy = 0.6 * f.vel.len();
        f.vel.y = f.vel.y.clamp(-max_vy, max_vy);
        f.pos = f.pos + f.vel * DT;
        confine(terrain, f, prev);
        // Turns arrive in a later step; until then it faces the way it swims.
        f.facing = if f.vel.x < 0.0 { -1.0 } else { 1.0 };
    }
}

fn step_bubbles(terrain: &Terrain, s: &mut State) {
    for i in 0..s.scene.vents.len() {
        if s.rng.f64() < DT / 1.5 {
            let x = s.scene.vents[i] + s.rng.range(-3.0, 3.0);
            let r = s.rng.range(1.0, 2.5);
            let phase = s.rng.range(0.0, std::f64::consts::TAU);
            let pos = V2::new(x, terrain.ground(x) - 2.0);
            if !terrain.solid(pos.x, pos.y) {
                s.bubbles.push(Bubble { pos, r, phase });
            }
        }
    }
    let t = s.time();
    for b in &mut s.bubbles {
        b.pos.y -= 45.0 * DT;
        b.pos.x += (t * 3.0 + b.phase).sin() * 6.0 * DT;
    }
    s.bubbles.retain(|b| b.pos.y > terrain.surface + b.r && !terrain.solid(b.pos.x, b.pos.y));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::Sim;
    use crate::world::World;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    #[test]
    fn no_upward_teleport_at_cliff() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 1);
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
        let mut f = Fish { pos: prev + vel * DT * 3.0, vel, species: Species::Tetra, school: 0, len: 22.5, facing: 1.0, phase: 0.0 };
        confine(&t, &mut f, prev);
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
            for i in 0..1500 {
                let x = t.x_min + 5.0 + i as f64 * 0.5;
                let rise = t.ground(x) - t.ground(x + 2.0);
                if t.ground(x + 2.0) <= t.surface + 10.0 || !(0.4..2.5).contains(&rise) || t.cliffs().iter().any(|c| (c.x - x).abs() < 60.0) {
                    continue;
                }
                let prev = V2::new(x, t.ground(x) - 2.5);
                let mut f = Fish { pos: V2::new(x + 2.0, prev.y), vel: V2::new(60.0, 0.0), species: Species::Tetra, school: 0, len: 22.5, facing: 1.0, phase: 0.0 };
                if !clear(&t, prev) || clear(&t, f.pos) {
                    continue; // not a case where the step runs into the rise
                }
                candidates += 1;
                confine(&t, &mut f, prev);
                assert!(f.pos.x == prev.x + 2.0, "seed {seed} x {x}: bounced, now {:?}", f.pos);
                assert!(f.vel.x > 0.0, "seed {seed} x {x}: vx flipped {:?}", f.vel);
                assert!(!t.solid(f.pos.x, f.pos.y), "seed {seed} x {x}: solid {:?}", f.pos);
                assert!(f.pos.y >= prev.y - 3.0 - 2.5, "lifted too far: {:?}", f.pos);
            }
        }
        assert!(candidates >= 50, "only {candidates} candidates");
    }

    #[test]
    fn nan_position_is_rejected() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 1);
        let prev = V2::new(300.0, 100.0);
        let mut f = Fish { pos: V2::new(f64::NAN, 100.0), vel: V2::new(1.0, 1.0), species: Species::Tetra, school: 0, len: 22.5, facing: 1.0, phase: 0.0 };
        confine(&t, &mut f, prev);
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
}
