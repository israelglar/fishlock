use fishlock::fixtures;
use fishlock::sim::{Sim, SEGMENT_STEPS};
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
