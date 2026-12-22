//! What a visitor that does not just cross the tank is doing at a step.

use super::place::{ANCHOR_W, BOTTLE_W, BOW};
use super::{Anchor, Detail, Visit, VisitorKind};
use crate::geom::V2;
use crate::sim::DT;
use crate::terrain::Terrain;
use std::f64::consts::{PI, TAU};

/// The bottle sinks at this speed, mm/s, swaying this far to each side, this often; the sway fades out over the
/// last `FADE` mm.
const SINK: f64 = 14.0;
const SWAY_MM: f64 = 5.0;
const SWAY_HZ: f64 = 0.25;
const FADE: f64 = 20.0;

/// The bottle at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BottleAt {
    /// Its lowest point, on its middle column, mm.
    pub pos: V2,
    /// -1, 0 or 1: rocking with the sway.
    pub tilt: i8,
    pub lying: bool,
}

/// The y it rests at in column `x`: the lowest ground under it, so it never floats on a slope.
fn rest_y(terrain: &Terrain, x: f64) -> Option<f64> {
    terrain.ground_range(x - BOTTLE_W / 2.0, x + BOTTLE_W / 2.0).map(|(_, low)| low)
}

/// Steps it takes from the surface to the floor of column `x`.
pub(super) fn sink_steps(terrain: &Terrain, x: f64) -> Option<u64> {
    let n = ((rest_y(terrain, x)? - terrain.surface).max(0.0) / (SINK * DT)).ceil();
    n.is_finite().then_some(n as u64)
}

/// Where the visit's bottle is at `local_step`; None before the start and for other kinds.
pub fn bottle_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<BottleAt> {
    let Detail::Bottle { x } = visit.detail else { return None };
    let k = local_step.checked_sub(visit.start_step)?;
    let rest = rest_y(terrain, x)?;
    if k >= sink_steps(terrain, x)? {
        return Some(BottleAt { pos: V2::new(x, rest), tilt: 0, lying: true });
    }
    let t = k as f64 * DT;
    let y = (visit.y + SINK * t).min(rest);
    let fade = ((rest - y) / FADE).clamp(0.0, 1.0);
    let (sin, cos) = (TAU * SWAY_HZ * t).sin_cos();
    // Three levels of the way it is swaying.
    let tilt = (cos * fade).round() as i8;
    Some(BottleAt { pos: V2::new(x + SWAY_MM * fade * sin, y), tilt, lying: false })
}

/// The boat's speed, mm/s; the time it takes to stop or to get back to speed, s, and the way it covers in it, mm.
const BOAT_SPEED: f64 = 40.0;
const BRAKE_SECS: f64 = 2.0;
const BRAKE_MM: f64 = BOAT_SPEED * BRAKE_SECS / 2.0;
/// How far outside the tank its centre is at the two ends of its run, mm. Further on the left: its shade leans right.
const BOAT_LEFT: f64 = 210.0;
const BOAT_RIGHT: f64 = 80.0;
/// The anchor goes down and comes up at this speed, mm/s.
const ANCHOR_SPEED: f64 = 60.0;

/// The boat at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoatAt {
    /// The middle of the hull.
    pub x: f64,
    /// The anchor's lowest point, from leaving the hull until it is back.
    pub anchor: Option<V2>,
    /// Steps since it touched the floor, while it lies there.
    pub landed: Option<u64>,
}

/// The stop of a boat that anchors.
struct Stop {
    anchor: Anchor,
    /// Way covered from the start of the run, mm.
    way: f64,
    /// Step of the visit at which the boat stands and the anchor leaves it.
    at: u64,
    /// Steps the anchor takes one way, and from leaving the hull to being back.
    down: u64,
    total: u64,
    /// From the surface to where it lies, mm.
    depth: f64,
}

/// Whole steps the boat takes for `mm` at full speed.
fn boat_steps_for(mm: f64) -> u64 {
    (mm / (BOAT_SPEED * DT)).ceil().max(0.0) as u64
}

/// Mm of the whole run.
fn boat_travel(terrain: &Terrain) -> f64 {
    terrain.x_max - terrain.x_min + BOAT_LEFT + BOAT_RIGHT
}

