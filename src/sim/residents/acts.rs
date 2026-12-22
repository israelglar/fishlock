//! What a floor walker is doing at a step (spec 2.1, 2.2, 2.6): pure functions of its plan and the step, in mm, so the
//! renderer only has to draw. No state: a saver that starts mid-glide shows the same frame as one that ran all along.
use super::super::STEP_HZ;
use super::place::SWAP_SECS;
use super::timeline::{walk_at, Walk};
use super::{Crawl, Flounder, Hermit, Leg};
use crate::geom::V2;
use crate::noise::smoothstep;

/// The flounder's glide: this fast on average, at least this long, this high at its middle, mm/s, steps, mm.
const GLIDE_SPEED: f64 = 90.0;
const GLIDE_MIN: u64 = 2 * STEP_HZ;
const GLIDE_UP: f64 = 18.0;
/// A puff of sand lasts 1.2 s: one where it lifts off, one where it settles.
pub const PUFF_STEPS: u64 = 36;

/// Where the flounder is: at `x`, `up` mm over the ground, facing `dir` (-1 or 1); `gliding` or buried to the eyes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlounderAt {
    pub x: f64,
    pub up: f64,
    pub dir: f64,
    pub gliding: bool,
}

/// Steps a glide over `dist` mm takes.
pub fn glide_steps(dist: f64) -> u64 {
    ((dist.abs() / GLIDE_SPEED * STEP_HZ as f64).ceil() as u64).max(GLIDE_MIN)
}

impl Flounder {
    /// The last move that has started by `step`: its start, its ends (mm) and how many steps it takes.
    fn last_move(&self, step: u64) -> Option<(u64, f64, f64, u64)> {
        let m = self.moves.get(self.moves.partition_point(|m| m.start_step <= step).checked_sub(1)?)?;
        let (a, b) = (*self.spots.get(usize::from(m.from))?, *self.spots.get(usize::from(m.to))?);
        Some((m.start_step, a, b, glide_steps(b - a)))
    }

    /// Where it is at `step`; None only for a plan without spots.
    pub fn at(&self, step: u64) -> Option<FlounderAt> {
        let Some((s, a, b, n)) = self.last_move(step) else {
            return self.spots.first().map(|&x| FlounderAt { x, up: 0.0, dir: 1.0, gliding: false });
        };
        let dir = if b < a { -1.0 } else { 1.0 };
        if step >= s + n {
            return Some(FlounderAt { x: b, up: 0.0, dir, gliding: false });
        }
        let t = (step - s) as f64 / n as f64;
        Some(FlounderAt { x: a + (b - a) * smoothstep(t), up: GLIDE_UP * (std::f64::consts::PI * t).sin(), dir, gliding: true })
    }

    /// The puffs in the water at `step`: (x, steps since it burst, a key of its own for its grains).
    pub fn puffs(&self, step: u64) -> [Option<(f64, u64, u64)>; 2] {
        let Some((s, a, b, n)) = self.last_move(step) else { return [None; 2] };
        let puff = |x: f64, from: u64| step.checked_sub(from).filter(|&k| k < PUFF_STEPS).map(|k| (x, k, from));
        [puff(a, s), puff(b, s + n)]
    }
}

/// The shell swap (`SWAP_SECS`): from these steps on the hermit is out of its old shell, in the new one, and
/// walking back past the old one. The new shell lay `SPARE_SIDE` mm beyond `spare_x`, away from its walking zone.
const SWAP_OUT: u64 = STEP_HZ;
const SWAP_IN: u64 = 3 * STEP_HZ;
const SWAP_BACK: u64 = 4 * STEP_HZ;
pub(crate) const SWAP_END: u64 = (SWAP_SECS * STEP_HZ as f64) as u64;
pub const SPARE_SIDE: f64 = 11.8;

/// Where the hermit crab is: `wears` shell 0 or 1, or None while it is out; `lying` are the empty shells (x, kind).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HermitAt {
    pub x: f64,
    pub dir: f64,
    pub walking: bool,
    pub wears: Option<u8>,
    pub lying: [Option<(f64, u8)>; 2],
}

