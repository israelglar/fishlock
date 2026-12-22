//! Octopus (spec 2.2): it lives in the wreck's hole or under the chest's lid, where its eyes peek out of the dark; now and
//! then it pours out, arms first, and crawls to a rock and back, its coat turning to the sand's and the rock's. Where it
//! is comes from its plan (`Crawl::at`), so this only draws.
use super::{ahead, elevens_on, ground_foot, hex, put, tone, Canvas, Env, State};
use crate::calendar::Window;
use crate::render::pixel::elevens::chest_lid;
use crate::render::pixel::ground::{ROCK, SAND};
use crate::render::pixel::light::{mix as blend, Rgb};
use crate::render::pixel::props::{anchor, chest, place, wreck};
use crate::render::pixel::visitors::window_on;
use crate::rng::mix;
use crate::sim::residents::acts::Coat;
use crate::sim::residents::Den;
use crate::sim::{Piece, STEP_HZ};

/// The dark under the chest's raised lid.
const DARK: u32 = 0x120a10;
const DARK_A: f32 = 0.9;
/// How far the lid is raised over a peek, rows: two make room for its eyes. It starts and ends at one, as the burp does.
const PEEK_OPEN: i32 = 2;
const LID_STEPS: u64 = 9;
/// (dark, base, light): its own coat, and the same in the dark of the den.
pub(super) const OWN: [u32; 3] = [0x8a2c22, 0xd2583c, 0xf6a272];
pub(super) const DIM: [u32; 3] = [0x4a1c22, 0x6e2c2c, 0x964438];
pub(super) const EYE: u32 = 0xfff4c8;
pub(super) const PUPIL: u32 = 0x140c14;

/// In the den: the top of its head with two eyes of 2 x 2, the pupil low at the front of each.
const HEAD: [&str; 5] = ["..lbbbb..", ".lbbbbbb.", "bccbbccbb", "bcebbcebb", "dbbbbbbbd"];
/// The head's bottom left cell in the den when it is fully up, local cells.
pub(super) const HOLE_HEAD: (i32, i32) = (-10, -9);
const CHEST_HEAD: (i32, i32) = (-3, -16);
/// The tip of one arm, curling over the hole's lower rim, for either way it looks.
pub(super) const ARM_TIP: [[((i32, i32), u32); 7]; 2] = [
    [((0, -9), OWN[1]), ((1, -9), OWN[1]), ((1, -8), OWN[1]), ((1, -7), OWN[1]), ((1, -6), OWN[1]), ((2, -6), OWN[1]), ((3, -7), OWN[2])],
    [((0, -9), OWN[1]), ((1, -9), OWN[1]), ((1, -8), OWN[1]), ((1, -7), OWN[1]), ((1, -6), OWN[1]), ((0, -6), OWN[1]), ((-1, -7), OWN[2])],
];
/// It rises into sight, and sinks out of it, a row every so many steps.
const RISE_STEPS: u64 = 5;
/// Its gaze shifts a cell every 6-12 s, and it blinks as it does.
const GAZE_LANE: u64 = 0xF15B_0013;
const BLINK_STEPS: u64 = 5;

/// Crawling to the right, 11 x 10: the round mantle leaning back over two eyes, and the arms in four frames of one wave.
const MANTLE: [&str; 6] = ["..lll......", ".llbbbb....", ".lbbbbbb...", ".bbbbbbbb..", ".dbbccbcc..", "..dbcebce.."];
const ARMS: [[&str; 4]; 4] = [
    ["l.bbbbbbb..", "bbbdbdbdbb.", "..bb.b.b.bb", ".ll.bbl.l.l"],
    ["l.bbbbbbb.l", "bbbdbdbdbbb", "..bb.b.bb..", ".ll.bb..ll."],
    ["..bbbbbbb.l", ".bbdbdbdbbb", "bb.b.b.bb..", "l..l.l..ll."],
    ["..bbbbbbb..", ".bbdbdbdbb.", "bb.b.b.b.bb", "l..l.ll.l.l"],
];
const H: i32 = 10;
/// The sprite's middle column, over its place on the floor.
const MID: i32 = 5;
const SINK: i32 = 1;
/// Steps per arm frame (5 Hz).
const ARM_STEPS: u64 = 6;

/// 0 or 1: which way it looks at `step` of the peek `w`, and whether it is blinking as its gaze shifts.
pub(super) fn gaze(w: &Window, scene_seed: u64, step: u64) -> (i32, bool) {
    let key = mix(mix(scene_seed, GAZE_LANE), w.start_step);
    let (mut at, mut side) = (w.start_step, 0);
    // The longest peek (90 s) holds at most 15 shifts.
    for i in 0..16u64 {
        at += 6 * STEP_HZ + mix(key, i) % (6 * STEP_HZ + 1);
        if step + BLINK_STEPS < at {
            break;
        }
        if step < at {
            return (side, true);
        }
        side ^= 1;
    }
    (side, false)
}

/// The den's piece and its anchor, if this screen's canvas holds its ground row (`sees` checks x only).
fn den_piece<'a>(c: &Canvas, e: &Env, state: &'a State, den: Den) -> Option<(&'a Piece, i32, i32)> {
    let (Den::Wreck(i) | Den::Chest(i)) = den;
    let p = state.scene.pieces.get(i)?;
    let (ax, ay) = anchor(e.f, e.terrain, p);
    (e.sees(p.x, p.footprint().0 / 2.0 + 10.0) && (0..c.h).contains(&ay)).then_some((p, ax, ay))
}