fn stop_of(visit: &Visit, terrain: &Terrain) -> Option<Stop> {
    let Detail::Boat { anchor: Some(anchor) } = visit.detail else { return None };
    let low = terrain.ground_range(anchor.x - ANCHOR_W / 2.0, anchor.x + ANCHOR_W / 2.0)?.1;
    let depth = (low - terrain.surface).max(0.0);
    let way = if visit.left_to_right { anchor.x - BOW - (terrain.x_min - BOAT_LEFT) } else { terrain.x_max + BOAT_RIGHT - (anchor.x + BOW) };
    let down = (depth / (ANCHOR_SPEED * DT)).ceil() as u64;
    Some(Stop { anchor, way, at: boat_steps_for(way + BRAKE_MM), down, total: down.saturating_mul(2).saturating_add(anchor.stay), depth })
}

/// Steps from the first position of the visit's boat to its last.
pub(super) fn boat_steps(visit: &Visit, terrain: &Terrain) -> u64 {
    let travel = boat_travel(terrain);
    match stop_of(visit, terrain) {
        None => boat_steps_for(travel),
        // Standing, then away: the two seconds of getting up to speed cover as much as one second of it.
        Some(s) => s.at.saturating_add(s.total).saturating_add(boat_steps_for(travel - s.way + BRAKE_MM)),
    }
}

/// The first and last step of the segment at which the anchor is out of the hull.
pub fn anchor_window(visit: &Visit, terrain: &Terrain) -> Option<(u64, u64)> {
    let s = stop_of(visit, terrain)?;
    let leaves = visit.start_step.saturating_add(s.at);
    Some((leaves.saturating_add(1), leaves.saturating_add(s.total)))
}

/// Where the visit's boat is at `local_step`; None outside its run and for other kinds.
pub fn boat_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<BoatAt> {
    let k = local_step.checked_sub(visit.start_step)?;
    if visit.kind != VisitorKind::Boat || k > boat_steps(visit, terrain) {
        return None;
    }
    let travel = boat_travel(terrain);
    let t = k as f64 * DT;
    let x_of = |way: f64| if visit.left_to_right { terrain.x_min - BOAT_LEFT + way } else { terrain.x_max + BOAT_RIGHT - way };
    let sailing = |way: f64| Some(BoatAt { x: x_of(way.min(travel)), anchor: None, landed: None });
    let Some(s) = stop_of(visit, terrain) else { return sailing(BOAT_SPEED * t) };
    let slowing = BOAT_SPEED / (2.0 * BRAKE_SECS);
    if k < s.at {
        // Time at which it starts to brake.
        let from = (s.way - BRAKE_MM) / BOAT_SPEED;
        let b = (t - from).clamp(0.0, BRAKE_SECS);
        return sailing(BOAT_SPEED * t.min(from + b) - slowing * b * b);
    }
    let out = k - s.at;
    // At `out` 0 it has only just arrived, and the anchor is still in the hull.
    if out <= s.total {
        let steps = out.min(s.total - out);
        let y = terrain.surface + (ANCHOR_SPEED * DT * steps as f64).min(s.depth);
        let landed = out.checked_sub(s.down).filter(|&l| l < s.anchor.stay);
        // From the column, so that the anchor hangs right under its place at the bow.
        let x = if visit.left_to_right { s.anchor.x - BOW } else { s.anchor.x + BOW };
        return Some(BoatAt { x, anchor: (out > 0).then(|| V2::new(s.anchor.x, y)), landed });
    }
    let t = (out - s.total) as f64 * DT;
    let b = t.min(BRAKE_SECS);
    sailing(s.way + slowing * b * b + BOAT_SPEED * (t - b))
}

/// The dolphins' dive: a line down at `DIVE_ANGLE`, a loop of `LOOP_R` round a centre `LOOP_DEPTH` under the surface
/// and a line up, joined as tangents, starting and ending `ABOVE` mm of path over the surface.
const DIVE_ANGLE: f64 = 55.0 * PI / 180.0;
const LOOP_R: f64 = 45.0;
const LOOP_DEPTH: f64 = 79.0;
const ABOVE: f64 = 34.0;
const DOLPHIN_SPEED: f64 = 150.0;
/// Steps of one dive (693 mm of path), between the starts of two dives, and of one dolphin behind the next.
const DIVE_STEPS: u64 = 139;
const DIVE_EVERY: u64 = 195;
const FOLLOW: u64 = 18;
/// Steps the bubbles stay after the last dolphin is out.
const DOLPHIN_TRAIL: u64 = 75;
pub(super) const DOLPHIN_VISIT_STEPS: u64 = 2 * DIVE_EVERY + 2 * FOLLOW + DIVE_STEPS + DOLPHIN_TRAIL;

