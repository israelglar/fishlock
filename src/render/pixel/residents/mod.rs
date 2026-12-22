//! The hidden residents on the canvas (spec 2026-12-19-hidden-residents). Every position comes from the
//! scene's plan and the step, so an incremental frame equals a full redraw. Hooks slot into `compose`'s order
//! (spec 3.1); later tasks and phases add the others.
use super::canvas::{round_half_up, Canvas};
use super::light::hex;
use super::plants::Env;
use crate::sim::State;

mod baby;
mod flounder;
mod ghost;
mod hermit;
mod lid;
mod octopus;
mod ring;
mod seahorses;
mod starfish;
mod wrasse;

pub(super) use flounder::puff;

#[cfg(test)]
use ghost::GHOST_PORTHOLE;

/// Right after `elevens::details`: what shows in the set pieces (fish and plants pass in front of it).
pub(super) fn after_details(c: &mut Canvas, e: &Env, state: &State) {
    lid::draw(c, e, state);
    octopus::peek(c, e, state);
    ghost::glass(c, e, state);
}

/// Right after `creatures::bubbles`: the lid's bubble, then the bubble ring.
pub(super) fn after_bubbles(c: &mut Canvas, e: &Env, state: &State) {
    lid::bubble(c, e, state);
    ring::draw(c, e, state);
}

/// The bubble ring's sideways sway, which the lid's bubble and the diver's breath share: a cell either way at `SWAY_HZ`, `t` seconds after
/// it set off.
const SWAY_HZ: f64 = 0.7;
pub(super) fn sway(t: f64) -> i32 {
    round_half_up((std::f64::consts::TAU * SWAY_HZ * t).sin()) as i32
}

/// Right after the kelp, before the advent baubles: the starfish (drawn here, not with the piece overlays, because
/// boulders stand among the plants and a broad-leaf or kelp would hide it), then the seahorses on their stem.
pub(super) fn after_kelps(c: &mut Canvas, e: &Env, state: &State) {
    starfish::draw(c, e, state);
    seahorses::draw(c, e, state);
}

/// Right after `creatures::eels`: what lies on the sand.
pub(super) fn after_eels(c: &mut Canvas, e: &Env, state: &State) {
    flounder::buried(c, e, state);
    hermit::shells(c, e, state);
}

/// Right after the swimming fish, before the crab: the babies behind their parent and the cleaner wrasse.
pub(super) fn after_fish(c: &mut Canvas, e: &Env, state: &State) {
    baby::draw(c, e, state);
    wrasse::draw(c, e, state);
}

/// Right after `creatures::crab` (drawn or not), before the tufts: the walkers, in front of the fish.
pub(super) fn after_crab(c: &mut Canvas, e: &Env, state: &State) {
    flounder::gliding(c, e, state);
    hermit::crab(c, e, state);
    octopus::crawl(c, e, state);
}

/// With the other halos, last: the ghost light's halo.
pub(super) fn after_halos(c: &mut Canvas, e: &Env, state: &State) {
    ghost::halo(c, e, state);
}

/// The column and ground row under `x`, on the screen whose canvas holds that row, for something reaching `reach` mm
/// either side (`sees` checks x only).
fn ground_foot(c: &Canvas, e: &Env, x: f64, reach: f64) -> Option<(i32, i32)> {
    let cx = e.col_round(x);
    let g = e.ground_row(cx);
    (e.sees(x, reach) && (0..c.h).contains(&g)).then_some((cx, g))
}

/// The canvas column `dx` cells ahead of `cx` for a sprite facing `dir`: mirrored when it faces left.
fn ahead(cx: i32, dir: f64, dx: i32) -> i32 {
    if dir < 0.0 { cx - dx } else { cx + dx }
}

/// A 3-tone sprite cell: `d`ark, `b`ase, `l`ight of `tones`, `e` the eye, `c` the extra colour; anything else is empty.
fn tone<T: Copy>(ch: u8, tones: [T; 3], eye: T, extra: T) -> Option<T> {
    match ch {
        b'd' => Some(tones[0]),
        b'b' => Some(tones[1]),
        b'l' => Some(tones[2]),
        b'e' => Some(eye),
        b'c' => Some(extra),
        _ => None,
    }
}

/// Puts one sprite cell lit by its row's depth, as the plants are (off-canvas cells are skipped).
fn put(c: &mut Canvas, e: &Env, x: i32, y: i32, col: u32) {
    e.pl(c, f64::from(x), f64::from(y), hex(col));
}

/// Is an 11:11 window on? The calendar's detail wins on its piece for that minute (spec 3.1).
fn elevens_on(state: &State) -> bool {
    state.scene.events.elevens.iter().any(|w| w.contains(state.local_step))
}

#[cfg(test)]
pub(super) mod tests;
#[cfg(test)]
mod floor_tests;
#[cfg(test)]
mod lid_ring_tests;
