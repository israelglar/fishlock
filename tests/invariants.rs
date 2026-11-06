use fishlock::fixtures;
use fishlock::sim::Sim;
use fishlock::world::World;

fn check_world(name: &str) {
    let (m, c) = fixtures::by_name(name).unwrap();
    let world = World::build(&m, &c);
    let mut sim = Sim::new(world.clone(), 5, 0);
    let mut cohesive = 0;
    let mut samples = 0;
    for step in 1..=108_000u64 {
        // 1 h simulated (crosses one segment boundary)
        sim.advance_to(step);
        for f in &sim.state.fish {
            assert!(f.pos.x > world.x_min && f.pos.x < world.x_max, "{name} step {step}: x out {f:?}");
            assert!(f.pos.y > world.surface, "{name} step {step}: above surface {f:?}");
            assert!(f.pos.y < world.floor(f.pos.x), "{name} step {step}: in ground {f:?}");
        }
        if step % 300 == 0 {
            let school: Vec<_> = sim.state.fish.iter().filter(|f| f.school == 0).collect();
            let n = school.len() as f64;
            let cx = school.iter().map(|f| f.pos.x).sum::<f64>() / n;
            let cy = school.iter().map(|f| f.pos.y).sum::<f64>() / n;
            let spread = school.iter().map(|f| ((f.pos.x - cx).powi(2) + (f.pos.y - cy).powi(2)).sqrt()).sum::<f64>() / n;
            samples += 1;
            if spread < 0.25 * (world.x_max - world.x_min) {
                cohesive += 1;
            }
        }
    }
    assert!(cohesive * 10 >= samples * 8, "{name}: school cohesive in only {cohesive}/{samples} samples");
}

#[test]
fn docked_fish_stay_in_water_and_school() {
    check_world("docked");
}

#[test]
fn mobile_fish_stay_in_water_and_school() {
    check_world("mobile");
}
