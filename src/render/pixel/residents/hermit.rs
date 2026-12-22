//! Hermit crab (spec 2.6): a soft little crab that carries a coiled shell over the sand; once in a while it slips out,
//! runs naked to a spare shell and leaves its old one behind. Where it is and what it wears come from `Hermit::at`.
use super::{put, tone, Canvas, Env, State};
use crate::sim::residents::acts::HermitAt;
use crate::sim::STEP_HZ;

/// (dark, base, light) of the two shells: the tan spire it starts in, and the round violet snail shell.
pub(super) const SHELLS: [[u32; 3]; 2] = [[0x8a2e12, 0xf08a28, 0xfff2c0], [0x6e1c5c, 0xe064b4, 0xffd0ec]];
/// The shells, 7 x 7, their mouth to the right, its dark `c`.
const SHELL: [[&str; 7]; 2] = [
    ["....ll.", "..ldlbb", ".lbdlbb", "ldbdbbb", "bdbdbbc", ".dbbdcc", "...dddc"],
    ["..ddd..", ".dllbd.", "dlbdbbd", "dbdlbdb", "dbbddbd", ".dbbbcc", "..dddcc"],
];
const MOUTH: u32 = 0x2a1420;
/// Its front, two walking frames: pale eye stalks with dark pupils (`e`), a blue face and legs, unlike the tank's red
/// crab, and one orange claw (`c`).
const CRAB: [u32; 3] = [0x1c58b8, 0x46a0ff, 0xfff8e8];
const CLAW: u32 = 0xff9a4a;
const FRONT: [[&str; 6]; 2] = [
    ["l.l..", "e.e..", "bbb.c", "bbbcc", "dbdb.", "d.d.d"],
    ["l.l..", "e.e..", "bbb.c", "bbbcc", "bdbd.", ".d.d."],
];
const EYE: u32 = 0x120c10;
/// Out of its shell: the soft pink body it hides in there, ribbed, dragging behind the same front.
pub(super) const SOFT: [u32; 3] = [0xd8647c, 0xffb0b4, 0xfff0ec];
const TAIL: [&str; 4] = ["...llll", ".lbbbbb", "lbdbbdb", ".dddddd"];
/// The first column of the shell, the front and the soft body from the walker's own column, facing right.
const SHELL_AT: i32 = -3;
const FRONT_AT: i32 = 3;
const TAIL_AT: i32 = -4;
/// Feet and shells stand one row into the sand.
const SINK: i32 = 1;
/// Steps per walking frame (4 Hz).
const LEG_STEPS: u64 = STEP_HZ / 4;

/// Draws `rows` facing `dir`, its first column `at` cells ahead of `cx`, its last row on `y`.
fn sprite(c: &mut Canvas, e: &Env, rows: &[&str], (cx, y): (i32, i32), at: i32, dir: f64, (tones, extra): ([u32; 3], u32)) {
    for (row, line) in rows.iter().rev().enumerate() {
        for (col, &ch) in line.as_bytes().iter().enumerate() {
            let Some(hex) = tone(ch, tones, EYE, extra) else { continue };
            let dx = at + col as i32;
            put(c, e, if dir < 0.0 { cx - dx } else { cx + dx }, y - row as i32, hex);
        }
    }
}

/// The column and feet row under `x`, on the screen whose canvas holds the ground there (`sees` checks x only).
fn foot(c: &Canvas, e: &Env, x: f64) -> Option<(i32, i32)> {
    let cx = e.col_round(x);
    let g = e.ground_row(cx);
    (e.sees(x, 20.0) && (0..c.h).contains(&g)).then_some((cx, (g + SINK).min(c.h - 1)))
}

fn now(state: &State) -> Option<HermitAt> {
    state.scene.residents.hermit.as_ref()?.at(state.local_step)
}

fn shell(c: &mut Canvas, e: &Env, at: (i32, i32), kind: u8, dir: f64) {
    if let (Some(rows), Some(&tones)) = (SHELL.get(usize::from(kind)), SHELLS.get(usize::from(kind))) {
        sprite(c, e, rows, at, SHELL_AT, dir, (tones, MOUTH));
    }
}

/// The empty shells on the sand, their mouths the way the crab stands when it leaves one and takes the other.
pub(super) fn shells(c: &mut Canvas, e: &Env, state: &State) {
    let (Some(plan), Some(h)) = (state.scene.residents.hermit.as_ref(), now(state)) else { return };
    for (x, kind) in h.lying.into_iter().flatten() {
        if let Some(at) = foot(c, e, x) {
            shell(c, e, at, kind, plan.away());
        }
    }
}

/// The crab, in its shell or out of it.
pub(super) fn crab(c: &mut Canvas, e: &Env, state: &State) {
    let Some(h) = now(state) else { return };
    let Some(at) = foot(c, e, h.x) else { return };
    match h.wears {
        Some(kind) => shell(c, e, at, kind, h.dir),
        None => sprite(c, e, &TAIL, at, TAIL_AT, h.dir, (SOFT, MOUTH)),
    }
    let frame = if h.walking { ((state.local_step / LEG_STEPS) % 2) as usize } else { 0 };
    sprite(c, e, &FRONT[frame], at, FRONT_AT, h.dir, (CRAB, CLAW));
}
