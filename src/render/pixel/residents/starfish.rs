//! The wandering starfish (spec 2.3): one of the backdrop's starfish, on a boulder's crown, crossing it once over
//! the whole segment (about a cell a minute) and raising an arm every other 90 s.
use super::{put, tone, Canvas, Env, State};
use crate::render::pixel::props::top_run;
use crate::sim::STEP_HZ;

/// (dark, base, light) of the backdrop's three starfish colours (`corals::starfish`: 0xf0704e, 0xe85c8a, 0xf0a040).
const TONES: [[u32; 3]; 3] = [[0xa8442c, 0xf0704e, 0xffa880], [0x9c2f5a, 0xe85c8a, 0xff9cbc], [0xa8641c, 0xf0a040, 0xffd080]];
/// The backdrop starfish's centre.
const CENTRE: u32 = 0xffe0b0;
/// Five arms, 7 x 5 cells (the backdrop's starfish are squashed the same way: arms 5 wide, 3.4 high); the second
/// pose raises the right upper arm. Each column's bottom row rests on that column's crown cell, clamped
/// to the centre column's row or the one below it.
const POSES: [[&str; 5]; 2] = [
    ["...l...", "..lbb..", "lbbcbbd", ".bd.bd.", ".d...d."],
    ["...l...", "..lbbbd", "lbbcbd.", ".bd.bd.", ".d...d."],
];
const W: i32 = 7;
/// Seconds per pose.
pub(super) const POSE_SECS: u64 = 90;

/// The crown cell under the starfish's centre at `progress` (0..1) of its crossing, and the crown itself.
pub(super) fn spot(run: &[(i32, i32)], progress: f64, from_left: bool) -> Option<usize> {
    let n = run.len();
    if n == 0 {
        return None;
    }
    // The whole sprite stays on the crown when it is wide enough.
    let half = (W / 2) as usize;
    let (lo, hi) = if n >= W as usize { (half, n - 1 - half) } else { (n / 2, n / 2) };
    let k = lo + ((progress.clamp(0.0, 1.0) * (hi - lo) as f64).round() as usize).min(hi - lo);
    Some(if from_left { k } else { hi + lo - k })
}

pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(s) = state.scene.residents.starfish.as_ref() else { return };
    let Some(b) = state.scene.boulders.get(s.boulder) else { return };
    if !e.sees(b.x, b.rx + 10.0) {
        return;
    }
    let run = top_run(e.f, e.terrain, b);
    let Some(i) = spot(&run, crate::sim::residents::Starfish::progress(state.local_step), s.from_left) else { return };
    let Some(&(cx, _)) = run.get(i) else { return };
    let tones = TONES[(b.seed % 3) as usize];
    let pose = POSES[((state.local_step / (POSE_SECS * STEP_HZ)) % 2) as usize];
    let x0 = run[0].0;
    let Some(&(_, mid)) = run.get(i) else { return };
    for col in 0..W {
        let x = cx + col - W / 2;
        let k = (x - x0).clamp(0, run.len() as i32 - 1) as usize;
        let Some(&(_, top)) = run.get(k) else { continue };
        // An arm droops at most a row where the crown falls away and lies over it where it rises, so the star keeps
        // its shape on a sloping or narrow crown.
        let top = mid + (top - mid).clamp(0, 1);
        for (row, line) in pose.iter().enumerate() {
            if let Some(col_hex) = line.as_bytes().get(col as usize).and_then(|&ch| tone(ch, tones, CENTRE, CENTRE)) {
                put(c, e, x, top - (pose.len() as i32 - 1 - row as i32), col_hex);
            }
        }
    }
}
