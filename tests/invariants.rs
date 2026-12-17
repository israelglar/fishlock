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
            assert!(f.pos.x.is_finite() && f.pos.y.is_finite(), "{name} step {step}: NaN {f:?}");
            assert!(!sim.state.terrain.solid(f.pos.x, f.pos.y), "{name} step {step}: in solid {f:?}");
        }
        if step % 300 == 0 {
            for p in &sim.state.plants {
                assert_eq!(p.base_y, sim.state.terrain.ground(p.x), "{name} step {step}: plant not rooted {p:?}");
                assert!(!sim.state.terrain.solid(p.x, p.base_y - 1.0), "{name} step {step}: plant in wall {p:?}");
            }
        }
        if step % 300 == 0 {
            // Average over the real schools: each one's mean distance from its own centre.
            let ids: std::collections::BTreeSet<u16> = sim.state.fish.iter().map(|f| f.school).filter(|&id| id != 0).collect();
            let spread = |id: u16| {
                let school: Vec<_> = sim.state.fish.iter().filter(|f| f.school == id).collect();
                let n = school.len() as f64;
                let cx = school.iter().map(|f| f.pos.x).sum::<f64>() / n;
                let cy = school.iter().map(|f| f.pos.y).sum::<f64>() / n;
                school.iter().map(|f| ((f.pos.x - cx).powi(2) + (f.pos.y - cy).powi(2)).sqrt()).sum::<f64>() / n
            };
            let mean = ids.iter().map(|&id| spread(id)).sum::<f64>() / ids.len().max(1) as f64;
            samples += 1;
            if mean < 0.25 * (world.x_max - world.x_min) && ids.iter().all(|&id| spread(id) < 0.25 * (world.x_max - world.x_min)) {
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
fn wide_right_fish_stay_in_water_and_school() {
    check_world("wide-right");
}

#[test]
fn mobile_fish_stay_in_water_and_school() {
    check_world("mobile");
}
