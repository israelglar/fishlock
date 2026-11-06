use fishlock::fixtures;
use fishlock::sim::{Sim, SEGMENT_STEPS};
use fishlock::world::World;
use std::time::Instant;

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn one_full_segment_fast_forwards_under_half_a_second() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let t = Instant::now();
    let sim = Sim::new(world, 1, SEGMENT_STEPS - 1);
    let e = t.elapsed();
    assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
    assert!(e.as_secs_f64() < 0.5, "fast-forward took {e:?}");
}
