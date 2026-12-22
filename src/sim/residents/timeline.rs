//! When residents do their special thing: gap-separated behaviour windows, and walks made of legs. Pure functions of
//! an RNG stream and a step; nothing here reads the scene.
use super::super::{SEGMENT_STEPS, STEP_HZ};
use crate::calendar::Window;
use crate::geom::V2;
use crate::rng::Rng;

/// No behaviour starts in a segment's first 20 s, and every one is over 30 s before the scene changes (spec 1).
pub const FIRST_STEP: u64 = 20 * STEP_HZ;
pub const LAST_STEP: u64 = SEGMENT_STEPS - 30 * STEP_HZ;

/// Seconds to whole steps, rounded.
pub fn steps(secs: f64) -> u64 {
    (secs * STEP_HZ as f64).round().max(0.0) as u64
}

/// Windows of length uniform in `len_s` separated by gaps uniform in `gap_s` (seconds), the first gap measured from
/// `FIRST_STEP`; every window ends by `LAST_STEP`. Draws exactly two numbers per slot (gap, length) whether or not
/// the slot fits; there are ceil(span / (gap_s.0 + len_s.0)) slots, so the cap never ends the list early.
pub fn windows(rng: &mut Rng, gap_s: (f64, f64), len_s: (f64, f64)) -> Vec<Window> {
    let span = (LAST_STEP - FIRST_STEP) as f64 / STEP_HZ as f64;
    let least = (gap_s.0 + len_s.0).max(1.0);
    let slots = (span / least).ceil() as usize;
    let mut out = Vec::new();
    let mut at = FIRST_STEP;
    for _ in 0..slots {
        let gap = steps(rng.range(gap_s.0, gap_s.1));
        let len = steps(rng.range(len_s.0, len_s.1)).max(1);
        let start = at + gap;
        let end = start + len;
        if end <= LAST_STEP {
            out.push(Window { start_step: start, end_step: end });
        }
        at = end;
    }
    out
}

/// One straight move (or a pause, when `from == to`) from `start_step` to `end_step`, end exclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub start_step: u64,
    pub end_step: u64,
    pub from: V2,
    pub to: V2,
}

impl Leg {
    /// A walk from `from` to `to` at `speed` mm/s starting at `start_step` (at least one step long).
    pub fn walk(start_step: u64, from: V2, to: V2, speed: f64) -> Leg {
        let n = ((to - from).len() / speed * STEP_HZ as f64).ceil().max(1.0) as u64;
        Leg { start_step, end_step: start_step + n, from, to }
    }

    /// Standing at `at` for `n` steps.
    pub fn pause(start_step: u64, at: V2, n: u64) -> Leg {
        Leg { start_step, end_step: start_step + n.max(1), from: at, to: at }
    }

    /// This leg moved later by `by` steps.
    pub fn shifted(self, by: u64) -> Leg {
        Leg { start_step: self.start_step + by, end_step: self.end_step + by, ..self }
    }
}

/// Where a walk made of contiguous `legs` (ascending by start) is at `step`: None before the first leg, the last
/// leg's end after the last one. Binary search, so a long walk costs nothing per frame.
pub fn leg_at(legs: &[Leg], step: u64) -> Option<V2> {
    let i = legs.partition_point(|l| l.start_step <= step);
    let l = legs.get(i.checked_sub(1)?)?;
    let len = l.end_step.saturating_sub(l.start_step);
    let t = if len == 0 { 1.0 } else { ((step - l.start_step) as f64 / len as f64).min(1.0) };
    Some(l.from + (l.to - l.from) * t)
}

/// Where a walk is, which way it faces (-1 or 1) and whether it is moving sideways.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub pos: V2,
    pub dir: f64,
    pub walking: bool,
}

