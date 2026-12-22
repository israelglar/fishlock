//! Cleaner station (spec 2.7): in a visit the host swims to the station's stop and hangs there dead still while the
//! wrasse pick at it. A visit waits up to `WAIT_STEPS` for the host to be in reach; the hold counts from its arrival.
//! The run lives in `State::cleaning` (hashed) until the next visit's replaces it. Pure: no RNG.
use super::super::heart::clear_line;
use super::super::step::{confine, turn_to};
use super::super::water::Water;
use super::{Cleaner, LAST_STEP};
use crate::geom::V2;
use crate::sim::{Fish, State, DT, STEP_HZ};
use crate::terrain::Terrain;

pub const HOLD_STEPS: u64 = 12 * STEP_HZ;
/// The wrasse's way out and back.
pub const DART_STEPS: u64 = STEP_HZ;
const WAIT_STEPS: u64 = 120 * STEP_HZ;
/// A host that has not arrived this long after it set off gives up.
const GIVE_UP_STEPS: u64 = 10 * STEP_HZ;
/// The approach's ease-out aims to be there after this long.
const AIM_STEPS: u64 = 8 * STEP_HZ;
const APPROACH_SPEED: f64 = 2.0; // x cruise, the approach's cap
const REACH_SHARE: f64 = 0.7; // reach = REACH_SHARE * APPROACH_SPEED * cruise * AIM_STEPS
const ARRIVE: f64 = 3.0; // mm
const SETTLE: f64 = 0.5; // s: ease to a halt this long before the aim
const TURN_MIN: f64 = 2.0; // mm/s: slower than this sideways, it does not turn

/// One visit under way, or over.
#[derive(Clone, Debug, PartialEq)]
pub struct CleanRun {
    /// Index into the plan's `visits`.
    pub visit: usize,
    /// Index into `State::fish`.
    pub host: usize,
    pub start_step: u64,
    pub stop: V2,
    /// The step the host got there.
    pub arrived: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Approach,
    /// Steps since the arrival.
    Hold(u64),
    /// Steps since the release.
    Leaving(u64),
    Over,
}

impl CleanRun {
    pub fn phase(&self, step: u64) -> Phase {
        match self.arrived {
            None if step < self.start_step.saturating_add(GIVE_UP_STEPS) => Phase::Approach,
            None => Phase::Over,
            Some(a) => match step.saturating_sub(a) {
                k if k < HOLD_STEPS => Phase::Hold(k),
                k if k < HOLD_STEPS + DART_STEPS => Phase::Leaving(k - HOLD_STEPS),
                _ => Phase::Over,
            },
        }
    }

    /// The run, not the steering, moves fish `fish` for the step at `step`.
    pub fn drives(&self, fish: usize, step: u64) -> bool {
        fish == self.host && matches!(self.phase(step), Phase::Approach | Phase::Hold(_))
    }
}

/// The run that starts at this state's step, if a visit is waiting and its host can go.
fn start(s: &State, plan: &Cleaner) -> Option<CleanRun> {
    let step = s.local_step;
    let visit = plan.visits.iter().position(|w| (w.start_step..w.start_step.saturating_add(WAIT_STEPS)).contains(&step))?;
    if s.cleaning.as_ref().is_some_and(|r| r.visit == visit) || step + GIVE_UP_STEPS + HOLD_STEPS + DART_STEPS > LAST_STEP {
        return None;
    }
    let f = s.fish.get(plan.host).filter(|f| f.species == plan.species)?;
    let reach = REACH_SHARE * APPROACH_SPEED * f.cruise * (AIM_STEPS as f64 * DT);
    let free = !s.heart.as_ref().is_some_and(|h| h.has(plan.host));
    (free && (f.pos - plan.stop).len() <= reach && clear_line(&s.terrain, f.pos, plan.stop))
        .then_some(CleanRun { visit, host: plan.host, start_step: step, stop: plan.stop, arrived: None })
}

/// The host is let go: its cruise speed, level, the way it faces.
fn release(f: &mut Fish) {
    f.vel = V2::new(if f.facing < 0.0 { -f.cruise } else { f.cruise }, 0.0);
}

/// After every step (`local_step` already advanced): starts a run, records the arrival, releases the host.
pub(in crate::sim) fn update(s: &mut State) {
    let Some(plan) = s.scene.residents.cleaner.as_ref() else { return };
    if let Some(run) = start(s, plan) {
        s.cleaning = Some(run);
    }
    let step = s.local_step;
    let Some(run) = s.cleaning.as_mut() else { return };
    let Some(f) = s.fish.get_mut(run.host).filter(|f| f.species == plan.species) else { return };
    match run.arrived {
        None if run.phase(step) == Phase::Approach && (f.pos - run.stop).len() <= ARRIVE => {
            run.arrived = Some(step);
            f.vel = V2::ZERO;
        }
        None if step == run.start_step + GIVE_UP_STEPS => release(f),
        Some(a) if step == a + HOLD_STEPS => release(f),
        _ => {}
    }
}