impl Hermit {
    /// From its walking zone to the spare shell: -1 or 1. It faces this way when it leaves one shell and takes the other.
    pub fn away(&self) -> f64 {
        if self.spare_x < (self.x0 + self.x1) / 2.0 { -1.0 } else { 1.0 }
    }

    pub fn at(&self, step: u64) -> Option<HermitAt> {
        let Walk { pos, dir, walking } = walk_at(&self.legs, step)?;
        let away = self.away();
        let (here, beside) = (self.spare_x, self.spare_x + away * SPARE_SIDE);
        let (old, new) = (Some((here, 0)), Some((beside, 1)));
        let at = |x, dir, walking, wears, lying| Some(HermitAt { x, dir, walking, wears, lying });
        let Some(k) = self.swap.and_then(|s| step.checked_sub(s)) else {
            return at(pos.x, dir, walking, Some(0), [new, None]);
        };
        let between = |a: f64, b: f64, from: u64, to: u64| a + (b - a) * (k - from) as f64 / (to - from) as f64;
        match k {
            _ if k < SWAP_OUT => at(here, away, false, Some(0), [new, None]),
            _ if k < SWAP_IN => at(between(here, beside, SWAP_OUT, SWAP_IN), away, true, None, [old, new]),
            _ if k < SWAP_BACK => at(beside, away, false, Some(1), [old, None]),
            _ if k < SWAP_END => at(between(beside, here, SWAP_BACK, SWAP_END), -away, true, Some(1), [old, None]),
            _ => at(pos.x, dir, walking, Some(1), [old, None]),
        }
    }
}

/// The octopus's coats: its own in the den and against the den's piece, the sand's, the rock's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coat {
    Own,
    Sand,
    Rock,
}
/// It turns the rock's colour this near its flank, mm, at the crawl's speed; a change takes 3 steps of 20 (2 s).
const ROCK_NEAR: f64 = 10.0;
const COAT_STEP: u64 = 20;
/// It slides out of the den, and back into it, over 1.5 s.
const OUT_STEPS: u64 = 45;

/// Where the crawling octopus is. `climbing`: on the den's face (`pos.y` holds), else on the ground under `pos.x`.
/// `out`: how much of it is out of the den, 0..1. `coat`: thirds (1..=3) of the way from one coat to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrawlAt {
    pub pos: V2,
    pub dir: f64,
    pub walking: bool,
    pub climbing: bool,
    pub out: f64,
    pub coat: (Coat, Coat, u8),
}

impl Crawl {
    /// The step at which `leg`, along the den's piece, passes `sand_x`.
    fn on_sand(&self, leg: &Leg) -> u64 {
        let d = leg.to.x - leg.from.x;
        let t = if d == 0.0 { 1.0 } else { ((self.sand_x - leg.from.x) / d).clamp(0.0, 1.0) };
        leg.start_step + (t * leg.end_step.saturating_sub(leg.start_step) as f64).round() as u64
    }

