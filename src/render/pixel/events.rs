//! Calendar events on the canvas: the advent kelp's baubles and star (lit by depth by day, glowing
//! at night) and the crab's Santa hat. Positions come from the plant's stem at the 10 Hz plant
//! clock, so baubles sway with their kelp and change on the same ticks as the kelp itself.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::{stem, stem_left, Env, Stem, KELP_REACH};
use crate::noise::smoothstep;
use crate::sim::{Plant, State};

/// Fixed slots up the stem, as a share of its height: 24, from 25% to 95%. Day n fills slot
/// `(n * 7) % 24`, so the tree fills evenly instead of from the bottom up.
const SLOTS: usize = 24;
const LOW: f64 = 0.25;
const HIGH: f64 = 0.95;
/// Bauble colours: (light, base, dark). Red, gold, silver in turn.
const BAUBLES: [(u32, u32, u32); 3] = [(0xff7a7a, 0xc8283a, 0x7a1020), (0xfff0a0, 0xe8b030, 0x8a6010), (0xffffff, 0xc8d0dc, 0x707a8a)];
const STAR: u32 = 0xffe066;
const STAR_CORE: u32 = 0xfffbe0;
/// Night glow: halo radius (cells) and strength, full from `NIGHT_FULL` night amount.
const BAUBLE_HALO: (i32, f64) = (4, 0.45);
const STAR_HALO: (i32, f64) = (7, 0.6);
const NIGHT_FROM: f64 = 0.3;
const NIGHT_FULL: f64 = 0.5;

/// Top-left cell of each of the first `n` baubles (2x2 each) and its colour index.
pub(super) fn bauble_spots(e: &Env, p: &Plant, s: &Stem, n: u8) -> Vec<(i32, i32, usize)> {
    (0..usize::from(n).min(SLOTS))
        .map(|i| {
            let slot = (i * 7) % SLOTS;
            let fr = LOW + (HIGH - LOW) * (slot as f64 + 0.5) / SLOTS as f64;
            let cy = s.base - (fr * p.height / e.f.ky).round() as i32;
            let left = stem_left(e, p, s, cy);
            let x = if slot.is_multiple_of(2) { left + s.w + 1 } else { left - 2 };
            (x, cy, i % 3)
        })
        .collect()
}

fn tree<'a>(e: &Env, state: &'a State) -> Option<(&'a Plant, crate::calendar::Advent)> {
    let a = state.scene.events.advent?;
    let p = state.plants.get(a.plant)?;
    e.sees(p.x, KELP_REACH).then_some((p, a))
}

/// Baubles and star, drawn right after the kelp so fish and crab pass in front.
pub(super) fn advent(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, a)) = tree(e, state) else { return };
    let s = stem(e, p);
    for (x, y, k) in bauble_spots(e, p, &s, a.baubles) {
        let (light, base, dark) = BAUBLES[k];
        let (xf, yf) = (f64::from(x), f64::from(y));
        e.pl_hex(c, xf, yf, light);
        e.pl_hex(c, xf + 1.0, yf, base);
        e.pl_hex(c, xf, yf + 1.0, base);
        e.pl_hex(c, xf + 1.0, yf + 1.0, dark);
    }
    if a.star {
        let (x, y) = star_cell(e, p, &s);
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            e.pl_hex(c, f64::from(x + dx), f64::from(y + dy), if dx == 0 && dy == 0 { STAR_CORE } else { STAR });
        }
    }
}

fn star_cell(e: &Env, p: &Plant, s: &Stem) -> (i32, i32) {
    let top = s.base - s.rows - 2;
    (stem_left(e, p, s, top + 2) + s.w / 2, top)
}