/// A dolphin at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DolphinAt {
    /// The middle of the body.
    pub pos: V2,
    /// Radians from level in the direction of travel, positive nose down, within -PI..=PI.
    pub heading: f64,
}

/// `d` mm along the path of a dive: (mm ahead of its centre, mm under the surface, heading).
fn dive_path(d: f64) -> (f64, f64, f64) {
    let (sin, cos) = DIVE_ANGLE.sin_cos();
    // Where the first line meets the loop, and its length under water.
    let (join_x, join_depth) = (LOOP_R * sin, LOOP_DEPTH + LOOP_R * cos);
    let line = join_depth / sin;
    let turn = TAU + 2.0 * DIVE_ANGLE;
    let total = 2.0 * (ABOVE + line) + LOOP_R * turn;
    let d = d.min(total) - ABOVE;
    if d < line {
        (-join_x - (line - d) * cos, d * sin, DIVE_ANGLE)
    } else if d < line + LOOP_R * turn {
        let a = DIVE_ANGLE - (d - line) / LOOP_R;
        let (s, c) = a.sin_cos();
        (-LOOP_R * s, LOOP_DEPTH + LOOP_R * c, s.atan2(c))
    } else {
        let out = d - line - LOOP_R * turn;
        (join_x + out * cos, join_depth - out * sin, -DIVE_ANGLE)
    }
}

/// The steps of the segment at which the three dives start.
pub fn dive_starts(visit: &Visit) -> [u64; 3] {
    std::array::from_fn(|k| visit.start_step.saturating_add(DIVE_EVERY * k as u64))
}

/// Where dolphin `i` (0..3) of the visit is at `local_step`; None when it is not in a dive.
pub fn dolphin_at(visit: &Visit, terrain: &Terrain, local_step: u64, i: usize) -> Option<DolphinAt> {
    let Detail::Dolphins { cx } = visit.detail else { return None };
    if i >= 3 {
        return None;
    }
    let k = local_step.checked_sub(visit.start_step)?.checked_sub(FOLLOW * i as u64)?;
    let (cx, n) = (*cx.get(usize::try_from(k / DIVE_EVERY).ok()?)?, k % DIVE_EVERY);
    if n > DIVE_STEPS {
        return None;
    }
    let (ahead, depth, heading) = dive_path(DOLPHIN_SPEED * DT * n as f64);
    let x = if visit.left_to_right { cx + ahead } else { cx - ahead };
    Some(DolphinAt { pos: V2::new(x, terrain.surface + depth), heading })
}

/// The diver swims at this speed, mm/s, braking to stand or getting up to speed over `DIVER_RAMP` s, in which he covers
/// `DIVER_RAMP_MM`; his run starts and ends this far along his line above the surface, mm.
const DIVER_SPEED: f64 = 45.0;
const DIVER_RAMP: f64 = 1.0;
const DIVER_RAMP_MM: f64 = DIVER_SPEED * DIVER_RAMP / 2.0;
const DIVER_ABOVE: f64 = 20.0;
/// What he does where he hovers, in steps from his arrival: turns upright within `UPRIGHT`, is steady at `STEADY`, has
/// the lid up at `OPENED`, starts to close it at `CLOSING`, has it shut at `SHUT` and has turned to his way out at
/// `TURNED`.
const UPRIGHT: u64 = 36;
const STEADY: u64 = 45;
const LID_MOVE: u64 = 18;
const OPENED: u64 = STEADY + LID_MOVE;
const CLOSING: u64 = OPENED + 150;
const SHUT: u64 = CLOSING + LID_MOVE;
const TURNED: u64 = SHUT + 15;
/// The lid's rows when open.
const LID_ROWS: u64 = 4;
/// Steps his last bubbles stay after he is gone.
const DIVER_TRAIL: u64 = 60;

/// The diver at a step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiverAt {
    /// The middle of the body.
    pub pos: V2,
    /// Radians from level the way he faces, positive nose down.
    pub heading: f64,
    pub faces_right: bool,
    /// He stands at the chest.
    pub working: bool,
    /// Rows the lid is raised, 0..=4.
    pub lid: i32,
    pub glint: bool,
}

/// The diver's run: his two lines and when they happen.
struct Run {
    enter: V2,
    hover: V2,
    leave: V2,
    /// Length of the way in and of the way out, mm, the part above the surface included.
    in_mm: f64,
    out_mm: f64,
    /// Step of the visit at which he stands, and steps from leaving the chest to the end of his way out.
    stands: u64,
    out_steps: u64,
}

