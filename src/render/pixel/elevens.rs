//! 11:11 on the set pieces: a warm glow in the temple's doorway, one lit porthole in the wreck, the chest's lid a
//! crack open with gold light in it, and moss that twinkles on the arch. Cells go in early (`details`, so a fish in
//! front of the doorway still hides it), halos and glints late (`halos`, with the other glows).
use super::canvas::Canvas;
use super::glow::glint_at;
use super::light::{hex, Rgb};
use super::plants::Env;
use super::visitors::has_lid;
use super::props::{arch, chest, place, temple, wreck, anchor};
use crate::rng::mix;
use crate::sim::{Piece, PieceKind, State};
use std::collections::BTreeSet;
use std::sync::Mutex;

/// The doorway's light: a warm halo pooled on the temple floor (the canvas's dithered glow, like
/// every other light in the tank): its height above the doorway's floor row, radius in cells, strength.
const DOOR: u32 = 0xffcf7a;
const DOOR_GLOW: (i32, i32, f64) = (6, 30, 0.7);
/// Share of the doorway's strength left in full daylight.
const DOOR_DAY: f64 = 0.3;
/// The lit porthole's glass, its halo radius and strength.
const PORTHOLE: u32 = 0xffd66b;
const PORTHOLE_HALO: (i32, u32, f64) = (5, 0xffc861, 0.5);
/// Light in the chest's crack, how many rows the lid is raised, and the glint's cycle: on for `GLINT_ON` of `GLINT_EVERY` steps.
pub(super) const CRACK: u32 = 0xffe9a0;
pub(super) const CRACK_A: f32 = 0.8;
const LID_OPEN: i32 = 2;
const GLINT_EVERY: u64 = 30;
const GLINT_ON: u64 = 12;
/// Moss sparkles: this many cells re-picked every `SPARKLE_STEPS` steps, each a bright cell with a
/// faint plus round it (a lone cell reads as plankton).
const SPARKLE: u32 = 0xf6ffe0;
const SPARKLE_ARM: f32 = 0.35;
const SPARKLES: u64 = 5;
const SPARKLE_STEPS: u64 = 24;

/// Is the minute on, and which pieces does this screen see? Not the chest a diver holds open. Computing anything per piece only when it is.
fn pieces<'a>(e: &'a Env, state: &'a State) -> impl Iterator<Item = &'a Piece> {
    let on = state.scene.events.elevens.iter().any(|w| w.contains(state.local_step));
    let seen = move |(i, p): &(usize, &Piece)| on && e.sees(p.x, p.footprint().0 / 2.0 + 10.0) && !has_lid(state, *i);
    state.scene.pieces.iter().enumerate().filter(seen).map(|(_, p)| p)
}

/// The wreck's lit porthole: the one of `seed % 4`, else the next ones in order that have cells.
fn porthole(seed: u64) -> Vec<(i32, i32)> {
    let all = wreck::glass();
    let first = (seed % 4) as usize;
    (0..4).map(|k| (first + k) % 4).map(|i| all[i].clone()).find(|v| !v.is_empty()).unwrap_or_default()
}

/// The arch's moss cells, kept for the last seed asked: rebuilding the arch's mask every frame of
/// the minute is wasted work, and a saver shows at most a couple of arches.
fn moss_of(seed: u64) -> Vec<(i32, i32)> {
    static LAST: Mutex<Option<(u64, Vec<(i32, i32)>)>> = Mutex::new(None);
    let Ok(mut last) = LAST.lock() else { return arch::moss(seed) };
    match last.as_ref() {
        Some((s, v)) if *s == seed => v.clone(),
        _ => {
            let v = arch::moss(seed);
            *last = Some((seed, v.clone()));
            v
        }
    }
}

/// The chest's crack in canvas cells: the closed lid's cells that the lid raised by `open` rows leaves open, left to
/// right. Empty when the lid is shut.
pub(super) fn crack(ax: i32, ay: i32, flip: bool, open: i32) -> Vec<(i32, i32)> {
    let mut raised = BTreeSet::new();
    chest::lid(open, &mut |x, y, _| {
        raised.insert((x, y));
    });
    let mut out = Vec::new();
    chest::lid(0, &mut |x, y, _| {
        if !raised.contains(&(x, y)) {
            out.push(place(ax, ay, flip, (x, y)));
        }
    });
    out.sort();
    out
}

/// The chest's lid raised by `open` rows, lit like the pen (the cell's own depth, no extra haze), with `light`'s colour
/// blended into the crack it leaves: 11:11's warm light, the diver's, or a hidden resident's dark. Shared, so all draw one lid.
pub(super) fn chest_lid(c: &mut Canvas, e: &Env, p: &Piece, open: i32, light: (Rgb, f32)) {
    raised_lid(c, e, p, open);
    let (ax, ay) = anchor(e.f, e.terrain, p);
    for (cx, cy) in crack(ax, ay, p.flip, open) {
        c.blend(cx, cy, light.0, light.1);
    }
}

