//! Calendar events on the canvas: the advent kelp's baubles and star (lit by depth by day, glowing
//! at night) and the crab's Santa hat. Positions come from the plant's stem at the 10 Hz plant
//! clock, so baubles sway with their kelp and change on the same ticks as the kelp itself.
use super::canvas::Canvas;
use super::light::{hex, mix};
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
/// A five-point pixel star round its centre cell: tip, shoulders, arms, body, two legs.
const STAR_CELLS: [(i32, i32); 14] = [(0, -2), (-1, -1), (0, -1), (1, -1), (-2, 0), (-1, 0), (0, 0), (1, 0), (2, 0), (-1, 1), (0, 1), (1, 1), (-1, 2), (1, 2)];
/// Night glow: halo radius (cells) and strength, full from `NIGHT_FULL` night amount.
const BAUBLE_HALO: (i32, f64) = (4, 0.45);
const STAR_HALO: (i32, f64) = (9, 0.7);
const NIGHT_FROM: f64 = 0.3;
const NIGHT_FULL: f64 = 0.5;

/// Top-left cell of each of the first `n` baubles (2x2 each) and its colour index.
pub(super) fn bauble_spots(e: &Env, p: &Plant, s: &Stem, n: u8) -> Vec<(i32, i32, usize)> {
    (0..usize::from(n).min(SLOTS))
        .map(|i| {
            let slot = (i * 7) % SLOTS;
            let fr = LOW + (HIGH - LOW) * (slot as f64 + 0.5) / SLOTS as f64;
            let cy = s.base - (fr * p.height / e.f.ky).round().clamp(0.0, 4000.0) as i32;
            let left = stem_left(e, p, s, cy);
            let x = if slot.is_multiple_of(2) { left + s.w + 1 } else { left - 2 };
            (x, cy, i % 3)
        })
        .collect()
}

/// Below this many stem rows the baubles would overlap each other: the tree is not dressed.
const MIN_ROWS: i32 = 34;

fn tree<'a>(e: &Env, state: &'a State) -> Option<(&'a Plant, crate::calendar::Advent)> {
    let a = state.scene.events.advent?;
    let p = state.plants.get(a.plant)?;
    e.sees(p.x, KELP_REACH).then_some((p, a))
}

/// How lit the baubles and star are: 0 by day, 1 deep in the night.
fn lit_amount(e: &Env) -> f64 {
    smoothstep(((f64::from(e.light.night) - NIGHT_FROM) / (NIGHT_FULL - NIGHT_FROM)).clamp(0.0, 1.0))
}

/// Every cell of the baubles and star: (x, y, colour). By night the same cells are drawn brighter.
pub(super) fn cells(e: &Env, p: &Plant, s: &Stem, a: crate::calendar::Advent) -> Vec<(i32, i32, u32)> {
    let mut out = Vec::new();
    if s.rows < MIN_ROWS {
        return out;
    }
    for (x, y, k) in bauble_spots(e, p, s, a.baubles) {
        let (light, base, dark) = BAUBLES[k];
        out.extend([(x, y, light), (x + 1, y, base), (x, y + 1, base), (x + 1, y + 1, dark)]);
    }
    if a.star {
        let (x, y) = star_cell(e, p, s);
        for (dx, dy) in STAR_CELLS {
            out.push((x + dx, y + dy, if dx == 0 && dy == 0 { STAR_CORE } else { STAR }));
        }
    }
    out
}

/// Baubles and star, drawn right after the kelp so fish and crab pass in front. Each cell is the
/// depth-lit colour by day and moves to its own unlit colour with the night, so they glow without
/// ever being drawn over a fish.
pub(super) fn advent(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, a)) = tree(e, state) else { return };
    let s = stem(e, p);
    let k = lit_amount(e);
    for (x, y, col) in cells(e, p, &s, a) {
        if x >= 0 && y >= 0 && x < c.w && y < c.h {
            let lit = e.light.lit(hex(col), e.f.t(e.f.row_y(y)), 0.0);
            c.put(x, y, mix(lit, hex(col), k));
        }
    }
}

fn star_cell(e: &Env, p: &Plant, s: &Stem) -> (i32, i32) {
    // Centre 3 rows above the tip, so the legs stand just over it.
    let top = s.base - s.rows - 3;
    (stem_left(e, p, s, top + 3) + s.w / 2, top)
}

/// At night: the halos only, drawn with the other glows, over everything like the coral's.
pub(super) fn advent_glows(c: &mut Canvas, e: &Env, state: &State) {
    let k = lit_amount(e);
    if k <= 0.0 {
        return;
    }
    let Some((p, a)) = tree(e, state) else { return };
    let s = stem(e, p);
    if s.rows < MIN_ROWS {
        return;
    }
    for (x, y, i) in bauble_spots(e, p, &s, a.baubles) {
        c.glow(x, y, BAUBLE_HALO.0, hex(BAUBLES[i].1), BAUBLE_HALO.1 * k);
    }
    if a.star {
        let (x, y) = star_cell(e, p, &s);
        c.glow(x, y, STAR_HALO.0, hex(STAR), STAR_HALO.1 * k);
    }
}

#[cfg(test)]
pub(in crate::render::pixel) mod tests {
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
    pub(in crate::render::pixel) fn canvas(world: &World, i: usize, state: &State, hour: f64) -> Canvas {
        let vp = vp_of(world, i);
        let mut r = PixelRenderer::default();
        r.prepare(world, &vp);
        r.draw(state, hour, &mut Framebuffer::new(vp.w, vp.h));
        r.prev.clone().expect("canvas")
    }

