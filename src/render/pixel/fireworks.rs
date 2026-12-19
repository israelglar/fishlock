//! New Year fireworks on the canvas: a rocket rising from its vent, a white flash, then the
//! sparks. Self-lit like the plankton at night: never through `Env::pl`, so depth does not dim them.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::Env;
use crate::calendar::fireworks::{Burst, RISE};
use crate::rng::mix;
use crate::sim::{State, DT};

/// A spark's tail: its position this many seconds earlier, at this share of its alpha.
const TAIL_SECS: f64 = 0.2;
const TAIL_ALPHA: f32 = 0.4;
const HEAD: u32 = 0xfffbe0;
const TRAIL: u32 = 0xffd84a;
const TRAIL_ALPHA: [f32; 3] = [0.6, 0.35, 0.15];
const FLASH: (f64, i32, f64) = (0.15, 4, 0.8);
/// After this many seconds of sparks they twinkle (skip about a third of the frames).
const TWINKLE_AFTER: f64 = 3.0;

pub(super) fn fireworks(c: &mut Canvas, e: &Env, state: &State) {
    // Sorted by start: nothing after the first future start can be in flight.
    for b in &state.scene.events.bursts {
        if b.start_step > state.local_step {
            break;
        }
        if state.local_step >= b.start_step + Burst::steps() || !e.sees(b.x, b.radius + 4.0) {
            continue;
        }
        draw(c, e, b, state.local_step);
    }
}

fn draw(c: &mut Canvas, e: &Env, b: &Burst, step: u64) {
    let t = (step - b.start_step) as f64 * DT;
    let cell = |x: f64, y: f64| ((e.f.u(x)).floor() as i32, ((y - e.f.oy) / e.f.ky).floor() as i32);
    if let Some((x, y)) = b.head(t) {
        let (cx, cy) = cell(x, y);
        c.blend(cx, cy, hex(HEAD), 1.0);
        for (k, &a) in TRAIL_ALPHA.iter().enumerate() {
            let ty = cy + 1 + k as i32;
            if ty < e.ground_row(cx) {
                c.blend(cx, ty, hex(TRAIL), a);
            }
        }
        return;
    }
    let s = t - RISE;
    if s < FLASH.0 {
        let (cx, cy) = cell(b.x, b.top);
        c.glow(cx, cy, FLASH.1, hex(0xffffff), FLASH.2);
    }
    // Each spark drags a dim tail: where it was TAIL_SECS ago, so the burst reads as streaks.
    let tail = b.sparks((t - TAIL_SECS).max(RISE));
    for (i, sp) in b.sparks(t).iter().enumerate() {
        if s > TWINKLE_AFTER && mix(b.seed ^ i as u64, step / 3) % 3 == 0 {
            continue;
        }
        let (cx, cy) = cell(sp.x, sp.y);
        if let Some(old) = tail.get(i) {
            let (tx, ty) = cell(old.x, old.y);
            if (tx, ty) != (cx, cy) {
                c.blend(tx, ty, hex(sp.colour), sp.alpha * TAIL_ALPHA);
            }
        }
        c.blend(cx, cy, hex(sp.colour), sp.alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, Burst, LocalClock, DAY};
    use crate::render::pixel::events::tests::{canvas, differing};
    use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
    use crate::render::pixel::PixelRenderer;
    use crate::render::{Framebuffer, Renderer};
    use crate::sim::Sim;

    fn with_bursts(state: &State, bursts: Vec<Burst>, step: u64) -> State {
        let mut s = state.clone();
        let mut scene = (*s.scene).clone();
        scene.events.bursts = bursts;
        s.scene = std::sync::Arc::new(scene);
        s.local_step = step;
        s
    }

    /// A burst from the first vent that has a screen showing its whole climb, and that screen.
    fn burst_on_screen(world: &crate::world::World, state: &State) -> (usize, Burst) {
        for &x in &state.scene.vents {
            let y0 = state.terrain.ground(x) - 1.0;
            let top = y0 - 100.0;
            let shown = world.screens.iter().position(|s| {
                let v = s.visible;
                !s.mirror && x - 40.0 > v.x && x + 40.0 < v.x + v.w && top - 40.0 > v.y && y0 < v.y + v.h
            });
            if let Some(i) = shown {
                return (i, Burst { start_step: 100, x, y0, top, radius: 24.0, seed: 77 });
            }
        }
        panic!("no vent with a screen");
    }

    #[test]
    fn nothing_without_bursts() {
        let world = world_of("docked");
        let sim = Sim::with_clock(world.clone(), 1, 900, LocalClock::none());
        let b = canvas(&world, 1, &with_bursts(&sim.state, Vec::new(), 950), 12.0);
        let mut plain = sim.state.clone();
        plain.local_step = 950;
        assert_eq!(differing(&canvas(&world, 1, &plain, 12.0), &b), Vec::new());
    }

    #[test]
    fn a_rocket_then_sparks() {
        let world = world_of("docked");
        let sim = Sim::with_clock(world.clone(), 1, 900, LocalClock::none());
        let (i, b) = burst_on_screen(&world, &sim.state);
        let vp = vp_of(&world, i);
        let at = |t: f64| {
            let step = b.start_step + (t * 30.0).round() as u64;
            let plain = canvas(&world, i, &with_bursts(&sim.state, Vec::new(), step), 12.0);
            let lit = canvas(&world, i, &with_bursts(&sim.state, vec![b], step), 12.0);
            (differing(&plain, &lit), with_env(&sim.state, &vp, |_, e| (e.f.kx, e.f.ky, e.f.ox, e.f.oy)))
        };
        let (d, (kx, _, ox, _)) = at(0.6);
        let col = ((b.x - ox) / kx).floor() as i32;
        assert!(!d.is_empty() && d.len() <= 4, "rocket cells: {}", d.len());
        assert!(d.iter().all(|&(x, _)| (x - col).abs() <= 1));
        let (d, (kx, ky, ox, oy)) = at(2.0);
        assert!(d.len() >= b.spark_count() / 2, "sparks drawn: {}", d.len());
        for (x, y) in d {
            let (mx, my) = (ox + (f64::from(x) + 0.5) * kx, oy + (f64::from(y) + 0.5) * ky);
            let reach = b.radius + 2.0 * kx.max(ky) + 2.0;
            assert!((mx - b.x).hypot(my - b.top) <= reach, "cell ({x},{y}) is off the burst");
        }
        assert_eq!(at(6.1).0, Vec::new());
    }

    #[test]
    fn incremental_equals_full_at_midnight() {
        let world = world_of("docked");
        let clock = LocalClock::at(days_from_civil(2027, 1, 1) * DAY + 2 * 60);
        let first = 900u64;
        let mk = || Sim::with_clock(world.clone(), 3, first, clock.clone());
        let sim0 = mk();
        assert!(!sim0.state.scene.events.bursts.is_empty());
        // Frames from 00:02:00 on; the first 200 reach past the rise into the spread.
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = mk();
            for step in first..first + 200 {
                sim.advance_to(step);
                inc.draw(&sim.state, 0.03, &mut fb);
            }
            let mut fresh = PixelRenderer::default();
            fresh.prepare(&world, &vp);
            let mut fb2 = Framebuffer::new(vp.w, vp.h);
            fresh.draw(&sim.state, 0.03, &mut fb2);
            assert!(fb == fb2, "screen {i}: incremental != full");
        }
    }
}