/// Steps from the nearer end of the peek `w`, or from the nearer end of `held`, the first and last step at which a diver
/// holds the lid: it ducks before him and comes up after him. None while he does.
pub(super) fn from_end(w: &Window, held: Option<(u64, u64)>, step: u64) -> Option<u64> {
    let k = (step - w.start_step).min(w.end_step - 1 - step);
    match held {
        Some((from, _)) if step < from => Some(k.min(from - 1 - step)),
        Some((_, to)) if step > to => Some(k.min(step - to - 1)),
        Some(_) => None,
        None => Some(k),
    }
}

/// Its head in the den while it peeks. In the chest the calendar's lid wins during 11:11, and a diver's always.
pub(super) fn peek(c: &mut Canvas, e: &Env, state: &State) {
    let Some(o) = state.scene.residents.octopus.as_ref() else { return };
    let Some(w) = o.peeks.iter().find(|w| w.contains(state.local_step)) else { return };
    let Some((p, ax, ay)) = den_piece(c, e, state, o.den) else { return };
    let held = match o.den {
        Den::Wreck(_) => None,
        Den::Chest(i) => window_on(state, i),
    };
    let Some(k) = from_end(w, held, state.local_step) else { return };
    let opened;
    let (mouth, head) = match o.den {
        Den::Wreck(_) => (wreck::hole(), HOLE_HEAD),
        Den::Chest(_) if elevens_on(state) => return,
        Den::Chest(_) => {
            let open = if k < LID_STEPS { 1 } else { PEEK_OPEN };
            chest_lid(c, e, p, open, (hex(DARK), DARK_A));
            opened = chest::mouth(open);
            for &cell in &opened {
                let (x, y) = place(ax, ay, p.flip, cell);
                c.blend(x, y, hex(DARK), DARK_A);
            }
            (opened.as_slice(), CHEST_HEAD)
        }
    };
    let up = (k / RISE_STEPS + 1).min(HEAD.len() as u64) as usize;
    let (side, shut) = gaze(w, state.scene_seed, state.local_step);
    for (row, line) in HEAD.iter().take(up).enumerate() {
        for (col, &ch) in line.as_bytes().iter().enumerate() {
            let ch = if shut && matches!(ch, b'c' | b'e') { b'd' } else { ch };
            let cell = (head.0 + side + col as i32, head.1 + 1 - up as i32 + row as i32);
            if let Some(col) = tone(ch, DIM, PUPIL, EYE).filter(|_| mouth.contains(&cell)) {
                let (x, y) = place(ax, ay, p.flip, cell);
                put(c, e, x, y, col);
            }
        }
    }
    if let (Den::Wreck(_), true) = (o.den, up == HEAD.len()) {
        for (cell, col) in ARM_TIP[side as usize] {
            let (x, y) = place(ax, ay, p.flip, cell);
            put(c, e, x, y, col);
        }
    }
}

/// What hides it as it comes out of its den, the chest's lid or the hole's upper rim: per canvas column of it, the
/// highest row that shows the octopus.
fn lintel(c: &Canvas, e: &Env, state: &State, den: Den) -> Vec<(i32, i32)> {
    let Some((p, ax, ay)) = den_piece(c, e, state, den) else { return Vec::new() };
    let mut out: Vec<(i32, i32)> = Vec::new();
    match den {
        Den::Wreck(_) => {
            for &cell in wreck::hole() {
                let (x, y) = place(ax, ay, p.flip, cell);
                match out.iter_mut().find(|t| t.0 == x) {
                    Some(t) => t.1 = t.1.min(y),
                    None => out.push((x, y)),
                }
            }
        }
        Den::Chest(_) => chest::lid(0, &mut |x, y, _| {
            let (x, y) = place(ax, ay, p.flip, (x, y));
            match out.iter_mut().find(|t| t.0 == x) {
                Some(t) => t.1 = t.1.max(y + 1),
                None => out.push((x, y + 1)),
            }
        }),
    }
    out
}

pub(super) fn tones(coat: Coat) -> [Rgb; 3] {
    match coat {
        Coat::Own => OWN,
        Coat::Sand => [SAND[0], SAND[2], SAND[4]],
        Coat::Rock => [ROCK[1], ROCK[3], ROCK[4]],
    }
    .map(hex)
}

/// The crawl: on the den's face where the plan says, else with its arms on the sand.
pub(super) fn crawl(c: &mut Canvas, e: &Env, state: &State) {
    let Some(o) = state.scene.residents.octopus.as_ref() else { return };
    let Some(p) = o.crawl.as_ref().and_then(|k| k.at(state.local_step)) else { return };
    let Some((cx, g)) = ground_foot(c, e, p.pos.x, 20.0) else { return };
    let (foot, hidden) = if p.climbing { (e.f.first_row(p.pos.y).min(g), lintel(c, e, state, o.den)) } else { (g, Vec::new()) };
    let (from, to, thirds) = p.coat;
    let (from, to) = (tones(from), tones(to));
    let coat = [0, 1, 2].map(|i| blend(from[i], to[i], f64::from(thirds) / 3.0));
    let frame = if p.walking { ((state.local_step / ARM_STEPS) % ARMS.len() as u64) as usize } else { 0 };
    // Out of the den its arms come first.
    let shown = (p.out * f64::from(H)).ceil() as i32;
    for (row, line) in MANTLE.iter().chain(&ARMS[frame]).enumerate() {
        let y = foot + SINK + 1 - H + row as i32;
        for (col, &ch) in line.as_bytes().iter().enumerate() {
            let x = ahead(cx, p.dir, col as i32 - MID);
            if (row as i32) < H - shown || hidden.iter().any(|t| t.0 == x && y < t.1) {
                continue;
            }
            let Some(rgb) = tone(ch, coat, hex(PUPIL), hex(EYE)) else { continue };
            e.pl(c, f64::from(x), f64::from(y), rgb);
        }
    }
}