/// Moves the host for the step at `local_step`: the heart's ease-out to the stop, then dead still, only finishing a
/// half-done turn.
pub(in crate::sim) fn drive(run: &CleanRun, t: &Terrain, w: &Water, fish: &mut [Fish], local_step: u64) {
    let Some(f) = fish.get_mut(run.host) else { return };
    let whole_turn = if f.facing < 0.0 { -1.0 } else { 1.0 };
    match run.phase(local_step) {
        Phase::Approach => {
            let prev = f.pos;
            let left = (AIM_STEPS as f64 - local_step.saturating_sub(run.start_step) as f64) * DT - SETTLE;
            let want = (run.stop - f.pos) * if left <= 2.0 * DT { 1.0 / DT } else { 2.0 / left };
            let cap = APPROACH_SPEED * f.cruise;
            let len = want.len();
            f.vel = if len > cap { want * (cap / len) } else { want };
            f.pos = f.pos + f.vel * DT;
            confine(t, w, f, prev);
            if f.vel.x.abs() > TURN_MIN {
                turn_to(f, f.vel.x.signum());
            } else if left <= 0.0 {
                turn_to(f, whole_turn);
            }
        }
        Phase::Hold(_) => {
            f.vel = V2::ZERO;
            turn_to(f, whole_turn);
        }
        Phase::Leaving(_) | Phase::Over => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{LocalClock, Window};
    use crate::sim::testkit::world_of;
    use crate::sim::{HeartRun, Mode, Picks, ResidentKind, Sim, Species, SEGMENT_STEPS};
    use std::sync::Arc;

    /// A sim whose scene has a cleaner station.
    fn station(name: &str, seed: u64) -> Sim {
        let picks = Picks { mode: Mode::On, force: vec![ResidentKind::Cleaner] };
        Sim::with_residents(world_of(name), seed, 0, LocalClock::none(), picks)
    }

    fn plan_of(sim: &Sim) -> Option<Cleaner> {
        sim.state.scene.residents.cleaner.clone()
    }

    #[test]
    fn a_visit_brings_the_host_to_a_dead_stop_and_lets_it_go() {
        for name in ["docked", "row3", "mobile"] {
            let mut holds = 0;
            for seed in 1..=4u64 {
                let mut sim = station(name, seed);
                let Some(plan) = plan_of(&sim) else { continue };
                let mut runs: Vec<CleanRun> = Vec::new();
                let mut still = V2::ZERO;
                for step in 1..SEGMENT_STEPS {
                    sim.advance_to(step);
                    let st = &sim.state;
                    let Some(run) = st.cleaning.as_ref() else { continue };
                    if runs.last().is_none_or(|r| r.visit != run.visit) {
                        assert!(runs.last().is_none_or(|r| r.visit < run.visit), "{name} {seed}: visit {} runs again", run.visit);
                        let w = plan.visits[run.visit];
                        assert!((w.start_step..w.start_step + WAIT_STEPS).contains(&run.start_step), "{name} {seed}: {run:?}");
                        runs.push(run.clone());
                    }
                    let last = runs.last_mut().unwrap();
                    assert_eq!(last.start_step, run.start_step, "{name} {seed}: visit {} started twice", run.visit);
                    assert!(last.arrived.is_none() || last.arrived == run.arrived, "{name} {seed}: arrived twice");
                    *last = run.clone();
                    let f = &st.fish[run.host];
                    let h = f.home;
                    let home = f.pos.x >= h.x && f.pos.x <= h.right() && f.pos.y >= h.y && f.pos.y <= h.bottom();
                    assert!(home && !st.terrain.solid(f.pos.x, f.pos.y), "{name} {seed} step {step}: host in rock or away from home at {:?}", f.pos);
                    let Some(a) = run.arrived else { continue };
                    if step == a {
                        (still, holds) = (f.pos, holds + 1);
                        assert!((f.pos - run.stop).len() <= ARRIVE, "{name} {seed}: arrived {:?} from the stop", f.pos - run.stop);
                    }
                    if step <= a + HOLD_STEPS {
                        assert_eq!(f.pos, still, "{name} {seed} step {step}: moved in the hold");
                        // A half turn takes 12 steps at most.
                        assert!(step < a + 12 || f.facing.abs() == 1.0, "{name} {seed} step {step}: holds squashed ({})", f.facing);
                    }
                    if step < a + HOLD_STEPS {
                        assert_eq!(f.vel, V2::ZERO, "{name} {seed} step {step}");
                    }
                    if step == a + HOLD_STEPS {
                        assert_eq!(f.vel, V2::new(f.cruise.copysign(f.facing), 0.0), "{name} {seed}: released");
                    }
                    if step == a + HOLD_STEPS + 2 * STEP_HZ {
                        assert!((f.pos - still).len() > 5.0, "{name} {seed}: did not move on from {still:?}");
                    }
                }
            }
            assert!(holds >= 3, "{name}: only {holds} holds");
        }
    }

    #[test]
    fn most_visits_on_docked_reach_a_hold() {
        let (mut visits, mut holds) = (0, 0);
        for seed in 0..10u64 {
            let mut sim = station("docked", seed);
            let Some(plan) = plan_of(&sim) else { continue };
            for (k, w) in plan.visits.iter().enumerate() {
                // Past the wait and the approach, long before the next visit.
                sim.advance_to((w.start_step + WAIT_STEPS + GIVE_UP_STEPS).min(SEGMENT_STEPS - 1));
                visits += 1;
                holds += usize::from(sim.state.cleaning.as_ref().is_some_and(|r| r.visit == k && r.arrived.is_some()));
            }
        }
        assert!(visits >= 20 && holds * 5 >= visits * 4, "{holds} of {visits} visits held");
    }

    /// The state at which the first visit of docked seed 1 starts, the run not yet taken.
    fn about_to_start() -> (State, Cleaner) {
        let mut sim = station("docked", 1);
        let plan = plan_of(&sim).expect("a station");
        while sim.state.cleaning.is_none() {
            assert!(sim.state.local_step < LAST_STEP, "no visit");
            sim.advance_to(sim.state.local_step + 1);
        }
        let mut s = sim.state.clone();
        s.cleaning = None;
        (s, plan)
    }

    #[test]
    fn a_run_starts_only_for_a_free_host_in_reach_that_can_finish() {
        let (s, plan) = about_to_start();
        let run = start(&s, &plan).expect("a run");
        let with = |change: &dyn Fn(&mut State, &mut Cleaner)| {
            let (mut s, mut p) = (s.clone(), plan.clone());
            change(&mut s, &mut p);
            start(&s, &p)
        };
        let other = if plan.species == Species::Tang { Species::Parrot } else { Species::Tang };
        assert_eq!(with(&|s, p| s.fish[p.host].species = other), None, "another species");
        assert_eq!(with(&|s, _| s.fish.clear()), None, "no such fish");
        assert_eq!(with(&|s, p| s.fish[p.host].pos.x += 2000.0), None, "out of reach");
        assert_eq!(with(&|s, p| s.heart = Some(HeartRun { start_step: 0, centre: V2::ZERO, width: 90.0, spots: vec![(p.host, V2::ZERO)] })), None, "in the heart");
        assert_eq!(with(&|s, _| s.cleaning = Some(run.clone())), None, "the same visit again");
        let last = LAST_STEP - GIVE_UP_STEPS - HOLD_STEPS - DART_STEPS;
        for (step, starts) in [(last, true), (last + 1, false)] {
            let late = with(&|s, p| {
                s.local_step = step;
                p.visits = vec![Window { start_step: step, end_step: step + 1 }];
            });
            assert_eq!(late.is_some(), starts, "at {step}");
        }
        for (from, starts) in [(s.local_step + 1, false), (s.local_step - WAIT_STEPS + 1, true), (s.local_step - WAIT_STEPS, false)] {
            let waited = with(&|_, p| p.visits = vec![Window { start_step: from, end_step: from + 1 }]);
            assert_eq!(waited.is_some(), starts, "a visit from {from}");
        }
    }

    #[test]
    fn a_host_that_does_not_arrive_gives_up() {
        let (mut s, plan) = about_to_start();
        let mut run = start(&s, &plan).expect("a run");
        run.stop.x += 5000.0;
        let mut scene = (*s.scene).clone();
        scene.residents.cleaner.as_mut().unwrap().visits.clear();
        s.scene = Arc::new(scene);
        s.cleaning = Some(run.clone());
        s.local_step = run.start_step + GIVE_UP_STEPS - 1;
        assert_eq!(run.phase(s.local_step), Phase::Approach);
        s.local_step += 1;
        update(&mut s);
        assert_eq!(run.phase(s.local_step), Phase::Over);
        let f = &s.fish[plan.host];
        assert_eq!(f.vel, V2::new(f.cruise.copysign(f.facing), 0.0));
    }
}
