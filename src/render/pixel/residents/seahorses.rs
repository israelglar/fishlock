//! The seahorse pair (spec 2.4): one each side of a kelp stem, facing each other, tails on the stem, swaying with it
//! and bobbing a cell every 2.5 s out of step; now and then one turns its head away.
use super::{put, tone, Canvas, Env, State};
use crate::render::pixel::plants::{stem, stem_left, KELP_REACH};
use crate::sim::PLANT_DIV;

/// (dark, base, light): golden yellow and coral orange.
const GOLD: [u32; 3] = [0x8a5a10, 0xe8b030, 0xfff0a0];
const CORAL: [u32; 3] = [0xa8431f, 0xe0702e, 0xf9a24e];
const EYE: u32 = 0x1a1410;
/// A seahorse facing right, 7 x 14: a small head (crest at the top-back, eye) with a 3-cell tube snout level to the
/// stem, a thin neck, the belly bulging forward towards the stem under a straight back notched with ridges, and a long
/// 1-cell tail coiling forward under the belly round the stem (column 6 is the stem's edge cell: the snout tip, the
/// belly's front and the tail's hook lie on it).
const BODY: [&str; 14] = [
    "..d....", ".dbl...", ".bebbbd", ".db....", "..db...", ".dbl...", "..dbl..", ".dbbbl.", "..dbbbl", ".dbbbl.", "..dbl..",
    "..db...", "..d...d", "...ddd.",
];
/// The first four rows with the head turned away: snout to the left.
const TURNED: [&str; 4] = ["..dl...", ".lbbd..", "dbbed..", "..db..."];
const W: i32 = 7;
const H: i32 = 14;
/// The tail's column, which sits on the stem's edge.
const TAIL: i32 = 6;
/// Plant ticks (10 Hz) per bob: 2.5 s.
const BOB_TICKS: u64 = 25;

/// The rows of seahorse `k` (0 left, 1 right) at `step`: turned during every other turn window.
pub(super) fn rows(turns: &[crate::calendar::Window], step: u64, k: usize) -> [&'static str; 14] {
    let mut r = BODY;
    if turns.iter().position(|w| w.contains(step)).is_some_and(|i| i % 2 == k) {
        r[..4].copy_from_slice(&TURNED);
    }
    r
}

pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(s) = state.scene.residents.seahorses.as_ref() else { return };
    let Some(p) = state.plants.get(s.plant) else { return };
    if !e.sees(p.x, KELP_REACH) || e.ground_row(e.col_round(p.x)) >= c.h {
        return;
    }
    let st = stem(e, p);
    let mid = st.base - (s.at * p.height / e.f.ky).round().clamp(0.0, 4000.0) as i32;
    if mid + H < 0 || mid - H >= c.h {
        return;
    }
    let tick = state.local_step / PLANT_DIV;
    for (k, tones) in [GOLD, CORAL].into_iter().enumerate() {
        let bob = ((tick / BOB_TICKS + k as u64) % 2) as i32;
        let top = mid - H / 2 + bob;
        for (row, line) in rows(&s.turns, state.local_step, k).iter().enumerate() {
            // Each row hugs the stem where it is on that row, so the snout, belly and tail stay on it as the kelp bends.
            let left = stem_left(e, p, &st, top + row as i32);
            for (col, &ch) in line.as_bytes().iter().enumerate().take(W as usize) {
                let Some(hex) = tone(ch, tones, EYE, EYE) else { continue };
                let col = col as i32;
                // Left one: its tail column on the stem's left cell; right one mirrored onto the stem's right cell.
                let x = if k == 0 { left - TAIL + col } else { left + st.w + TAIL - col };
                put(c, e, x, top + row as i32, hex);
            }
        }
    }
}