    pub(in crate::render::pixel) fn differing(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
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
                        assert!(x == left + s.w + 1 || x == left - 2, "seed {seed}: bauble {n} at x {x}, stem at {left}");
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
        scene.events = Events { moon: scene.events.moon, ..Events::default() };
        bare.scene = std::sync::Arc::new(scene);
        let tree_x = sim.state.plants[tree].x;
        let mut on_tree_screen = 0;
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let (root, crab_at, reach) = with_env(&sim.state, &vp, |_, e| {
                let crab = sim.state.crab.as_ref().map(|c| e.col_round(c.x));
                (e.col_round(tree_x), crab.map(|cx| (cx, e.ground_row(cx))), (KELP_REACH / e.f.kx).ceil() as i32 + 8)
            });
            for hour in [12.0, 22.0] {
                let diff = differing(&canvas(&world, i, &sim.state, hour), &canvas(&world, i, &bare, hour));
                for &(x, y) in &diff {
                    let near_tree = (x - root).abs() <= reach;
                    let near_crab = crab_at.is_some_and(|(cx, g)| (x - cx).abs() <= 12 && (y - g).abs() <= 12);
                    assert!(near_tree || near_crab, "screen {i} hour {hour}: cell ({x},{y}) differs, tree col {root}, crab {crab_at:?}");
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

    /// The scene of `state` with the calendar events taken out.
    fn without_events(state: &State) -> State {
        let mut bare = state.clone();
        let mut scene = (*bare.scene).clone();
        scene.events = Events { moon: scene.events.moon, ..Events::default() };
        bare.scene = std::sync::Arc::new(scene);
        bare
    }

    /// The screen of `docked` that shows the tree of Christmas Eve, seed `seed`.
    fn tree_screen(world: &World, state: &State) -> Option<usize> {
        let x = state.plants[state.scene.events.advent?.plant].x;
        (0..world.screens.len()).find(|&i| with_env(state, &vp_of(world, i), |_, e| e.sees(x, KELP_REACH)))
    }

    #[test]
    fn the_night_glow_adds_halos_and_by_day_only_the_tree_cells_and_the_hat_differ() {
        let world = world_of("docked");
        let state = christmas_eve(&world, 3).state;
        let bare = without_events(&state);
        let i = tree_screen(&world, &state).expect("tree on a screen");
        let vp = vp_of(&world, i);
        let day = differing(&canvas(&world, i, &state, 12.0), &canvas(&world, i, &bare, 12.0));
        let night = differing(&canvas(&world, i, &state, 22.0), &canvas(&world, i, &bare, 22.0));
        assert!(night.len() > day.len() + 50, "day {} night {}", day.len(), night.len());
        let a = state.scene.events.advent.expect("advent");
        let (mine, crab_at) = with_env(&state, &vp, |_, e| {
            let p = &state.plants[a.plant];
            let own: Vec<(i32, i32)> = cells(e, p, &stem(e, p), a).into_iter().map(|(x, y, _)| (x, y)).collect();
            let crab = state.crab.as_ref().map(|c| e.col_round(c.x)).map(|cx| (cx, e.ground_row(cx)));
            (own, crab)
        });
        for (x, y) in day {
            let near_crab = crab_at.is_some_and(|(cx, g)| (x - cx).abs() <= 4 && (y - g).abs() <= 12);
            assert!(mine.contains(&(x, y)) || near_crab, "day cell ({x},{y}) is neither a bauble or star cell nor the hat");
        }
    }

    /// A fish swimming over a bauble at night is drawn over it: the glow only adds a halo.
    #[test]
    fn a_fish_passes_in_front_of_a_glowing_bauble() {
        use crate::geom::V2;
        use crate::sim::{Fish, Species};
        let world = world_of("docked");
        let mut state = christmas_eve(&world, 3).state;
        let i = tree_screen(&world, &state).expect("tree on a screen");
        let vp = vp_of(&world, i);
        let a = state.scene.events.advent.expect("advent");
        let (bx, by, pos) = with_env(&state, &vp, |_, e| {
            let p = &state.plants[a.plant];
            let (x, y, _) = bauble_spots(e, p, &stem(e, p), a.baubles)[0];
            (x, y, V2::new(e.f.col_x(x), e.f.row_y(y)))
        });
        state.fish.clear();
        state.crab = None;
        state.fish.push(Fish::new(Species::Parrot, pos, V2::new(1.0, 0.0)));
        let bare = without_events(&state);
        let (with, plain) = (canvas(&world, i, &state, 22.0), canvas(&world, i, &bare, 22.0));
        let mut fish_cells = 0;
        for (x, y) in [(bx, by), (bx + 1, by), (bx, by + 1), (bx + 1, by + 1)] {
            let mut none = bare.clone();
            none.fish.clear();
            let empty = canvas(&world, i, &none, 22.0);
            if plain.get(x, y) != empty.get(x, y) {
                fish_cells += 1;
                // The halo lies over the fish like any glow, but the bauble itself must not.
                let mut alone = state.clone();
                alone.fish.clear();
                let bauble = canvas(&world, i, &alone, 22.0).get(x, y);
                assert_ne!(with.get(x, y), bauble, "bauble cell ({x},{y}) shows through the fish");
                let chan = |v: u32, sh: u32| i32::from((v >> sh) as u8);
                for sh in [0, 8, 16] {
                    let d = (chan(with.get(x, y), sh) - chan(plain.get(x, y), sh)).abs();
                    assert!(d < 70, "bauble cell ({x},{y}): channel at {sh} moved {d} from the fish plus its halo");
                }
            }
        }
        assert!(fish_cells >= 1, "the fish did not cover the bauble");
    }
}