    /// None outside the crawl (then the octopus is in its den).
    pub fn at(&self, step: u64) -> Option<CrawlAt> {
        // Down, along the piece, to the rock, the pause, back to the piece, along it, up (`place::crawl`).
        let [down, along, over, _, back, home, up] = self.legs.as_slice() else { return None };
        if step < down.start_step || step >= up.end_step {
            return None;
        }
        let Walk { pos, dir, walking } = walk_at(&self.legs, step)?;
        let k = (step - down.start_step + 1).min(up.end_step - step);
        let near = (ROCK_NEAR / super::place::CRAWL_SPEED * STEP_HZ as f64) as u64;
        // On open sand from where the piece leaves it (`sand_x`), which the hull does well inside its footprint.
        let changes = [
            (self.on_sand(along), Coat::Own, Coat::Sand),
            (over.end_step.saturating_sub(near), Coat::Sand, Coat::Rock),
            (back.start_step + near, Coat::Rock, Coat::Sand),
            (self.on_sand(home), Coat::Sand, Coat::Own),
        ];
        let coat = changes.iter().rev().find(|c| step >= c.0).map_or((Coat::Own, Coat::Own, 3), |&(s, a, b)| (a, b, ((step - s) / COAT_STEP + 1).min(3) as u8));
        let climbing = step < down.end_step || step >= up.start_step;
        Some(CrawlAt { pos, dir, walking: walking || climbing, climbing, out: (k as f64 / OUT_STEPS as f64).min(1.0), coat })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Move;
    use super::*;

    #[test]
    fn the_flounder_glides_low_between_its_spots_and_is_buried_otherwise() {
        let f = Flounder { spots: vec![100.0, 300.0], moves: vec![Move { start_step: 1000, from: 0, to: 1 }, Move { start_step: 9000, from: 1, to: 0 }] };
        assert_eq!((glide_steps(50.0), glide_steps(-200.0)), (60, 67));
        assert_eq!(f.at(999), Some(FlounderAt { x: 100.0, up: 0.0, dir: 1.0, gliding: false }));
        assert_eq!(f.at(1067), Some(FlounderAt { x: 300.0, up: 0.0, dir: 1.0, gliding: false }));
        assert_eq!(f.at(20_000), Some(FlounderAt { x: 100.0, up: 0.0, dir: -1.0, gliding: false }));
        let mut prev = f.at(999).unwrap();
        let mut top = 0.0f64;
        for step in 1000..1067 {
            let p = f.at(step).unwrap();
            assert!(p.gliding && p.x >= prev.x && p.x - prev.x < 5.0 && (0.0..=18.0).contains(&p.up), "step {step}: {p:?}");
            top = top.max(p.up);
            prev = p;
        }
        assert!(top > 17.9 && 300.0 - prev.x < 1.0, "peak {top}, last {prev:?}");
    }

    #[test]
    fn a_puff_bursts_at_each_end_of_a_glide_and_settles_in_1_2_s() {
        let f = Flounder { spots: vec![100.0, 300.0], moves: vec![Move { start_step: 1000, from: 0, to: 1 }] };
        assert_eq!(f.puffs(999), [None, None]);
        assert_eq!(f.puffs(1000), [Some((100.0, 0, 1000)), None]);
        assert_eq!(f.puffs(1036), [None, None]);
        assert_eq!(f.puffs(1067), [None, Some((300.0, 0, 1067))]);
        assert_eq!(f.puffs(1102), [None, Some((300.0, 35, 1067))]);
        assert_eq!(f.puffs(1103), [None, None]);
    }

    #[test]
    fn the_hermit_swaps_into_the_spare_shell_and_leaves_its_old_one() {
        let at = |x: f64| V2::new(x, 400.0);
        // Spare on the left: the walking zone is to its right, the new shell to its left.
        let legs = vec![Leg::walk(0, at(142.0), at(112.0), 3.0), Leg::pause(300, at(112.0), 180), Leg::walk(480, at(112.0), at(130.0), 3.0)];
        let h = Hermit { x0: 100.0, x1: 170.0, legs, spare_x: 112.0, swap: Some(300) };
        let (new, old) = (Some((112.0 - SPARE_SIDE, 1)), Some((112.0, 0)));
        let look = |s: u64| h.at(s).map(|a| (a.wears, a.lying));
        assert_eq!(look(0), Some((Some(0), [new, None])));
        assert_eq!(look(329), Some((Some(0), [new, None])));
        assert_eq!(look(330), Some((None, [old, new])));
        assert_eq!(look(389), Some((None, [old, new])));
        assert_eq!(look(390), Some((Some(1), [old, None])));
        assert_eq!(look(10_000), Some((Some(1), [old, None])));
        assert!(h.at(100).is_some_and(|a| a.dir == -1.0 && a.walking) && h.at(500).is_some_and(|a| a.dir == 1.0 && a.walking));
        assert!(h.at(300).is_some_and(|a| !a.walking && a.dir == -1.0));
        // It stands in the new shell still facing away, then turns and sets off at `SWAP_BACK` (4 s into the swap).
        let pose = |s: u64| h.at(s).map(|a| (a.x, a.dir, a.walking));
        let beside = 112.0 - SPARE_SIDE;
        assert_eq!(pose(390), Some((beside, -1.0, false)));
        assert_eq!(pose(419), Some((beside, -1.0, false)));
        assert_eq!(pose(420), Some((beside, 1.0, true)));
        for s in 1..600 {
            let (a, b) = (h.at(s - 1).unwrap(), h.at(s).unwrap());
            assert!((a.x - b.x).abs() <= 0.2, "step {s}: {:.2} -> {:.2}", a.x, b.x);
        }
        let never = Hermit { swap: None, ..h };
        assert!((0..600).all(|s| never.at(s).is_some_and(|a| a.wears == Some(0) && a.lying == [new, None])));
    }

    #[test]
    fn the_octopus_changes_coat_on_the_sand_and_at_the_rock() {
        let (den, exit, edge, rock) = (V2::new(100.0, 380.0), V2::new(100.0, 400.0), V2::new(130.0, 400.0), V2::new(190.0, 402.0));
        let mut legs: Vec<Leg> = Vec::new();
        for (a, b) in [(den, exit), (exit, edge), (edge, rock), (rock, rock), (rock, edge), (edge, exit), (exit, den)] {
            let s = legs.last().map_or(750, |l| l.end_step);
            legs.push(if a == b { Leg::pause(s, a, 300) } else { Leg::walk(s, a, b, 6.0) });
        }
        let (over, back, up) = (legs[2], legs[4], legs[6]);
        let c = Crawl { exit, sand_x: edge.x, target_x: rock.x, legs };
        let coat = |s: u64| c.at(s).map(|a| a.coat);
        assert_eq!((coat(749), coat(up.end_step)), (None, None));
        assert_eq!(coat(over.start_step - 1), Some((Coat::Own, Coat::Own, 3)));
        assert_eq!([0, 19, 20, 40, 100].map(|k| coat(over.start_step + k)), [1, 1, 2, 3, 3].map(|t| Some((Coat::Own, Coat::Sand, t))));
        assert_eq!(coat(over.end_step - 50), Some((Coat::Sand, Coat::Rock, 1)));
        assert_eq!(coat(back.start_step), Some((Coat::Sand, Coat::Rock, 3)));
        assert_eq!(coat(back.start_step + 50), Some((Coat::Rock, Coat::Sand, 1)));
        assert_eq!(coat(up.end_step - 1), Some((Coat::Sand, Coat::Own, 3)));
        // A piece that leaves the sand halfway to its edge, as the wreck's bow does: the coat turns there, both ways.
        let bow = Crawl { sand_x: 115.0, ..c.clone() };
        let coat = |s: u64| bow.at(s).map(|a| a.coat);
        let (out, home) = (over.start_step - 75, back.end_step + 75);
        assert_eq!([out - 1, out, out + 40, over.start_step].map(coat), [(Coat::Own, 3), (Coat::Sand, 1), (Coat::Sand, 3), (Coat::Sand, 3)].map(|(to, t)| Some((Coat::Own, to, t))));
        assert_eq!([home - 1, home, home + 40].map(coat), [(Coat::Rock, Coat::Sand, 3), (Coat::Sand, Coat::Own, 1), (Coat::Sand, Coat::Own, 3)].map(Some));
        // It slides out of the den and back in, and only climbs on the den's face.
        let at = |s: u64| c.at(s).unwrap();
        assert!(at(750).out < 0.03 && at(794).out == 1.0 && at(up.end_step - 1).out < 0.03 && at(up.end_step - 45).out == 1.0);
        assert!(at(750).climbing && !at(over.start_step).climbing && at(up.start_step).climbing);
        assert!(at(over.start_step).dir == 1.0 && at(back.start_step).dir == -1.0 && !at(over.end_step + 5).walking);
    }
}
