//! Ghost light (spec 2.9): at night one porthole of the wreck glows pale green-white for 15-30 s now and
//! then, fading in and out in three levels with one flicker, self-lit (not by depth).
use super::{elevens_on, hex, Canvas, Env, State};
use crate::calendar::Window;
use crate::render::pixel::props::{anchor, place, wreck};
use crate::rng::mix;
use crate::sim::{Piece, PieceKind};

/// The porthole that glows, an index into `wreck::portholes()`: number 2 is a whole disc of glass (14 cells), inside
/// the hull's middle (no kelp in front) and about 31 cells from the centroid of the hole the octopus peeks from, so
/// the radius-5 halo never reaches its eyes (measured, phase 01).
pub(in crate::render::pixel) const GHOST_PORTHOLE: usize = 2;
const GHOST: u32 = 0xc8ffe0;
/// Halo radius in cells and strength at full level. Larger than the spec's (5, 0.45): with the canvas's quadratic
/// falloff that one only tinted the porthole's rim, and the light read as a lit square, not a glow.
const HALO: (i32, f64) = (7, 0.7);
/// Below this night amount nothing is drawn.
const NIGHT_MIN: f32 = 0.5;
/// Fade in and out over 1.5 s each, in this many levels.
const FADE_STEPS: u64 = 45;
const LEVELS: u64 = 3;
/// The flicker: off for 3 steps, starting 40-70% through the window.
const FLICKER: u64 = 3;
const FLICKER_KEY: u64 = 0x6057_F11C;

/// The light's level at `step` (0, 1/3, 2/3 or 1): a pure function of the windows.
pub(super) fn level(glows: &[Window], step: u64) -> f64 {
    let Some(w) = glows.iter().find(|w| w.contains(step)) else { return 0.0 };
    let len = w.end_step - w.start_step;
    let flicker = w.start_step + len * (40 + mix(w.start_step, FLICKER_KEY) % 31) / 100;
    if (flicker..flicker + FLICKER).contains(&step) {
        return 0.0;
    }
    let up = ((step - w.start_step) * LEVELS / FADE_STEPS + 1).min(LEVELS);
    let down = ((w.end_step - 1 - step) * LEVELS / FADE_STEPS + 1).min(LEVELS);
    up.min(down) as f64 / LEVELS as f64
}

/// The wreck and the level, when the light is on and this screen sees it.
fn lit<'a>(e: &Env, state: &'a State) -> Option<(&'a Piece, f64)> {
    let g = state.scene.residents.ghost.as_ref()?;
    if e.light.night < NIGHT_MIN || elevens_on(state) {
        return None;
    }
    let p = state.scene.pieces.get(g.piece).filter(|p| p.kind == PieceKind::Wreck)?;
    if !e.sees(p.x, p.footprint().0 / 2.0 + 10.0) {
        return None;
    }
    let k = level(&g.glows, state.local_step);
    (k > 0.0).then_some((p, k))
}

fn cells<'a>(e: &Env, p: &'a Piece) -> impl Iterator<Item = (i32, i32)> + 'a {
    let (ax, ay) = anchor(e.f, e.terrain, p);
    wreck::glass().get(GHOST_PORTHOLE).into_iter().flatten().map(move |&cell| place(ax, ay, p.flip, cell))
}

/// The glass, blended towards the ghost's colour by the level.
pub(super) fn glass(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, k)) = lit(e, state) else { return };
    for (x, y) in cells(e, p) {
        c.blend(x, y, hex(GHOST), k as f32);
    }
}

/// The halo round the glass's centre.
pub(super) fn halo(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, k)) = lit(e, state) else { return };
    let v: Vec<(i32, i32)> = cells(e, p).collect();
    if v.is_empty() {
        return;
    }
    let n = v.len() as i32;
    let (sx, sy) = v.iter().fold((0, 0), |a, &(x, y)| (a.0 + x, a.1 + y));
    c.glow(sx.div_euclid(n), sy.div_euclid(n), HALO.0, hex(GHOST), HALO.1 * k);
}
