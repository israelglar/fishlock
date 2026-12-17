use fishlock::fixtures;
use fishlock::sim::Sim;
use fishlock::world::World;

/// Longest a fish may stay out of every screen's view, steps (15 s).
const HIDDEN_MAX: u32 = 15 * 30;

/// Some screen that shows its own picture contains the point. Written from `world.screens`
/// alone, not from the sim's own bookkeeping.
fn shown(world: &World, x: f64, y: f64) -> bool {
    world.screens.iter().filter(|s| !s.mirror).any(|s| x >= s.visible.x && x < s.visible.right() && y >= s.visible.y && y < s.visible.bottom())
}

/// Runs `steps` steps from 0 and checks every fish at every step: finite, inside the tank and its
/// home, never in solid, never out of sight for more than 15 s in a row. With `schools` also that
/// every school stays together in at least 80% of the samples taken every 10 s.
fn check_world(name: &str, steps: u64, schools: bool) {
    let (m, c) = fixtures::by_name(name).unwrap();
    let world = World::build(&m, &c);
    let mut sim = Sim::new(world.clone(), 5, 0);
    let (mut cohesive, mut samples) = (0, 0);
    let (mut hidden, mut seg) = (vec![0u32; sim.state.fish.len()], 0);
    for step in 1..=steps {
        sim.advance_to(step);
        if sim.state.segment != seg {
            (seg, hidden) = (sim.state.segment, vec![0; sim.state.fish.len()]);
        }
        for (f, h) in sim.state.fish.iter().zip(hidden.iter_mut()) {
            assert!(f.pos.x.is_finite() && f.pos.y.is_finite() && f.vel.x.is_finite() && f.vel.y.is_finite(), "{name} step {step}: not finite {f:?}");
            assert!(f.pos.x > world.x_min && f.pos.x < world.x_max, "{name} step {step}: x out {f:?}");
            assert!(f.pos.y > world.surface, "{name} step {step}: above surface {f:?}");
            let r = f.home;
            assert!(f.pos.x >= r.x && f.pos.x <= r.right() && f.pos.y >= r.y && f.pos.y <= r.bottom(), "{name} step {step}: outside home {f:?}");
            assert!(!sim.state.terrain.solid(f.pos.x, f.pos.y), "{name} step {step}: in solid {f:?}");
            *h = if shown(&world, f.pos.x, f.pos.y) { 0 } else { *h + 1 };
            assert!(*h <= HIDDEN_MAX, "{name} step {step}: hidden for {} s {f:?}", *h / 30);
        }
        if step % 300 == 0 {
            for p in &sim.state.plants {
                assert_eq!(p.base_y, sim.state.terrain.ground(p.x), "{name} step {step}: plant not rooted {p:?}");
                assert!(!sim.state.terrain.solid(p.x, p.base_y - 1.0), "{name} step {step}: plant in wall {p:?}");
            }
        }
        if schools && step % 300 == 0 {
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
    assert!(!schools || cohesive * 10 >= samples * 8, "{name}: school cohesive in only {cohesive}/{samples} samples");
}

/// One hour, crossing a segment boundary.
const HOUR: u64 = 108_000;

#[test]
fn docked_fish_stay_in_water_and_school() {
    check_world("docked", HOUR, true);
}

#[test]
fn wide_right_fish_stay_in_water_and_school() {
    check_world("wide-right", HOUR, true);
}

#[test]
fn mobile_fish_stay_in_water_and_school() {
    check_world("mobile", HOUR, true);
}

#[test]
fn row3_fish_stay_in_water_and_school() {
    check_world("row3", HOUR, true);
}

/// The odd desks: a few minutes each, on the hard invariants only.
#[test]
fn every_other_world_keeps_its_fish_in_water() {
    for name in fixtures::scene_worlds().filter(|n| !["docked", "mobile", "wide-right", "row3"].contains(n)) {
        check_world(name, 5 * 60 * 30, false);
    }
}
