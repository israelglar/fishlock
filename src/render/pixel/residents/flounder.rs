//! Flounder (spec 2.1): hidden in the sand with only its two eyes out; now and then it lifts off in a puff of sand,
//! glides low to another spot and settles. Where it is comes from `Flounder::at`, so this only draws.
use super::{ahead, ground_foot, put, tone, Canvas, Env, State};
use crate::render::pixel::ground::SAND;
use crate::rng::{mix, Rng};
use crate::sim::residents::acts::{FlounderAt, PUFF_STEPS};

/// (dark, base, light): sand hues, darker and warmer than the sand it lies on, so it still shows against pale stone.
const TONES: [u32; 3] = [0x80522e, 0xd6a05a, 0xf6d894];
const PUPIL: u32 = 0x1a1410;
/// The eyes' lids: the colour of the sand's top row.
const LID: u32 = SAND[5];
/// The body facing right: a flat oval seen a little from above, both eyes on its top edge, a pale frill of fin all
/// round a dark edge, and a small tail. Two frames of the ripple: the frill's rays shift a cell and the tail beats.
const FRAMES: [[&str; 9]; 2] = [
    [
        "..............cc.cc...",
        "......lbllbll.celce...",
        "b..lblddddddlllllllb..",
        "lb.lddbbbbbbbbbbbbbbb.",
        "dlldbbbddbblbbbddbbbbb",
        "dllbbbbddbbbbbbddbbdd.",
        "lb.lddbbbblbbddbbbdl..",
        "b..lblddddddddddddl...",
        "......lbllbllbllb.....",
    ],
    [
        "..............cc.cc...",
        ".....lbllbllb.celce...",
        "...bllddddddlllllllb..",
        "b..bddbbbbbbbbbbbbbbb.",
        "lb.dbbbddbblbbbddbbbbb",
        "dllbbbbddbbbbbbddbbdd.",
        "dllbddbbbblbbddbbbdb..",
        "lb.bllddddddddddddl...",
        "b....bllbllbllbll.....",
    ],
];
/// The sprite's column over its spot: the eyes lie just ahead of it, the body mostly behind.
const SPOT: i32 = 13;
/// The first column of each eye and the rows they take; each is 2 x 2, the dark pupil low at the front with its pale rim
/// round it: a pupil on the skyline would read as a notch in the sand.
const EYE_COLS: [usize; 2] = [14, 17];
const EYE_ROWS: usize = 2;
/// Steps per frame (10 Hz).
const FRAME_STEPS: u64 = 3;
/// It comes out of the sand, and sinks back into it, over this much of the arc's height, mm.
const OUT_UP: f64 = 4.0;
/// Rows between the eyes and the lower frill: how far it rises to come out whole.
const OUT_ROWS: i32 = (FRAMES[0].len() - EYE_ROWS) as i32 - 1;

/// Render-side lane of the puffs' grains.
const PUFF_LANE: u64 = 0xF15B_0012;
/// A puff: this many grains, thrown up to this far to the side and this high, in cells.
const GRAINS: u64 = 120;
const PUFF_SIDE: f64 = 15.0;
const PUFF_UP: f64 = 10.0;

/// The flounder and its ground row, on the screen whose canvas holds that row (`sees` checks x only).
fn here(c: &Canvas, e: &Env, state: &State) -> Option<(FlounderAt, i32, i32)> {
    let p = state.scene.residents.flounder.as_ref()?.at(state.local_step)?;
    let (cx, g) = ground_foot(c, e, p.x, 40.0)?;
    Some((p, cx, g))
}

/// The canvas column of the sprite's column `col`, mirrored when it faces left.
fn column(p: &FlounderAt, cx: i32, col: usize) -> i32 {
    ahead(cx, p.dir, col as i32 - SPOT)
}