/// `chest_lid` for a lid held wide open: only the crack over the chest's body is lit. Under the end that sticks out past
/// its side a slab of light would hang beside the chest. The backdrop has the closed lid painted there, so what lies
/// beyond the lid's end is mirrored over it: flat water would show as a patch against the ridges.
pub(super) fn chest_lid_wide(c: &mut Canvas, e: &Env, p: &Piece, open: i32, light: (Rgb, f32)) {
    raised_lid(c, e, p, open);
    let (ax, ay) = anchor(e.f, e.terrain, p);
    for (cx, cy) in crack(ax, ay, p.flip, open) {
        // `place` is its own inverse in x once the anchor is taken off.
        let x = if p.flip { ax - 1 - cx } else { cx - ax };
        if chest::BODY.contains(&x) {
            c.blend(cx, cy, light.0, light.1);
        } else {
            c.put(cx, cy, e.light.water(e.f.t(e.f.row_y(cy))));
            c.copy_cell(place(ax, ay, p.flip, (2 * chest::LID_END - 1 - x, cy - ay)), (cx, cy));
        }
    }
}

/// The lid itself, raised by `open` rows.
fn raised_lid(c: &mut Canvas, e: &Env, p: &Piece, open: i32) {
    let (ax, ay) = anchor(e.f, e.terrain, p);
    chest::lid(open, &mut |x, y, col| {
        let (cx, cy) = place(ax, ay, p.flip, (x, y));
        c.put(cx, cy, e.light.lit(hex(col), e.f.t(e.f.row_y(cy)), 0.0));
    });
}

/// The cells, drawn right after the far fish.
pub(super) fn details(c: &mut Canvas, e: &Env, state: &State) {
    for p in pieces(e, state) {
        let (ax, ay) = anchor(e.f, e.terrain, p);
        match p.kind {
            PieceKind::Temple => {
                // By day the same warm light turns the water muddy: weaker, full from dusk on.
                let day = DOOR_DAY + (1.0 - DOOR_DAY) * f64::from(e.light.night.clamp(0.0, 1.0));
                let cells = temple::doorway();
                let (Some(x0), Some(x1), Some(floor)) =
                    (cells.iter().map(|c| c.0).min(), cells.iter().map(|c| c.0).max(), cells.iter().map(|c| c.1).max())
                else {
                    continue;
                };
                let (cx, cy) = place(ax, ay, p.flip, ((x0 + x1) / 2, floor - DOOR_GLOW.0));
                c.glow(cx, cy, DOOR_GLOW.1, hex(DOOR), DOOR_GLOW.2 * day);
            }
            PieceKind::Wreck => {
                for cell in porthole(p.seed) {
                    let (cx, cy) = place(ax, ay, p.flip, cell);
                    c.put(cx, cy, hex(PORTHOLE));
                }
            }
            PieceKind::Chest => chest_lid(c, e, p, LID_OPEN, (hex(CRACK), CRACK_A)),
            PieceKind::Arch => {
                let moss = moss_of(p.seed);
                if moss.is_empty() {
                    continue;
                }
                let n = state.local_step / SPARKLE_STEPS;
                for j in 0..SPARKLES {
                    let (x, y) = moss[(mix(p.seed, n * 8 + j) % moss.len() as u64) as usize];
                    let (cx, cy) = place(ax, ay, p.flip, (x, y));
                    // Sand covers some of the foot's moss.
                    if cy < e.ground_row(cx) {
                        c.put(cx, cy, hex(SPARKLE));
                        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                            c.blend(cx + dx, cy + dy, hex(SPARKLE), SPARKLE_ARM);
                        }
                    }
                }
            }
        }
    }
}

