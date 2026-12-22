//! The floor the scene's things stand on: shown stretches per screen minus what was reserved.
//! Pieces, bottom animals, anemones and the reef all draw from one plan so they never collide.
use super::place::Scene;
use crate::rng::Rng;
use crate::terrain::Terrain;
use crate::world::World;

/// Floor left over beside a piece is wasted unless it is a mere seam or wide enough for
/// a reef cluster with its clear floor on both sides, mm.
const SEAM: f64 = 25.0;
const CLUSTER_ROOM: f64 = 78.0;
/// Candidate positions are tried this far apart, mm.
const SCAN_STEP: f64 = 3.0;
/// Stretches wider than this are a broken world.
const MAX_SCAN: f64 = 50_000.0;

/// Floor the scene's things already stand on, grown a little: anemones are 25 mm wide; the eel colony's outer eels
/// lean out a few mm.
const ANEMONE_HALF: f64 = 12.5;
const EEL_PAD: f64 = 4.0;
/// Slots this close are one place.
const SAME_X: f64 = 1e-6;

/// `FloorPlan::slots` without its repeats, left to right: it offers a position once from its scan and again when that
/// position is flush against something, which would weigh the draw. Done here, not in `slots`: the pieces and the reef
/// draw from it too, and their draws are the old tank.
pub(super) fn distinct(mut xs: Vec<f64>) -> Vec<f64> {
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|b, a| (*a - *b).abs() < SAME_X);
    xs
}

/// A run of floor that one screen both owns and shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Index into `world.screens`.
    pub screen: usize,
    pub x0: f64,
    pub x1: f64,
}

/// The floor still free for things to stand on: shown stretches per screen, minus what was reserved.
/// Pieces, bottom animals, anemones and the reef all draw from one plan so they never collide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FloorPlan {
    stretches: Vec<Stretch>,
    reserved: Vec<(f64, f64)>,
}

impl FloorPlan {
    pub fn new(world: &World, terrain: &Terrain) -> FloorPlan {
        let mut stretches = Vec::new();
        for (i, s) in world.screens.iter().enumerate().filter(|(_, s)| !s.mirror) {
            let v = s.visible;
            let ok = [v.x, v.y, v.w, v.h].iter().all(|a| a.is_finite()) && v.w > 0.0 && v.w <= MAX_SCAN;
            if !ok {
                continue;
            }
            let floor = v.bottom() - crate::world::GROUND_MM;
            let owns = |x: f64| terrain.shown(x) && (world.floor(x) - floor).abs() < 1e-6;
            let mut start: Option<f64> = None;
            let mut x = v.x;
            while x < v.right() {
                let (a, b) = (x, (x + 1.0).min(v.right()));
                if owns((a + b) / 2.0) {
                    start.get_or_insert(a);
                } else if let Some(st) = start.take() {
                    stretches.push(Stretch { screen: i, x0: st, x1: a });
                }
                x += 1.0;
            }
            if let Some(st) = start {
                stretches.push(Stretch { screen: i, x0: st, x1: v.right() });
            }
        }
        stretches.retain(|s| s.x1 - s.x0 > 1.0);
        FloorPlan { stretches, reserved: Vec::new() }
    }

    /// Indices of screens that still have a stretch, ascending.
    pub fn screens(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.stretches.iter().map(|s| s.screen).collect();
        v.dedup();
        v
    }

    /// The same floor with only `reserved` taken: for a thing that may stand in front of what is
    /// otherwise reserved (the crab walking before a wreck).
    pub(super) fn restricted(&self, reserved: Vec<(f64, f64)>) -> FloorPlan {
        FloorPlan { stretches: self.stretches.clone(), reserved }
    }

    /// The screen of the stretch that holds all of [x0, x1], reserved or not; None when no single stretch does.
    pub(super) fn screen_of(&self, x0: f64, x1: f64) -> Option<usize> {
        self.stretches.iter().find(|s| x0 >= s.x0 - 1e-9 && x1 <= s.x1 + 1e-9).map(|s| s.screen)
    }