/// At night: halos and unlit (bright) baubles and star, drawn with the other glows, last.
pub(super) fn advent_glows(c: &mut Canvas, e: &Env, state: &State) {
    let k = smoothstep(((f64::from(e.light.night) - NIGHT_FROM) / (NIGHT_FULL - NIGHT_FROM)).clamp(0.0, 1.0));
    if k <= 0.0 {
        return;
    }
    let Some((p, a)) = tree(e, state) else { return };
    let s = stem(e, p);
    // The cells brighten with the halo (blend by k), so nothing pops on at dusk.
    let a32 = k as f32;
    for (x, y, i) in bauble_spots(e, p, &s, a.baubles) {
        let (light, base, _) = BAUBLES[i];
        c.glow(x, y, BAUBLE_HALO.0, hex(base), BAUBLE_HALO.1 * k);
        c.blend(x, y, hex(light), a32);
        c.blend(x + 1, y, hex(base), a32);
        c.blend(x, y + 1, hex(base), a32);
    }
    if a.star {
        let (x, y) = star_cell(e, p, &s);
        c.glow(x, y, STAR_HALO.0, hex(STAR), STAR_HALO.1 * k);
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            c.blend(x + dx, y + dy, hex(if dx == 0 && dy == 0 { STAR_CORE } else { STAR }), a32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, Events, LocalClock, DAY};
    use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
    use crate::render::pixel::PixelRenderer;
    use crate::render::{Framebuffer, Renderer};
    use crate::sim::Sim;
    use crate::world::World;

    fn at(m: u32, d: u32, hour: i64) -> LocalClock {
        LocalClock::at(days_from_civil(2026, m, d) * DAY + hour * 3600)
    }

    /// What `draw` leaves on the canvas of screen `i` of `world` (before upscaling).
    fn canvas(world: &World, i: usize, state: &State, hour: f64) -> Canvas {
        let vp = vp_of(world, i);
        let mut r = PixelRenderer::default();
        r.prepare(world, &vp);
        r.draw(state, hour, &mut Framebuffer::new(vp.w, vp.h));
        r.prev.clone().expect("canvas")
    }

    fn differing(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
        (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))).filter(|&(x, y)| a.get(x, y) != b.get(x, y)).collect()
    }

    fn christmas_eve(world: &World, seed: u64) -> Sim {
        Sim::with_clock(world.clone(), seed, 900, at(12, 24, 22))
    }

    #[test]
    fn bauble_spots_are_distinct_and_hang_on_the_stem() {
        let world = world_of("docked");
        let mut checked = 0;
        for seed in 1..10 {
            let state = christmas_eve(&world, seed).state;
            let a = state.scene.events.advent.expect("advent on Dec 24");
            let p = &state.plants[a.plant];
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                with_env(&state, &vp, |_, e| {
                    if !e.sees(p.x, KELP_REACH) {
                        return;
                    }
                    let s = stem(e, p);
                    let spots = bauble_spots(e, p, &s, a.baubles);
                    assert_eq!(spots.len(), usize::from(a.baubles));
                    for (n, &(x, y, _)) in spots.iter().enumerate() {
                        assert!(spots[..n].iter().all(|&(x2, y2, _)| (x2, y2) != (x, y)), "seed {seed}: bauble {n} repeats a spot");
                        let left = stem_left(e, p, &s, y);
                        assert!(x >= left - 3 && x <= left + s.w + 3, "seed {seed}: bauble {n} at x {x}, stem at {left}");
                    }
                    checked += 1;
                });
            }
        }
        assert!(checked >= 5, "trees checked: {checked}");
    }

    #[test]
    fn nothing_changes_without_events() {
        let world = world_of("docked");
        let plain = Sim::new(world.clone(), 3, 900).state;
        let june = Sim::with_clock(world.clone(), 3, 900, at(6, 15, 12)).state;
        assert!(june.scene.events.is_empty());
        for i in 0..world.screens.len() {
            for hour in [12.0, 22.0] {
                assert!(differing(&canvas(&world, i, &plain, hour), &canvas(&world, i, &june, hour)).is_empty(), "screen {i} hour {hour}");
            }
        }
    }

    #[test]
    fn advent_draws_only_near_the_tree_and_the_crab() {
        let world = world_of("docked");
        let sim = christmas_eve(&world, 3);
        let mut bare = sim.state.clone();
        let mut scene = (*bare.scene).clone();
        let tree = scene.events.advent.expect("advent").plant;
        scene.events = Events::default();
        bare.scene = std::sync::Arc::new(scene);
        let tree_x = sim.state.plants[tree].x;
        let mut on_tree_screen = 0;
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let (root, crab_col, reach) = with_env(&sim.state, &vp, |_, e| {
                (e.col_round(tree_x), sim.state.crab.as_ref().map(|c| e.col_round(c.x)), (KELP_REACH / e.f.kx).ceil() as i32 + 8)
            });
            for hour in [12.0, 22.0] {
                let diff = differing(&canvas(&world, i, &sim.state, hour), &canvas(&world, i, &bare, hour));
                for &(x, y) in &diff {
                    let near_tree = (x - root).abs() <= reach;
                    let near_crab = crab_col.is_some_and(|cx| (x - cx).abs() <= 12);
                    assert!(near_tree || near_crab, "screen {i} hour {hour}: cell ({x},{y}) differs, tree col {root}, crab {crab_col:?}");
                }
                if with_env(&sim.state, &vp, |_, e| e.sees(tree_x, KELP_REACH)) {
                    assert!(diff.len() >= 24 * 4, "screen {i} hour {hour}: only {} cells differ", diff.len());
                    on_tree_screen += 1;
                }
            }
        }
        assert!(on_tree_screen >= 2);
    }

    #[test]
    fn incremental_equals_full_with_events() {
        let world = world_of("docked");
        let sim0 = christmas_eve(&world, 3);
        let tree_x = sim0.state.plants[sim0.state.scene.events.advent.expect("advent").plant].x;
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            if !with_env(&sim0.state, &vp, |_, e| e.sees(tree_x, KELP_REACH)) {
                continue;
            }
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = christmas_eve(&world, 3);
            for step in 900..960u64 {
                sim.advance_to(step);
                inc.draw(&sim.state, 22.0, &mut fb);
            }
            let mut fresh = PixelRenderer::default();
            fresh.prepare(&world, &vp);
            let mut fb2 = Framebuffer::new(vp.w, vp.h);
            fresh.draw(&sim.state, 22.0, &mut fb2);
            assert!(fb == fb2, "screen {i}: incremental != full");
        }
    }
}