/// The halos and the glint, drawn with the other glows.
pub(super) fn halos(c: &mut Canvas, e: &Env, state: &State) {
    for p in pieces(e, state) {
        let (ax, ay) = anchor(e.f, e.terrain, p);
        match p.kind {
            PieceKind::Wreck => {
                let cells: Vec<(i32, i32)> = porthole(p.seed).into_iter().map(|cell| place(ax, ay, p.flip, cell)).collect();
                if cells.is_empty() {
                    continue;
                }
                let n = cells.len() as i32;
                let (sx, sy) = cells.iter().fold((0, 0), |a, &(x, y)| (a.0 + x, a.1 + y));
                c.glow(sx.div_euclid(n), sy.div_euclid(n), PORTHOLE_HALO.0, hex(PORTHOLE_HALO.1), PORTHOLE_HALO.2);
            }
            PieceKind::Chest if state.local_step % GLINT_EVERY < GLINT_ON => {
                let cells = crack(ax, ay, p.flip, LID_OPEN);
                if let Some(&(x, y)) = cells.get(cells.len() / 2) {
                    glint_at(c, x, y);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, LocalClock, Window, DAY};
    use crate::geom::V2;
    use crate::render::pixel::events::tests::{canvas, differing};
    use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
    use crate::render::pixel::PixelRenderer;
    use crate::render::{Framebuffer, Renderer};
    use crate::sim::{Fish, Sim, Species, SEGMENT_STEPS};
    use std::sync::Arc;

    const HOUR: f64 = 23.0;

    /// Every raised row of the lid leaves one closed-lid cell per column (22 columns) open; shut, there is no crack.
    #[test]
    fn the_crack_is_one_row_of_the_closed_lid_per_raised_row() {
        let n = |open| crack(0, 0, false, open).len();
        assert_eq!((n(0), n(1), n(2)), (0, 22, 44));
        assert_eq!(crack(10, 50, true, 1).len(), 22);
    }

    /// Of the diver's crack only the cells over the chest's body are lit, and nothing of the closed lid is left beside it.
    #[test]
    fn a_wide_open_lid_lights_no_cell_beside_the_chest() {
        let world = world_of("docked");
        let (state, i) = (0..30)
            .find_map(|seed| {
                let s = plain(&world, seed);
                let p = s.scene.pieces.iter().find(|p| p.kind == PieceKind::Chest)?;
                let i = (0..world.screens.len()).find(|&i| with_env(&s, &vp_of(&world, i), |c, e| e.sees(p.x, 0.0) && (0..c.h).contains(&anchor(e.f, e.terrain, p).1)))?;
                Some((s, i))
            })
            .expect("a chest on a screen");
        let (water, closed, light) = (hex(0x102030), hex(0x00ff00), hex(0xff0000));
        for (flip, open) in [false, true].into_iter().flat_map(|f| (1..=4).map(move |o| (f, o))) {
            with_env(&state, &vp_of(&world, i), |c, e| {
                let mut p = state.scene.pieces.iter().find(|p| p.kind == PieceKind::Chest).expect("chest").clone();
                p.flip = flip;
                let (ax, ay) = anchor(e.f, e.terrain, &p);
                let (w, h) = (c.w, c.h);
                for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                    c.put(x, y, water);
                }
                chest::lid(0, &mut |x, y, _| {
                    let (x, y) = place(ax, ay, flip, (x, y));
                    c.put(x, y, closed);
                });
                chest_lid_wide(c, e, &p, open, (light, 1.0));
                let body: Vec<i32> = (0..22).map(|k| place(ax, ay, flip, (k - 8, 0)).0).collect();
                let (mut lit, mut beside) = (0, 0);
                for (x, y) in crack(ax, ay, flip, open) {
                    let over = body.contains(&x);
                    assert_eq!(c.get(x, y), if over { 0xff0000 } else { 0x102030 }, "flip {flip} open {open} cell ({x},{y})");
                    *(if over { &mut lit } else { &mut beside }) += 1;
                }
                assert_eq!((lit, beside), (17 * open, 5 * open), "flip {flip} open {open}");
            });
        }
    }

    fn with_elevens(state: &State, elevens: Vec<Window>, step: u64) -> State {
        let mut s = state.clone();
        let mut scene = (*s.scene).clone();
        scene.events.elevens = elevens;
        s.scene = Arc::new(scene);
        s.local_step = step;
        s
    }

    fn whole() -> Vec<Window> {
        vec![Window { start_step: 0, end_step: SEGMENT_STEPS }]
    }

    fn plain(world: &crate::world::World, seed: u64) -> State {
        Sim::with_clock(world.clone(), seed, 900, LocalClock::none()).state
    }

    #[test]
    fn nothing_outside_the_minute() {
        let world = world_of("docked");
        for seed in 0..6 {
            let state = plain(&world, seed);
            let off = with_elevens(&state, Vec::new(), 900);
            let late = with_elevens(&state, vec![Window { start_step: 0, end_step: 1 }], 900);
            for i in 0..world.screens.len() {
                assert!(differing(&canvas(&world, i, &off, HOUR), &canvas(&world, i, &late, HOUR)).is_empty(), "seed {seed} screen {i}");
            }
        }
    }

    #[test]
    fn details_only_on_the_pieces() {
        let world = world_of("docked");
        let mut near = [0usize; 4];
        let slot = |k: PieceKind| match k {
            PieceKind::Wreck => 0,
            PieceKind::Temple => 1,
            PieceKind::Arch => 2,
            PieceKind::Chest => 3,
        };
        for seed in 0..30 {
            let state = plain(&world, seed);
            let on = with_elevens(&state, whole(), 900);
            let off = with_elevens(&state, Vec::new(), 900);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let boxes: Vec<(PieceKind, i32, i32, i32, i32)> = with_env(&state, &vp, |_, e| {
                    state
                        .scene
                        .pieces
                        .iter()
                        .map(|p| {
                            let (ax, ay) = anchor(e.f, e.terrain, p);
                            let (w, h) = p.footprint();
                            let half = (w / 2.0 / e.f.kx).ceil() as i32;
                            // The doorway's halo spills out onto the sand in front of the temple.
                            let below = if p.kind == PieceKind::Temple { DOOR_GLOW.1 } else { 2 };
                            (p.kind, ax - half - 8, ax + half + 8, ay - (h / e.f.ky).ceil() as i32 - 8, ay + below)
                        })
                        .collect()
                });
                for (x, y) in differing(&canvas(&world, i, &on, HOUR), &canvas(&world, i, &off, HOUR)) {
                    assert!(boxes.iter().any(|&(_, x0, x1, y0, y1)| (x0..=x1).contains(&x) && (y0..=y1).contains(&y)), "seed {seed} screen {i}: cell ({x},{y}) is far from every piece");
                }
                let d = differing(&canvas(&world, i, &on, HOUR), &canvas(&world, i, &off, HOUR));
                for &(k, x0, x1, y0, y1) in &boxes {
                    if d.iter().filter(|&&(x, y)| (x0..=x1).contains(&x) && (y0..=y1).contains(&y)).count() >= 3 {
                        near[slot(k)] += 1;
                    }
                }
            }
        }
        assert!(near.iter().all(|&n| n > 0), "pieces with 3+ differing cells (wreck, temple, arch, chest): {near:?}");
    }

    /// A fish swimming through the doorway is drawn over the glow.
    #[test]
    fn a_fish_hides_the_doorway() {
        let world = world_of("docked");
        let (mut state, i) = (0..30)
            .find_map(|seed| {
                let s = plain(&world, seed);
                let t = s.scene.pieces.iter().find(|p| p.kind == PieceKind::Temple)?;
                let i = (0..world.screens.len()).find(|&i| with_env(&s, &vp_of(&world, i), |_, e| e.sees(t.x, 0.0)))?;
                Some((s, i))
            })
            .expect("a temple on a screen");
        let vp = vp_of(&world, i);
        let (cells, pos) = with_env(&state, &vp, |_, e| {
            let p = state.scene.pieces.iter().find(|p| p.kind == PieceKind::Temple).expect("temple");
            let (ax, ay) = anchor(e.f, e.terrain, p);
            let cells: Vec<(i32, i32)> = temple::doorway().into_iter().map(|c| place(ax, ay, p.flip, c)).collect();
            let (mx, my) = place(ax, ay, p.flip, (-33, -40));
            (cells, V2::new(e.f.col_x(mx), e.f.row_y(my)))
        });
        state.crab = None;
        state.fish.clear();
        let mut off = with_elevens(&state, Vec::new(), 900);
        let mut on = with_elevens(&state, whole(), 900);
        let mut alone = off.clone();
        for s in [&mut off, &mut on] {
            s.fish.push(Fish::new(Species::Parrot, pos, V2::new(1.0, 0.0)));
        }
        alone.fish.clear();
        let (a, b, bare, glow) = (canvas(&world, i, &off, HOUR), canvas(&world, i, &on, HOUR), canvas(&world, i, &alone, HOUR), canvas(&world, i, &with_elevens(&alone, whole(), 900), HOUR));
        let (mut covered, mut open) = (0, 0);
        for &(x, y) in &cells {
            if a.get(x, y) != bare.get(x, y) {
                covered += 1;
                assert_eq!(a.get(x, y), b.get(x, y), "doorway glow shows through the fish at ({x},{y})");
            } else if glow.get(x, y) != bare.get(x, y) {
                open += 1;
            }
        }
        assert!(covered >= 3, "the fish covers {covered} doorway cells");
        assert!(open >= 50, "only {open} doorway cells glow");
    }

    #[test]
    fn incremental_equals_full_at_eleven_eleven() {
        let world = world_of("docked");
        let clock = LocalClock::at(days_from_civil(2026, 6, 15) * DAY + 11 * 3600 + 600);
        let start = |seed| Sim::with_clock(world.clone(), seed, 1790, clock.clone());
        let seed = (1..30).find(|&s| !start(s).state.scene.pieces.is_empty() && !start(s).state.scene.events.elevens.is_empty()).expect("a scene with pieces and an 11:11");
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = start(seed);
            for step in 1790..1850u64 {
                sim.advance_to(step);
                inc.draw(&sim.state, 11.18, &mut fb);
            }
            let mut fresh = PixelRenderer::default();
            fresh.prepare(&world, &vp);
            let mut fb2 = Framebuffer::new(vp.w, vp.h);
            fresh.draw(&sim.state, 11.18, &mut fb2);
            assert!(fb == fb2, "screen {i}: incremental != full");
        }
    }
}
