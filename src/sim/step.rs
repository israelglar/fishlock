use super::scene::SPECIES;
use super::{Bubble, Fish, State, DT};
use crate::geom::V2;
use crate::world::World;

pub fn step(world: &World, s: &mut State) {
    step_fish(world, s);
    step_bubbles(world, s);
    s.local_step += 1;
}

fn avoid(world: &World, p: V2, len: f64) -> V2 {
    const MARGIN: f64 = 40.0;
    const K: f64 = 150.0;
    let push = |gap: f64| if gap < MARGIN { K * (1.0 - gap / MARGIN).min(2.0) } else { 0.0 };
    let mut a = V2::ZERO;
    a.x += push(p.x - world.x_min);
    a.x -= push(world.x_max - p.x);
    a.y += push(p.y - world.surface);
    a.y -= push(world.floor(p.x) - p.y);
    // Cliff walls to either side.
    for dx in [-1.5 * len, 1.5 * len] {
        if world.floor(p.x + dx) - p.y < MARGIN * 0.5 {
            a.x -= dx.signum() * K;
        }
    }
    a
}

/// Hard invariant: fish stay strictly inside the water.
fn confine(world: &World, f: &mut Fish, prev: V2) {
    const M: f64 = 2.0;
    if f.pos.x < world.x_min + M {
        f.pos.x = world.x_min + M;
        f.vel.x = f.vel.x.abs();
    }
    if f.pos.x > world.x_max - M {
        f.pos.x = world.x_max - M;
        f.vel.x = -f.vel.x.abs();
    }
    if f.pos.y < world.surface + M {
        f.pos.y = world.surface + M;
        f.vel.y = f.vel.y.abs();
    }
    if f.pos.y > world.floor(f.pos.x) - M {
        if world.floor(prev.x) > world.floor(f.pos.x) {
            // Stepping onto higher ground: bounce off the cliff instead of teleporting up.
            f.pos.x = prev.x;
            f.vel.x = -f.vel.x;
        }
        let fl = world.floor(f.pos.x) - M;
        if f.pos.y > fl {
            f.pos.y = fl;
            f.vel.y = -f.vel.y.abs();
        }
    }
}

fn step_fish(world: &World, s: &mut State) {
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
        if mates > 0.0 && fi.species == 0 {
            a = a + coh * (0.6 / mates) + (ali * (1.0 / mates) - fi.vel) * 0.8;
        }
        acc.push(a + avoid(world, fi.pos, fi.len));
    }
    for (f, a) in s.fish.iter_mut().zip(acc) {
        let wander = V2::new(s.rng.range(-20.0, 20.0), s.rng.range(-12.0, 12.0));
        let sp = &SPECIES[f.species as usize];
        let prev = f.pos;
        f.vel = f.vel + (a + wander) * DT;
        let v = f.vel.len();
        f.vel = if v > 1e-9 { f.vel * (v.clamp(sp.min_speed, sp.max_speed) / v) } else { V2::new(sp.min_speed, 0.0) };
        let max_vy = 0.6 * f.vel.len();
        f.vel.y = f.vel.y.clamp(-max_vy, max_vy);
        f.pos = f.pos + f.vel * DT;
        confine(world, f, prev);
    }
}

fn step_bubbles(world: &World, s: &mut State) {
    for i in 0..s.vents.len() {
        if s.rng.f64() < DT / 1.5 {
            let x = s.vents[i] + s.rng.range(-3.0, 3.0);
            let r = s.rng.range(1.0, 2.5);
            let phase = s.rng.range(0.0, std::f64::consts::TAU);
            s.bubbles.push(Bubble { pos: V2::new(x, world.floor(x) - 2.0), r, phase });
        }
    }
    let t = s.time();
    for b in &mut s.bubbles {
        b.pos.y -= 45.0 * DT;
        b.pos.x += (t * 3.0 + b.phase).sin() * 6.0 * DT;
    }
    s.bubbles.retain(|b| b.pos.y > world.surface + b.r && b.pos.y < world.floor(b.pos.x));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn no_upward_teleport_at_cliff() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let world = World::build(&m, &c);
        let prev = V2::new(739.0, 687.5);
        let vel = V2::new(55.0, 33.0);
        let mut f = Fish { pos: prev + vel * DT, vel, species: 0, school: 0, len: 18.0 };
        confine(&world, &mut f, prev);
        assert!(f.pos.y >= 687.0, "teleported up: {:?}", f.pos);
        assert!(f.pos.y < world.floor(f.pos.x), "in ground: {:?}", f.pos);
    }
}