    pub fn reserve(&mut self, x0: f64, x1: f64) {
        if x0.is_finite() && x1.is_finite() && x1 > x0 {
            self.reserved.push((x0, x1));
        }
    }

    /// Reserves what the scene already stands on: pieces, reef clusters, anemones, eel colony and crab path.
    pub(super) fn reserve_scene(&mut self, scene: &Scene) {
        for p in &scene.pieces {
            let (a, b) = p.span();
            self.reserve(a, b);
        }
        for &(a, b) in &scene.clusters {
            self.reserve(a, b);
        }
        for &a in &scene.anemones {
            self.reserve(a - ANEMONE_HALF, a + ANEMONE_HALF);
        }
        if let (Some(lo), Some(hi)) = (scene.eels.iter().copied().reduce(f64::min), scene.eels.iter().copied().reduce(f64::max)) {
            self.reserve(lo - EEL_PAD, hi + EEL_PAD);
        }
        if let Some((a, b)) = scene.crab {
            self.reserve(a, b);
        }
    }

    fn blocked(&self, x0: f64, x1: f64, gap: f64) -> bool {
        self.reserved.iter().any(|&(a, b)| a < x1 + gap && b > x0 - gap)
    }

    /// Total width of shown floor not reserved, mm.
    pub fn free_width(&self) -> f64 {
        self.free_width_on(None)
    }

    /// Free width on one screen (all screens when None), mm.
    pub fn free_width_on(&self, screen: Option<usize>) -> f64 {
        let mut total = 0.0;
        for st in self.stretches.iter().filter(|s| screen.is_none_or(|k| k == s.screen)) {
            let mut cuts: Vec<(f64, f64)> = self.reserved.iter().map(|&(a, b)| (a.max(st.x0), b.min(st.x1))).filter(|c| c.1 > c.0).collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut covered = 0.0;
            let mut end = st.x0;
            for (a, b) in cuts {
                let a = a.max(end);
                if b > a {
                    covered += b - a;
                    end = b;
                }
            }
            total += st.x1 - st.x0 - covered;
        }
        total
    }

    /// Every left edge where [x, x+width] lies in one free stretch (of `screen`, when given), keeps
    /// `gap` from anything reserved and passes `ok(x0, x1)`; scanned every few mm, plus the exact
    /// positions flush against a stretch end or a reserved span, so tight packing is possible.
    pub fn slots(&self, width: f64, gap: f64, screen: Option<usize>, ok: &dyn Fn(f64, f64) -> bool) -> Vec<f64> {
        let mut out = Vec::new();
        if !(width > 0.0) {
            return out;
        }
        for st in self.stretches.iter().filter(|s| screen.is_none_or(|k| k == s.screen)) {
            let last = st.x1 - width;
            let mut cands = Vec::new();
            let mut x = st.x0;
            while x <= last + 1e-9 {
                cands.push(x);
                x += SCAN_STEP;
            }
            // The stretch's far end is always a candidate, whatever the step.
            cands.push(last);
            for &(a, b) in &self.reserved {
                cands.push(b + gap);
                cands.push(a - gap - width);
            }
            let mut flush: Vec<f64> = cands.split_off(cands.len() - 1 - 2 * self.reserved.len());
            flush.retain(|&x| x >= st.x0 && x <= last + 1e-9);
            cands.extend(flush);
            for x in cands {
                if !self.blocked(x, x + width, gap) && ok(x, x + width) {
                    out.push(x);
                }
            }
        }
        out
    }

    /// Free floor left and right of [x0, x0 + width], up to the next reserved span or the end of
    /// its stretch, mm.
    fn leftovers(&self, x0: f64, width: f64) -> (f64, f64) {
        let x1 = x0 + width;
        let (mut left, mut right) = (f64::INFINITY, f64::INFINITY);
        for st in self.stretches.iter().filter(|s| x0 >= s.x0 - 1e-9 && x1 <= s.x1 + 1e-9) {
            left = left.min(x0 - st.x0);
            right = right.min(st.x1 - x1);
        }
        for &(a, b) in &self.reserved {
            if b <= x0 + 1e-9 {
                left = left.min(x0 - b);
            }
            if a >= x1 - 1e-9 {
                right = right.min(a - x1);
            }
        }
        (left, right)
    }

