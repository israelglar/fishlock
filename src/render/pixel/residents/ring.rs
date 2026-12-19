//! Bubble ring (spec 2.10): now and then a vent blows a ring instead of plain bubbles, seen from the side as a flat
//! oval outline that rises at 25 mm/s, widens from 6 to 10 cells and sways a cell either way. A pure function of the
//! window and the step; the vent's ordinary bubbles go on.
use super::{sway, Canvas, Env, State};
use crate::render::pixel::canvas::round_half_up;
use crate::render::pixel::creatures::bubble_colour;
use crate::sim::{DT, POP_DEPTH};

/// Rise, mm/s.
const RISE: f64 = 25.0;
/// Width in cells at the vent and at the end of its rise; even, so the ring stays centred on the vent.
const W0: i32 = 6;
const W1: i32 = 10;
/// Rows of the outline: the far arc, the sides, the near arc.
const ROWS: i32 = 3;
/// It sets off this far above the vent's ground, like the vent's own bubbles, mm.
const START_UP: f64 = 2.0;
/// How far each arc is mixed from the water towards white: the near arc like a bubble, the far one fainter.
const NEAR: f64 = 0.62;
const FAR: f64 = 0.35;

/// Width in cells after `p` (0..1) of the rise: 6, 8 from a third, 10 from two thirds.
pub(super) fn width(p: f64) -> i32 {
    W0 + 2 * ((p * 3.0) as i32).clamp(0, (W1 - W0) / 2)
}

/// The outline's cells for width `w`, from its top-left, with how far each is mixed towards white.
pub(super) fn cells(w: i32) -> Vec<(i32, i32, f64)> {
    let mut out: Vec<(i32, i32, f64)> = (1..w - 1).flat_map(|x| [(x, 0, FAR), (x, ROWS - 1, NEAR)]).collect();
    out.extend([(0, 1, NEAR), (w - 1, 1, NEAR)]);
    out
}

/// A ring that left height `y0` (mm), `t` s into its `len` s window, with the pop height `top`: its near arc's height
/// in mm and its width, or None once it popped. The widening spans the shorter of its rise to `top` and `len` s.
pub(super) fn at(y0: f64, top: f64, t: f64, len: f64) -> Option<(f64, i32)> {
    let y = y0 - RISE * t;
    if t >= len || y < top {
        return None;
    }
    let reach = (y0 - top).min(RISE * len).max(1.0);
    Some((y, width((y0 - y) / reach)))
}

/// The ring, with the other bubbles, only on the screen whose canvas holds the vent's ground row.
pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(r) = state.scene.residents.ring.as_ref() else { return };
    let Some(&v) = state.scene.vents.get(r.vent) else { return };
    if !e.sees(v, 20.0) {
        return;
    }
    let cx = e.col_round(v);
    if !(0..c.h).contains(&e.ground_row(cx)) {
        return;
    }
    let Some(w) = r.rings.iter().find(|w| w.contains(state.local_step)) else { return };
    let t = (state.local_step - w.start_step) as f64 * DT;
    let len = (w.end_step - w.start_step) as f64 * DT;
    // It pops whole: under the surface, or before its far arc would leave the top of this screen.
    let top = (e.terrain.surface + POP_DEPTH).max(e.f.oy + f64::from(ROWS - 1) * e.f.ky);
    let Some((y, wd)) = at(e.terrain.ground(v) - START_UP, top, t, len) else { return };
    let near = round_half_up((y - e.f.oy) / e.f.ky - 0.5).clamp(-1.0e6, 1.0e6) as i32;
    let (x0, y0) = (cx - wd / 2 + sway(t), near - (ROWS - 1));
    for (dx, dy, k) in cells(wd) {
        c.put(x0 + dx, y0 + dy, bubble_colour(e, y0 + dy, k));
    }
}
