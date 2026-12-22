//! Baby fish (spec 2.8): `count` babies swim where their parent was, each `delay` steps behind the one ahead. The sim
//! keeps the parent's trail in `State::babies` (hashed); a baby's pose is read from it.
use super::BabyPlan;
use crate::geom::V2;
use crate::sim::{Fish, Species, DT, STEP_HZ};
use crate::terrain::Terrain;
use std::collections::VecDeque;
use std::f64::consts::TAU;

/// A baby lags by the time its parent takes to swim this many of its own lengths...
const LAG_LENGTHS: f64 = 1.3;
/// ...within these bounds, steps.
const DELAY: (u64, u64) = (STEP_HZ, 5 * STEP_HZ);
const BOB: f64 = 2.0; // mm, up and down
const BOB_PERIOD: f64 = 2.3; // s

#[derive(Clone, Debug, PartialEq)]
pub struct Babies {
    /// Index into `State::fish`, of `species`.
    pub parent: usize,
    pub species: Species,
    pub count: u8,
    /// Steps between the parent and the first baby, and between babies.
    pub delay: u64,
    /// The parent's (position, facing), one a step, this step's last: `count * delay + 1` of them.
    pub trail: VecDeque<(V2, f64)>,
}

impl Babies {
    /// The babies of `plan` behind its parent as it starts; None when `fish` has no such parent.
    pub(in crate::sim) fn new(plan: &BabyPlan, fish: &[Fish]) -> Option<Babies> {
        let f = fish.get(plan.parent).filter(|f| f.species == plan.species)?;
        let delay = ((STEP_HZ as f64 * LAG_LENGTHS * f.len / f.cruise).round() as u64).clamp(DELAY.0, DELAY.1);
        let n = usize::from(plan.count) * delay as usize + 1;
        Some(Babies { parent: plan.parent, species: plan.species, count: plan.count, delay, trail: std::iter::repeat_n((f.pos, f.facing), n).collect() })
    }

    /// Once a step, after the parent has moved; false when the parent is gone.
    pub(in crate::sim) fn follow(&mut self, fish: &[Fish]) -> bool {
        let Some(f) = fish.get(self.parent).filter(|f| f.species == self.species) else { return false };
        self.trail.pop_front();
        self.trail.push_back((f.pos, f.facing));
        true
    }

    /// Where baby `k` (0 the first) is at `step`, and which way it faces; None for no such baby, or before the parent
    /// has swum that far.
    pub fn pose(&self, k: u8, terrain: &Terrain, step: u64) -> Option<(V2, f64)> {
        if k >= self.count {
            return None;
        }
        let lag = (u64::from(k) + 1) * self.delay;
        if step < lag {
            return None;
        }
        let &(p, facing) = self.trail.get(self.trail.len().checked_sub(1 + lag as usize)?)?;
        let bobbed = V2::new(p.x, p.y + BOB * (TAU * (step as f64 * DT) / BOB_PERIOD + f64::from(k) * 2.1).sin());
        Some((if terrain.solid(bobbed.x, bobbed.y) { p } else { bobbed }, facing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::LocalClock;
    use crate::sim::testkit::world_of;
    use crate::sim::{Mode, Picks, ResidentKind, Sim};

    #[test]
    fn a_baby_swims_where_its_parent_was() {
        for name in ["docked", "row3"] {
            let (mut scenes, mut bobbed) = (0, 0.0f64);
            for seed in 0..12u64 {
                let picks = Picks { mode: Mode::On, force: vec![ResidentKind::Baby] };
                let mut sim = Sim::with_residents(world_of(name), seed, 0, LocalClock::none(), picks);
                let Some(b) = sim.state.babies.clone() else { continue };
                let f = &sim.state.fish[b.parent];
                let mut past = vec![(f.pos, f.facing)];
                for step in 1..=6000u64 {
                    sim.advance_to(step);
                    let st = &sim.state;
                    let f = &st.fish[b.parent];
                    past.push((f.pos, f.facing));
                    let now = st.babies.as_ref().expect("babies");
                    assert_eq!(now.trail.len(), usize::from(b.count) * b.delay as usize + 1, "{name} {seed} step {step}");
                    assert_eq!(now.pose(b.count, &st.terrain, step), None);
                    for k in 0..b.count {
                        let lag = (u64::from(k) + 1) * b.delay;
                        let pose = now.pose(k, &st.terrain, step);
                        if step < lag {
                            assert_eq!(pose, None, "{name} {seed} step {step}: baby {k} before its parent has swum");
                            continue;
                        }
                        let (p, facing) = pose.expect("a pose");
                        let (was, faced) = past[(step - lag) as usize];
                        assert!(p.x == was.x && (p.y - was.y).abs() <= BOB && facing == faced, "{name} {seed} step {step} baby {k}: {p:?} against {was:?}");
                        assert!(!st.terrain.solid(p.x, p.y), "{name} {seed} step {step}: baby {k} in rock at {p:?}");
                        bobbed = bobbed.max((p.y - was.y).abs());
                    }
                }
                scenes += 1;
                if scenes == 3 {
                    break;
                }
            }
            assert!(scenes == 3 && bobbed > 0.5, "{name}: {scenes} scenes, bobbed {bobbed}");
        }
    }

    #[test]
    fn the_delay_follows_the_parents_length_and_speed_within_limits() {
        let plan = BabyPlan { parent: 0, species: Species::Tang, count: 2 };
        let delay = |len: f64, cruise: f64| {
            let mut f = Fish::new(Species::Tang, V2::ZERO, V2::new(1.0, 0.0));
            (f.len, f.cruise) = (len, cruise);
            Babies::new(&plan, &[f]).map(|b| (b.delay, b.trail.len()))
        };
        assert_eq!(delay(40.0, 26.0), Some((60, 121)));
        assert_eq!(delay(10.0, 40.0), Some((30, 61)));
        assert_eq!(delay(80.0, 10.0), Some((150, 301)));
        assert_eq!(Babies::new(&plan, &[Fish::new(Species::Idol, V2::ZERO, V2::ZERO)]), None);
    }
}