    /// The slots that leave no useless sliver of floor at either side; all of them when none does.
    pub(super) fn tidy(&self, slots: Vec<f64>, width: f64) -> Vec<f64> {
        let fine = |gap: f64| gap <= SEAM || gap >= CLUSTER_ROOM;
        let good: Vec<f64> = slots.iter().copied().filter(|&x| matches!(self.leftovers(x, width), (l, r) if fine(l) && fine(r))).collect();
        if good.is_empty() { slots } else { good }
    }

    /// Picks one of `slots` by seed and reserves it. Returns the footprint centre.
    pub(super) fn take_from(&mut self, slots: &[f64], width: f64, rng: &mut Rng) -> Option<f64> {
        if slots.is_empty() {
            return None;
        }
        let x0 = slots[(rng.next_u64() % slots.len() as u64) as usize];
        self.reserve(x0, x0 + width);
        Some(x0 + width / 2.0)
    }

    /// Like `take_from` over every slot, but only among the slots flush against a stretch end or a reserved span (the
    /// seed still picks which), so small things never split the floor the reef needs.
    pub fn take_packed(&mut self, width: f64, gap: f64, screen: Option<usize>, rng: &mut Rng, ok: &dyn Fn(f64, f64) -> bool) -> Option<f64> {
        let slots = self.slots(width, gap, screen, ok);
        let edge = |x: f64| -> f64 {
            let mut d = f64::INFINITY;
            for st in self.stretches.iter().filter(|s| x >= s.x0 - 1e-9 && x + width <= s.x1 + 1e-9) {
                d = d.min(x - st.x0).min(st.x1 - x - width);
            }
            for &(a, b) in &self.reserved {
                d = d.min((x - gap - b).abs()).min((a - gap - x - width).abs());
            }
            d
        };
        let best = slots.iter().map(|&x| edge(x)).fold(f64::INFINITY, f64::min);
        let flush: Vec<f64> = slots.into_iter().filter(|&x| edge(x) <= best + 1e-6).collect();
        self.take_from(&flush, width, rng)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::testkit::world_of;

    #[test]
    fn floor_plan_takes_reserves_and_counts_free_width() {
        let w = world_of("docked");
        let t = Terrain::new(&w, 1);
        let mut plan = FloorPlan::new(&w, &t);
        // The right external owns its floor only outside the laptop's span (734..1090 is the laptop's).
        let ext2: Vec<&Stretch> = plan.stretches.iter().filter(|s| s.screen == 1).collect();
        assert!(ext2.iter().all(|s| s.x1 <= 734.0 + 1.0 || s.x0 >= 1090.0 - 1.0), "{ext2:?}");
        let before = plan.free_width();
        assert!(before > 1000.0);
        let mut rng = Rng::new(3);
        let slots = plan.slots(100.0, 0.0, Some(0), &|_, _| true);
        let c = plan.take_from(&slots, 100.0, &mut rng).unwrap();
        assert!((plan.free_width() - (before - 100.0)).abs() < 1e-6);
        // The reserved span is never offered again, and a gap keeps clear of it.
        for x in plan.slots(50.0, 10.0, Some(0), &|_, _| true) {
            assert!(x + 50.0 + 10.0 <= c - 50.0 || x - 10.0 >= c + 50.0, "{x} vs {c}");
        }
        let none = plan.slots(100.0, 0.0, Some(0), &|_, _| false);
        assert!(plan.take_from(&none, 100.0, &mut rng).is_none());
        plan.reserve(f64::NAN, 5.0);
        assert!((plan.free_width() - (before - 100.0)).abs() < 1e-6);
    }
}