/// Buried: two eyes on the sand's skyline, nothing else. On a slope each stands on the higher of its two columns, its
/// pale lid reaching down to the sand in the other, so none floats and none is swallowed.
pub(super) fn buried(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, cx, _)) = here(c, e, state).filter(|h| !h.0.gliding) else { return };
    for eye in EYE_COLS {
        let cols = [eye, eye + 1].map(|col| (col, column(&p, cx, col)));
        let foot = cols.iter().map(|&(_, x)| e.ground_row(x)).min().unwrap_or(0);
        for (col, x) in cols {
            for y in foot + 1..=e.ground_row(x) {
                put(c, e, x, y, LID);
            }
            for (row, line) in FRAMES[0].iter().take(EYE_ROWS).enumerate() {
                if let Some(hex) = line.as_bytes().get(col).and_then(|&ch| tone(ch, TONES, PUPIL, LID)) {
                    put(c, e, x, foot - (EYE_ROWS - 1 - row) as i32, hex);
                }
            }
        }
    }
}

/// The gliding body, `up` over the sand at its belly's edge (the lower frill hangs under it). Near the ends of the arc
/// it is still partly in the sand, which hides that part.
fn body(c: &mut Canvas, e: &Env, state: &State, p: &FlounderAt, cx: i32, g: i32) {
    let sunk = ((1.0 - p.up / OUT_UP).clamp(0.0, 1.0) * f64::from(OUT_ROWS)).round() as i32;
    let top = g - (p.up / e.f.ky).round() as i32 - (EYE_ROWS as i32 - 1) - OUT_ROWS + sunk;
    for (row, line) in FRAMES[((state.local_step / FRAME_STEPS) % 2) as usize].iter().enumerate() {
        let y = top + row as i32;
        for (col, &ch) in line.as_bytes().iter().enumerate() {
            let (Some(hex), x) = (tone(ch, TONES, PUPIL, LID), column(p, cx, col)) else { continue };
            if sunk == 0 || row < EYE_ROWS || y < e.ground_row(x) {
                put(c, e, x, y, hex);
            }
        }
    }
}

/// Gliding, and the puffs of sand where it lifts off and settles.
pub(super) fn gliding(c: &mut Canvas, e: &Env, state: &State) {
    if let Some((p, cx, g)) = here(c, e, state).filter(|h| h.0.gliding) {
        body(c, e, state, &p, cx, g);
    }
    let Some(f) = state.scene.residents.flounder.as_ref() else { return };
    for (x, k, key) in f.puffs(state.local_step).into_iter().flatten() {
        puff(c, e, x, k, mix(mix(state.scene_seed, PUFF_LANE), key));
    }
}

/// The puff of sand that burst from the ground at `x` (mm) `k` steps ago, on the screen that shows that ground; `key`
/// picks its grains. The boat's anchor raises one too.
pub(in crate::render::pixel) fn puff(c: &mut Canvas, e: &Env, x: f64, k: u64, key: u64) {
    let Some((cx, _)) = ground_foot(c, e, x, 40.0).filter(|_| k < PUFF_STEPS) else { return };
    let t = (k + 1) as f64 / PUFF_STEPS as f64;
    let mut rng = Rng::new(key);
    for _ in 0..GRAINS {
        // Every grain flies its own arc, out to the side, quickly up and slowly back down, and settles in its own time.
        let (side, high, life, col) = (rng.range(-1.0, 1.0), rng.range(0.2, 1.0), rng.range(0.4, 1.0), 2 + (rng.next_u64() % 3) as usize);
        // `2.6 * sqrt(s) * (1 - s)` peaks at 1, a third of the way through.
        let s = t / life;
        let up = high * (1.0 - 0.6 * side * side) * PUFF_UP * 2.6 * s.sqrt() * (1.0 - s);
        let gx = cx + (side * PUFF_SIDE * (0.6 + 0.4 * s.min(1.0).sqrt())).round() as i32;
        if s < 1.0 && up >= 0.5 {
            put(c, e, gx, e.ground_row(gx) - up.round() as i32, SAND[col]);
        }
    }
}
