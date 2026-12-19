//! Coral spawning on the canvas: a sparse haze of pink and white eggs rising from the corals. Self-lit like the
//! plankton: never through `Env::pl`, so depth does not dim them.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::Env;
use crate::calendar::moon;
use crate::sim::State;

/// Share of an egg's alpha that reaches the canvas.
const EGG_ALPHA: f32 = 0.85;

pub(super) fn eggs(c: &mut Canvas, e: &Env, state: &State) {
    for w in &state.scene.events.spawns {
        for egg in moon::eggs(w, state.scene_seed, &state.scene.corals, &state.terrain, e.f.surface, state.local_step) {
            if !e.sees(egg.x, 2.0) {
                continue;
            }
            let cell = (e.f.u(egg.x).floor().clamp(-1.0e6, 1.0e6) as i32, ((egg.y - e.f.oy) / e.f.ky).floor().clamp(-1.0e6, 1.0e6) as i32);
            c.blend(cell.0, cell.1, hex(egg.colour), egg.alpha * EGG_ALPHA);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, LocalClock, Window, DAY};
    use crate::render::pixel::events::tests::{canvas, differing};
    use crate::render::pixel::plants::tests::{drawn, vp_of, with_env, world_of};
    use crate::render::pixel::PixelRenderer;
    use crate::render::{Framebuffer, Renderer};
    use crate::sim::Sim;
    use std::sync::Arc;

    fn with_spawns(state: &State, spawns: Vec<Window>, step: u64) -> State {
        let mut s = state.clone();
        let mut scene = (*s.scene).clone();
        scene.events.spawns = spawns;
        s.scene = Arc::new(scene);
        s.local_step = step;
        s
    }

    /// A docked seed whose scene has corals.
    fn reef(world: &crate::world::World) -> State {
        (1..30)
            .map(|seed| Sim::with_clock(world.clone(), seed, 900, LocalClock::none()).state)
            .find(|s| !s.scene.corals.is_empty())
            .expect("a scene with corals")
    }

    #[test]
    fn nothing_without_spawns() {
        let world = world_of("docked");
        let state = reef(&world);
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            with_env(&state, &vp, |c, e| {
                eggs(c, e, &with_spawns(&state, Vec::new(), 3000));
                assert!(drawn(c).is_empty(), "screen {i}: empty spawns drew something");
            });
        }
    }

    #[test]
    fn eggs_show_near_corals_at_night() {
        let world = world_of("docked");
        let state = reef(&world);
        let w = Window { start_step: 0, end_step: 5400 };
        let (plain, lit) = (with_spawns(&state, Vec::new(), 3000), with_spawns(&state, vec![w], 3000));
        let mut total = 0;
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let (mid, kx, ox) = with_env(&state, &vp, |_, e| {
                let seen: Vec<_> = state.scene.corals.iter().filter(|c| e.sees(c.x, 0.0)).map(|c| (c.x, c.bounds())).collect();
                (seen, e.f.kx, e.f.ox)
            });
            if mid.is_empty() {
                continue;
            }
            let d = differing(&canvas(&world, i, &plain, 22.0), &canvas(&world, i, &lit, 22.0));
            total += d.len();
            for (x, _) in d {
                let mx = ox + (f64::from(x) + 0.5) * kx;
                assert!(
                    mid.iter().any(|(cx, b)| mx >= cx - b.left - 10.0 && mx <= cx + b.right + 10.0),
                    "screen {i}: egg cell at {mx} mm is not above a coral"
                );
            }
        }
        assert!(total >= 20, "only {total} egg cells");
    }

    #[test]
    fn incremental_equals_full_while_spawning() {
        let world = world_of("docked");
        let clock = LocalClock::at(days_from_civil(2026, 11, 27) * DAY + 21 * 3600);
        let seed = (0..50)
            .find(|&s| !Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.spawns.is_empty())
            .expect("a seed that spawns");
        let mk = || Sim::with_clock(world.clone(), seed, 0, clock.clone());
        let w = mk().state.scene.events.spawns[0];
        let first = w.start_step + 60 * 30;
        let mut seen = false;
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = mk();
            for step in first..first + 120 {
                sim.advance_to(step);
                inc.draw(&sim.state, 22.0, &mut fb);
            }
            let mut fresh = PixelRenderer::default();
            fresh.prepare(&world, &vp);
            let mut fb2 = Framebuffer::new(vp.w, vp.h);
            fresh.draw(&sim.state, 22.0, &mut fb2);
            assert!(fb == fb2, "screen {i}: incremental != full");
            let bare = with_spawns(&sim.state, Vec::new(), sim.state.local_step);
            let mut plain = PixelRenderer::default();
            plain.prepare(&world, &vp);
            let mut fb3 = Framebuffer::new(vp.w, vp.h);
            plain.draw(&bare, 22.0, &mut fb3);
            seen |= fb2 != fb3;
        }
        assert!(seen, "no screen showed eggs");
    }
}