fn run_of(visit: &Visit) -> Option<Run> {
    let Detail::Diver { enter, hover, leave, .. } = visit.detail else { return None };
    let in_mm = (hover - enter).len() + DIVER_ABOVE;
    let out_mm = (leave - hover).len() + DIVER_ABOVE;
    // One ramp and the rest at full speed, either way.
    let steps = |mm: f64| (((mm - DIVER_RAMP_MM).max(0.0) / DIVER_SPEED + DIVER_RAMP) / DT).ceil() as u64;
    Some(Run { enter, hover, leave, in_mm, out_mm, stands: steps(in_mm), out_steps: steps(out_mm) })
}

impl Run {
    /// Steps from the start of the visit to the last one at which he is there.
    fn last(&self) -> u64 {
        self.stands.saturating_add(TURNED).saturating_add(self.out_steps)
    }
}

/// Steps of the diver's visit, his last bubbles included.
pub(super) fn diver_steps(visit: &Visit) -> u64 {
    run_of(visit).map_or(0, |r| r.last().saturating_add(DIVER_TRAIL))
}

/// Radians from level of the way `v` goes, whichever side it is to; positive down.
fn pitch(v: V2) -> f64 {
    v.y.atan2(v.x.abs())
}

/// Where the visit's diver is at `local_step`; None outside his run and for other kinds.
pub fn diver_at(visit: &Visit, _terrain: &Terrain, local_step: u64) -> Option<DiverAt> {
    let r = run_of(visit)?;
    let k = local_step.checked_sub(visit.start_step)?;
    if k > r.last() {
        return None;
    }
    let along = |from: V2, to: V2| (to - from) * (1.0 / (to - from).len());
    let (way_in, way_out) = (along(r.enter, r.hover), along(r.hover, r.leave));
    let at = |pos: V2, heading: f64, faces_right: bool| DiverAt { pos, heading, faces_right, working: false, lid: 0, glint: false };
    let Some(w) = k.checked_sub(r.stands) else {
        let t = k as f64 * DT;
        let cruise = (r.in_mm - DIVER_RAMP_MM) / DIVER_SPEED;
        let b = (t - cruise).clamp(0.0, DIVER_RAMP);
        let way = DIVER_SPEED * t.min(cruise + b) - DIVER_RAMP_MM * (b / DIVER_RAMP) * (b / DIVER_RAMP);
        return Some(at(r.hover - way_in * (r.in_mm - way), pitch(way_in), visit.left_to_right));
    };
    // He goes back the way he came when his way out leads to the side he entered from.
    let back = (r.leave.x - r.hover.x) * if visit.left_to_right { 1.0 } else { -1.0 } < 0.0;
    let faces_out = visit.left_to_right != back;
    let upright = -PI / 2.0;
    let turn = |from: f64, to: f64, k: u64, of: u64| from + (to - from) * (k.min(of) as f64 / of as f64);
    if w <= SHUT {
        let rows = |k: u64| (LID_ROWS * k).div_ceil(LID_MOVE) as i32;
        let lid = if w <= STEADY {
            0
        } else if w <= OPENED {
            rows(w - STEADY)
        } else if w <= CLOSING {
            LID_ROWS as i32
        } else {
            rows(SHUT - w)
        };
        let heading = turn(pitch(way_in), upright, w, UPRIGHT);
        return Some(DiverAt { working: true, lid, glint: w > OPENED && w <= CLOSING, ..at(r.hover, heading, visit.left_to_right) });
    }
    if w <= TURNED {
        return Some(at(r.hover, turn(upright, pitch(way_out), w - SHUT, TURNED - SHUT), faces_out));
    }
    let t = (w - TURNED) as f64 * DT;
    let b = t.min(DIVER_RAMP);
    let way = DIVER_RAMP_MM * (b / DIVER_RAMP) * (b / DIVER_RAMP) + DIVER_SPEED * (t - b);
    Some(at(r.hover + way_out * way.min(r.out_mm), pitch(way_out), faces_out))
}

/// First and last step of the segment at which the diver holds the lid open (`lid` > 0).
pub fn lid_window(visit: &Visit, _terrain: &Terrain) -> Option<(u64, u64)> {
    let stands = visit.start_step.saturating_add(run_of(visit)?.stands);
    Some((stands.saturating_add(STEADY + 1), stands.saturating_add(SHUT - 1)))
}
