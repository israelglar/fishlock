//! Chest lid (spec 2.5): now and then the chest's lid lifts a crack, burps one bubble and drops shut. The lid is the
//! shared chest overlay (`elevens::chest_lid`) with a dark crack and no glint; the bubble is drawn here, not a sim
//! bubble, so the whole burp is a pure function of its window and the step.
use super::{elevens_on, sway, Canvas, Env, State};
use crate::calendar::Window;
use crate::render::pixel::canvas::round_half_up;
use crate::render::pixel::creatures::bubble_cells;
use crate::render::pixel::elevens::{chest_lid, crack};
use crate::render::pixel::light::hex;
use crate::render::pixel::props::anchor;
use crate::render::pixel::visitors::has_lid;
use crate::sim::{Piece, PieceKind, DT, POP_DEPTH, RISE_BASE, RISE_PER_SIZE};

/// The crack's dark and its strength.
const CRACK_DARK: u32 = 0x1a1008;
const CRACK_A: f32 = 0.8;
/// From each step of a burp on, the lid is raised this many rows: one, two from 0.3 s, one from 1.5 s, shut at 1.8 s.
const OPEN: [(u64, i32); 4] = [(0, 1), (9, 2), (45, 1), (54, 0)];
/// The bubble leaves the crack 0.8 s in: the vent bubbles' size-3 sprite, from the crack of the lid at its widest.
const BUBBLE_STEP: u64 = 24;
const BUBBLE_SIZE: u8 = 3;
const BUBBLE_OPEN: i32 = 2;
const BUBBLE_ROWS: i32 = 4;

fn burp(burps: &[Window], step: u64) -> Option<&Window> {
    burps.iter().find(|w| w.contains(step))
}

/// Rows the lid is raised at `step`; 0 means shut, and the backdrop's own lid shows.
pub(super) fn open(burps: &[Window], step: u64) -> i32 {
    let Some(w) = burp(burps, step) else { return 0 };
    let k = step - w.start_step;
    OPEN.iter().rev().find(|&&(s, _)| k >= s).map_or(0, |&(_, o)| o)
}

/// Seconds since the bubble left the crack, while its burp's window lasts.
pub(super) fn bubble_secs(burps: &[Window], step: u64) -> Option<f64> {
    let k = step - burp(burps, step)?.start_step;
    (k >= BUBBLE_STEP).then(|| (k - BUBBLE_STEP) as f64 * DT)
}

/// The bubble sprite's top in mm, `t` s after it left `y0`, rising at the sim's size-3 speed; None once it passed
/// `top` (it popped).
pub(super) fn bubble_y(y0: f64, top: f64, t: f64) -> Option<f64> {
    let y = y0 - (RISE_BASE + RISE_PER_SIZE * f64::from(BUBBLE_SIZE)) * t;
    (y >= top).then_some(y)
}

/// The chest and its burps, when this screen's canvas (`h` rows) holds the chest's ground row and no 11:11 is on: the
/// calendar's lid wins for its minute, and a screen above the chest must not show the bubble.
fn chest<'a>(e: &Env, h: i32, state: &'a State) -> Option<(&'a Piece, &'a [Window])> {
    let lid = state.scene.residents.lid.as_ref()?;
    if elevens_on(state) {
        return None;
    }
    let p = state.scene.pieces.get(lid.piece).filter(|p| p.kind == PieceKind::Chest)?;
    if !e.sees(p.x, p.footprint().0 / 2.0 + 10.0) || !(0..h).contains(&anchor(e.f, e.terrain, p).1) {
        return None;
    }
    Some((p, lid.burps.as_slice()))
}

/// The raised lid and its dark crack, right after `elevens::details` (fish pass in front). A diver who holds the lid
/// open wins; the bubble goes on, or it would vanish half way up.
pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, burps)) = chest(e, c.h, state) else { return };
    let o = open(burps, state.local_step);
    if o > 0 && !state.scene.residents.lid.as_ref().is_some_and(|l| has_lid(state, l.piece)) {
        chest_lid(c, e, p, o, (hex(CRACK_DARK), CRACK_A));
    }
}

/// The burped bubble, with the other bubbles: from the crack's middle, rising at the sim's size-3 speed with the
/// ring's sway, gone `POP_DEPTH` under the surface or when it would leave the top of the chest's screen.
pub(super) fn bubble(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, burps)) = chest(e, c.h, state) else { return };
    let Some(t) = bubble_secs(burps, state.local_step) else { return };
    let (ax, ay) = anchor(e.f, e.terrain, p);
    let cells = crack(ax, ay, p.flip, BUBBLE_OPEN);
    let Some(&(mx, my)) = cells.get(cells.len() / 2) else { return };
    // The sprite's top row in mm: its bottom row starts on the crack.
    let top = (e.terrain.surface + POP_DEPTH).max(e.f.oy);
    let Some(y) = bubble_y(e.f.row_y(my + 1 - BUBBLE_ROWS), top, t) else { return };
    let cy = round_half_up((y - e.f.oy) / e.f.ky - 0.5).clamp(-1.0e6, 1.0e6) as i32;
    bubble_cells(c, e, mx - 1 + sway(t), cy, BUBBLE_SIZE);
}