/// `leg_at` with the way the walker faces: the way of the leg it is on, or while it stands (or climbs) the way it last
/// walked, or before its first walk the way it will.
pub fn walk_at(legs: &[Leg], step: u64) -> Option<Walk> {
    let pos = leg_at(legs, step)?;
    let i = legs.partition_point(|l| l.start_step <= step).checked_sub(1)?;
    let way = |l: &Leg| (l.to.x != l.from.x).then(|| (l.to.x - l.from.x).signum());
    let walking = legs.get(i).is_some_and(|l| way(l).is_some() && step < l.end_step);
    let dir = legs.iter().take(i + 1).rev().find_map(way).or_else(|| legs.iter().skip(i + 1).find_map(way)).unwrap_or(1.0);
    Some(Walk { pos, dir, walking })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::mix;

    #[test]
    fn windows_lie_inside_the_segment_apart_and_draw_two_numbers_a_slot() {
        for seed in 0..200u64 {
            for (gap, len) in [((60.0, 180.0), (40.0, 90.0)), ((240.0, 600.0), (3.0, 3.0)), ((300.0, 720.0), (15.0, 30.0)), ((60.0, 180.0), (4.0, 8.0))] {
                let mut rng = Rng::new(mix(seed, 1));
                let ws = windows(&mut rng, gap, len);
                assert!(!ws.is_empty(), "seed {seed} {gap:?} {len:?}");
                let mut prev = FIRST_STEP;
                for w in &ws {
                    assert!(w.start_step >= prev + steps(gap.0) && w.end_step <= LAST_STEP, "seed {seed}: {w:?}");
                    let l = w.end_step - w.start_step;
                    assert!(l >= steps(len.0) && l <= steps(len.1), "seed {seed}: {w:?}");
                    prev = w.end_step;
                }
                // The stream after the windows is the same whatever was drawn: 2 numbers per slot.
                let slots = (((LAST_STEP - FIRST_STEP) as f64 / STEP_HZ as f64) / (gap.0 + len.0)).ceil() as usize;
                let mut check = Rng::new(mix(seed, 1));
                for _ in 0..2 * slots {
                    check.next_u64();
                }
                assert_eq!(rng.next_u64(), check.next_u64());
            }
        }
    }

    #[test]
    fn a_walk_is_continuous_and_holds_its_end() {
        let a = V2::new(10.0, 5.0);
        let b = V2::new(40.0, 5.0);
        let legs = [Leg::walk(100, a, b, 3.0), Leg::pause(400, b, 30), Leg::walk(430, b, a, 3.0)];
        assert_eq!(legs[0].end_step, 400);
        assert_eq!(leg_at(&legs, 99), None);
        assert_eq!(leg_at(&legs, 100), Some(a));
        assert_eq!(leg_at(&legs, 400), Some(b));
        assert_eq!(leg_at(&legs, 10_000), Some(a));
        let mut prev = a;
        for s in 100..800 {
            let p = leg_at(&legs, s).unwrap();
            assert!((p - prev).len() <= 0.1 + 1e-9, "step {s}");
            prev = p;
        }
    }

    #[test]
    fn a_walker_faces_the_way_it_goes_or_last_went() {
        let (a, b, up) = (V2::new(10.0, 5.0), V2::new(40.0, 5.0), V2::new(10.0, 0.0));
        let legs = [Leg::walk(0, up, a, 3.0), Leg::walk(50, a, b, 3.0), Leg::pause(350, b, 30), Leg::walk(380, b, a, 3.0)];
        let at = |s| walk_at(&legs, s).map(|w| (w.dir, w.walking));
        assert_eq!([0, 60, 360, 400, 5000].map(at), [Some((1.0, false)), Some((1.0, true)), Some((1.0, false)), Some((-1.0, true)), Some((-1.0, false))]);
        assert_eq!(walk_at(&[], 5), None);
        assert_eq!(walk_at(&legs[2..3], 360).map(|w| w.dir), Some(1.0));
        // Standing before a first walk that goes left, it already faces left.
        assert_eq!(walk_at(&legs[2..], 360).map(|w| (w.dir, w.walking)), Some((-1.0, false)));
    }
}
