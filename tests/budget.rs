use fishlock::fixtures;
use fishlock::sim::{Sim, VisitorKind, SEGMENT_STEPS};
use fishlock::world::World;
use std::time::Instant;

/// A saver start fast-forwards to now, which is a black screen: a whole segment of the fullest
/// tank (67 fish) must take well under half a second. Best of three, against a busy machine.
fn segment_time(name: &str) -> f64 {
    let (m, c) = fixtures::by_name(name).unwrap();
    let world = World::build(&m, &c);
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let t = Instant::now();
        let sim = Sim::with_population(world.clone(), 1, SEGMENT_STEPS - 1, Some(67));
        let e = t.elapsed().as_secs_f64();
        assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
        best = best.min(e);
    }
    println!("{name}: one segment with 67 fish took {best:.3} s");
    best
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn one_full_segment_with_67_fish_fast_forwards_under_half_a_second() {
    for name in ["docked", "row3"] {
        let e = segment_time(name);
        assert!(e < 0.5, "{name}: fast-forward took {e:.3} s");
    }
}

/// A segment with a shark, which the schools flee and regroup from, must fast-forward as fast.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_segment_with_a_shark_fast_forwards_under_half_a_second() {
    for name in ["docked", "row3"] {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let seed = (1..100u64)
            .find(|&s| Sim::new(world.clone(), s, 0).state.scene.visits.iter().any(|v| v.kind == VisitorKind::Shark))
            .expect("a shark in seeds 1..100");
        let mut best = f64::INFINITY;
        for _ in 0..3 {
            let t = Instant::now();
            let sim = Sim::with_population(world.clone(), seed, SEGMENT_STEPS - 1, Some(67));
            best = best.min(t.elapsed().as_secs_f64());
            assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
            assert!(sim.state.scene.visits.iter().any(|v| v.kind == VisitorKind::Shark), "{name} seed {seed}: the shark is gone");
        }
        println!("{name}: a segment with a shark (seed {seed}) took {best:.3} s");
        assert!(best < 0.5, "{name}: fast-forward with a shark took {best:.3} s");
    }
}

/// A segment with a birthday heart (planned once, up to 30 fish moved for 11 s) must fast-forward as fast. Default
/// population: there is no clock-plus-population builder.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_segment_with_a_birthday_heart_fast_forwards_under_half_a_second() {
    use fishlock::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
    let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
    for name in ["docked", "row3"] {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let seed = (1..20u64)
            .find(|&s| {
                let Some(w) = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart else { return false };
                Sim::with_clock(world.clone(), s, w.start_step, clock.clone()).state.heart.is_some()
            })
            .expect("a heart in seeds 1..20");
        let mut best = f64::INFINITY;
        for _ in 0..3 {
            let t = Instant::now();
            let sim = Sim::with_clock(world.clone(), seed, SEGMENT_STEPS - 1, clock.clone());
            best = best.min(t.elapsed().as_secs_f64());
            assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
        }
        println!("{name}: a segment with a heart (seed {seed}) took {best:.3} s");
        assert!(best < 0.5, "{name}: fast-forward with a heart took {best:.3} s");
    }
}

/// A segment with the cleaner's visits and two babies' trail must fast-forward as fast.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_segment_with_a_cleaner_and_two_babies_fast_forwards_under_half_a_second() {
    use fishlock::calendar::LocalClock;
    use fishlock::sim::{Mode, Picks, ResidentKind};
    let picks = Picks { mode: Mode::On, force: vec![ResidentKind::Cleaner, ResidentKind::Baby] };
    for name in ["docked", "row3"] {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let at = |seed, step| Sim::with_residents(world.clone(), seed, step, LocalClock::none(), picks.clone());
        let seed = (1..50u64)
            .find(|&s| {
                let sim = at(s, 0);
                sim.state.scene.residents.cleaner.is_some() && sim.state.babies.as_ref().is_some_and(|b| b.count == 2)
            })
            .expect("a cleaner and two babies in seeds 1..50");
        let mut best = f64::INFINITY;
        for _ in 0..3 {
            let t = Instant::now();
            let sim = at(seed, SEGMENT_STEPS - 1);
            best = best.min(t.elapsed().as_secs_f64());
            assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
            assert!(sim.state.cleaning.is_some() && sim.state.babies.is_some(), "{name} seed {seed}: no visit ran, or the babies are gone");
        }
        println!("{name}: a segment with a cleaner and two babies (seed {seed}) took {best:.3} s");
        assert!(best < 0.5, "{name}: fast-forward with a cleaner and two babies took {best:.3} s");
    }
}
