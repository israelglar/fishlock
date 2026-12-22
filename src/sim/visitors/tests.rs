use super::*;
use crate::fixtures;
use crate::sim::testkit::{first_steps, shown_floor, sized_world, world_of};
use crate::sim::{new_scene, Sim};
use VisitorKind::{Bottle, Manta, Swordfish, Turtle, Whale};

/// The real scene of `seed`: (terrain, scene with its visits).
fn scene_of(world: &World, seed: u64) -> (std::sync::Arc<Terrain>, std::sync::Arc<Scene>) {
    let s = new_scene(world, seed, 0);
    (s.terrain, s.scene)
}

/// Highest ground of the tank (smallest y).
fn highest(t: &Terrain) -> f64 {
    (0..width(t) as i32).map(|i| t.ground(t.x_min + f64::from(i) + 0.5)).fold(f64::INFINITY, f64::min)
}

const WORLDS: [&str; 5] = ["docked", "row3", "wide-right", "mobile", "tiny"];

fn width(t: &Terrain) -> f64 {
    t.x_max - t.x_min
}

/// Written differently from the sim's: sample the screen's columns and look for a shallow one.
fn deep(t: &Terrain, s: &Screen) -> bool {
    let n = 200;
    !(0..n).any(|i| t.zone_at(s.visible.x + s.visible.w * (f64::from(i) + 0.5) / f64::from(n)).is_some_and(|z| !z.deep))
}

/// The screens the depth rule is about: the non-deep ones, or every one when all are deep.
fn test_rule_screens<'a>(world: &'a World, t: &Terrain) -> Vec<&'a Screen> {
    let real: Vec<&Screen> = world.screens.iter().filter(|s| !s.mirror).collect();
    let shallow: Vec<&Screen> = real.iter().copied().filter(|s| !deep(t, s)).collect();
    if shallow.is_empty() { real } else { shallow }
}

#[test]
fn schedule_follows_the_spec_over_200_seeds() {
    for name in WORLDS {
        let world = world_of(name);
        let (mut whales, mut turtles) = (0, 0);
        for seed in 0..200u64 {
            let (t, scene) = scene_of(&world, seed);
            let v = &scene.visits;
            assert!(!v.is_empty(), "{name} s{seed}: no visit at all");
            let first = v[0].start_step;
            assert!((20 * 30..=90 * 30).contains(&first), "{name} s{seed}: first start {first} steps");
            for w in v.windows(2) {
                let gap = w[1].start_step - w[0].start_step;
                assert!((4 * 60 * 30..=8 * 60 * 30).contains(&gap), "{name} s{seed}: gap {gap} steps");
            }
            for x in v {
                assert!(x.start_step <= SEGMENT_STEPS - 60 * 30, "{name} s{seed}: starts in the last minute");
                assert!(x.start_step + x.moving_steps(&t) < SEGMENT_STEPS, "{name} s{seed}: still crossing at the segment's end");
                match x.kind {
                    VisitorKind::Whale => {
                        whales += 1;
                        assert!(width(&t) >= WHALE_MIN_WIDTH, "{name} s{seed}: a whale in {} mm", width(&t));
                    }
                    VisitorKind::Turtle => turtles += 1,
                    _ => {}
                }
            }
        }
        assert!(turtles > 0, "{name}: no turtle in 200 seeds");
        let wide = width(&Terrain::new(&world, 0)) >= WHALE_MIN_WIDTH;
        assert_eq!(whales > 0, wide, "{name}: whales {whales}, wide {wide}");
        if wide {
            let share = whales as f64 / (whales + turtles) as f64;
            assert!((0.45..0.75).contains(&share), "{name}: whale share {share}");
        }
    }
}

#[test]
fn both_directions_happen() {
    let world = world_of("docked");
    let n = (0..100u64).flat_map(|s| schedule(&world, &Terrain::new(&world, s), &Scene::default(), s)).filter(|v| v.left_to_right).count();
    let all = (0..100u64).map(|s| schedule(&world, &Terrain::new(&world, s), &Scene::default(), s).len()).sum::<usize>();
    assert!(n > all / 4 && n < all * 3 / 4, "{n} of {all} go to the right");
}

#[test]
fn absurd_tanks_are_bounded_and_a_crossing_that_cannot_finish_is_never_scheduled() {
    for w in [1.0e7, 1.0e300, f64::INFINITY, f64::NAN] {
        let world = sized_world(w, 300.0, 1000);
        assert!(schedule(&world, &Terrain::new(&world, 1), &Scene::default(), 1).is_empty(), "width {w}: no terrain, no visit");
    }
    // The widest terrain there is (50 m) takes 25 minutes to cross: only the early starts fit.
    let long = sized_world(49_000.0, 300.0, 1000);
    let mut counts = Vec::new();
    for seed in 0..50u64 {
        let t = Terrain::new(&long, seed);
        let v = schedule(&long, &t, &Scene::default(), seed);
        assert!(v.len() <= MAX_VISITS);
        for x in &v {
            assert!(x.start_step + x.moving_steps(&t) < SEGMENT_STEPS, "s{seed}: still crossing at the segment's end");
        }
        counts.push(v.len());
    }
    assert!(counts.iter().all(|&n| (1..=3).contains(&n)), "{counts:?}");
    let empty = World::build(&[], &crate::config::Config::default());
    assert!(schedule(&empty, &Terrain::new(&empty, 1), &Scene::default(), 1).is_empty(), "no screens, no visits");
}

#[test]
fn schedule_is_a_pure_function_of_world_and_seed() {
    let world = world_of("docked");
    let t = Terrain::new(&world, 9);
    let s = Scene::default();
    assert_eq!(schedule(&world, &t, &s, 9), schedule(&world, &t, &s, 9));
    assert_ne!(schedule(&world, &t, &s, 9), schedule(&world, &Terrain::new(&world, 10), &s, 10));
}

/// Every feature draws from a stream of its own: two equal lanes would tie unrelated choices together.
#[test]
fn every_rng_lane_in_the_crate_is_unique() {
    let mut lanes: Vec<(String, String)> = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
    while let Some(p) = stack.pop() {
        for e in std::fs::read_dir(&p).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                lanes.extend(text.lines().filter_map(|l| Some((l.split_once("LANE: u64 = ")?.1.to_string(), path.display().to_string()))));
            }
        }
    }
    lanes.retain(|(v, _)| v.starts_with("0x"));
    lanes.sort();
    assert!(lanes.len() >= 10, "{lanes:?}");
    for w in lanes.windows(2) {
        assert_ne!(w[0].0, w[1].0, "{} and {} share a lane", w[0].1, w[1].1);
    }
}

#[test]
fn crossings_start_and_end_wholly_outside_the_tank() {
    for name in WORLDS {
        let world = world_of(name);
        for seed in 0..200u64 {
            let (t, scene) = scene_of(&world, seed);
            for v in scene.visits.iter().filter(|v| v.kind != Bottle) {
                let half = v.kind.extent().half_w;
                let n = crossing_steps(v.kind, &t);
                let (a, b) = (visitor_at(v, &t, v.start_step).unwrap(), visitor_at(v, &t, v.start_step + n).unwrap());
                let (first, last) = if v.left_to_right { (a.x, b.x) } else { (b.x, a.x) };
                assert!(first + half <= t.x_min + 1e-6, "{name} s{seed}: starts inside the tank ({first})");
                assert!(last - half >= t.x_max - 1e-6, "{name} s{seed}: ends inside the tank ({last})");
                assert!(v.start_step == 0 || visitor_at(v, &t, v.start_step - 1).is_none());
                assert!(visitor_at(v, &t, v.start_step + n + 1).is_none());
                assert!(visitor_at(v, &t, 0).is_none() || v.start_step == 0);
            }
        }
    }
}

#[test]
fn x_moves_one_way_at_its_speed() {
    let world = world_of("docked");
    let mut seen = Vec::new();
    for seed in 0..200u64 {
        let (t, scene) = scene_of(&world, seed);
        for v in scene.visits.iter().filter(|v| v.kind != Bottle) {
            seen.push(v.kind);
            let n = crossing_steps(v.kind, &t);
            let per_step = match v.kind {
                Manta => 26.0 * DT,
                // Wholly out to wholly out in 0.9 s.
                Swordfish => (width(&t) + 150.0) / 27.0,
                _ => SPEED * DT,
            };
            let mut last: Option<f64> = None;
            for k in (0..=n).step_by(7) {
                let p = visitor_at(v, &t, v.start_step + k).unwrap();
                if let Some(l) = last {
                    let dx = if v.left_to_right { p.x - l } else { l - p.x };
                    assert!((dx - 7.0 * per_step).abs() < 1e-6, "{:?} dx {dx}", v.kind);
                }
                last = Some(p.x);
            }
        }
    }
    assert!([Whale, Turtle, Manta, Swordfish].iter().all(|k| seen.contains(k)), "{seen:?}");
}

#[test]
fn the_body_stays_inside_the_visible_rows_of_every_shallow_screen() {
    for name in ["docked", "row3", "wide-right", "mobile"] {
        let world = world_of(name);
        let mut seen = 0;
        let mut rare = 0;
        for seed in 0..100u64 {
            let (t, scene) = scene_of(&world, seed);
            let screens = test_rule_screens(&world, &t);
            let highest = (0..width(&t) as i32).map(|i| t.ground(t.x_min + f64::from(i) + 0.5)).fold(f64::INFINITY, f64::min);
            for v in scene.visits.iter().filter(|v| v.kind != Bottle) {
                let ext = v.kind.extent();
                rare += usize::from(matches!(v.kind, Manta | Swordfish));
                for k in (0..=crossing_steps(v.kind, &t)).step_by(5) {
                    let p = visitor_at(v, &t, v.start_step + k).unwrap();
                    seen += 1;
                    assert!(p.y - ext.up >= t.surface, "{name} s{seed}: above the waterline ({})", p.y - ext.up);
                    for s in &screens {
                        assert!(p.y - ext.up >= s.visible.y - 1e-6 && p.y + ext.down <= s.visible.bottom() + 1e-6, "{name} s{seed} {:?}: {} .. {} outside {} .. {}", v.kind, p.y - ext.up, p.y + ext.down, s.visible.y, s.visible.bottom());
                    }
                    if v.kind != Whale {
                        assert!(p.y + ext.down <= highest + 1e-6, "{name} s{seed}: reaches {} below the highest ground {highest}", p.y + ext.down);
                    }
                }
            }
        }
        assert!(seen > 100 && rare > 0, "{name}: {seen}, {rare} rare");
    }
}

#[test]
fn a_whale_swims_above_the_ground_and_high_in_its_band_where_that_fits() {
    for name in ["docked", "row3", "wide-right"] {
        let world = world_of(name);
        let mut whales = 0;
        for seed in 0..100u64 {
            let t = Terrain::new(&world, seed);
            let highest = (0..width(&t) as i32).map(|i| t.ground(t.x_min + f64::from(i) + 0.5)).fold(f64::INFINITY, f64::min);
            let ext = VisitorKind::Whale.extent();
            let lo = test_rule_screens(&world, &t).iter().map(|s| s.visible.y).fold(t.surface, f64::max) + ext.up;
            for v in schedule(&world, &t, &Scene::default(), seed).iter().filter(|v| v.kind == VisitorKind::Whale) {
                whales += 1;
                assert!(v.y + v.bob + ext.down <= highest + 1e-6, "{name} s{seed}: whale reaches below {highest}");
                assert!(v.y <= (lo + highest - ext.down) / 2.0 + 1e-6, "{name} s{seed}: whale at {} in the lower half", v.y);
            }
        }
        assert!(whales > 100, "{name}: {whales}");
    }
}

#[test]
fn a_band_too_small_falls_back_to_the_widest_screen_and_then_centres() {
    // Two screens side by side: a tall narrow one and a short wide one. The body cannot fit
    // the short one, so the widest screen decides; if even that is too short it is centred.
    for h in [60.0, 100.0, 140.0, 400.0] {
        let world = sized_world(1000.0, h, 2000);
        let t = Terrain::new(&world, 3);
        let s = &world.screens[0];
        for seed in 0..20u64 {
            for v in schedule(&world, &t, &Scene::default(), seed).into_iter().filter(|v| matches!(v.kind, Whale | Turtle)) {
                let ext = v.kind.extent();
                let mid = s.visible.y + s.visible.h / 2.0;
                let room = s.visible.h - ext.up - ext.down;
                if room < 0.0 {
                    assert!((v.y + (ext.down - ext.up) / 2.0 - mid).abs() < 1e-6 || v.y - ext.up >= t.surface, "h {h}: {v:?} not centred");
                    assert_eq!(v.bob, 0.0, "h {h}: bobs with no room");
                } else {
                    assert!(v.y - ext.up - v.bob >= s.visible.y - 1e-6 && v.y + ext.down + v.bob <= s.visible.bottom() + 1e-6, "h {h}: {v:?}");
                }
            }
        }
    }
}

#[test]
fn forced_visit_is_at_the_asked_fraction() {
    let world = world_of("docked");
    let t = Terrain::new(&world, 3);
    for kind in [VisitorKind::Whale, VisitorKind::Turtle] {
        let half = kind.extent().half_w;
        for p in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for min_step in [0u64, 100_000] {
                let (v, step) = forced(&world, &t, &Scene::default(), kind, p, min_step.min(SEGMENT_STEPS - 1)).unwrap();
                assert!(step >= min_step.min(SEGMENT_STEPS - 1));
                let x = visitor_at(&v, &t, step).expect("on screen at the step").x;
                let frac = if v.left_to_right { x - (t.x_min - half) } else { (t.x_max + half) - x } / (width(&t) + 2.0 * half);
                assert!((frac - p).abs() < 0.01, "{kind:?} p {p}: {frac}");
            }
        }
    }
}

/// The slots the common lane alone gives: (start step, the whale or turtle there, if it can be there).
fn common_slots(world: &World, t: &Terrain, scene_seed: u64) -> Vec<(u64, Option<Visit>)> {
    let mut rng = Rng::new(mix(scene_seed, VISITOR_LANE));
    let steps = |(a, b): (f64, f64), rng: &mut Rng| rng.range(a * 30.0, b * 30.0) as u64;
    let mut start = steps((20.0, 90.0), &mut rng);
    let mut out = Vec::new();
    while out.len() < MAX_VISITS && start <= SEGMENT_STEPS - 60 * 30 {
        let (kind_roll, dir_roll, y_roll) = (rng.f64(), rng.f64(), rng.f64());
        let gap = steps((240.0, 480.0), &mut rng);
        let kind = if width(t) >= WHALE_MIN_WIDTH && kind_roll < 0.6 { Whale } else { Turtle };
        let visit = (start + crossing_steps(kind, t) < SEGMENT_STEPS)
            .then(|| place(world, t, kind, y_roll))
            .flatten()
            .map(|(y, bob)| Visit { kind, start_step: start, y, left_to_right: dir_roll < 0.5, bob, detail: Detail::None });
        out.push((start, visit));
        start += gap;
    }
    out
}

/// A manta or swordfish meets its row of the fit table: the width, and a real band round its line and bob.
fn assert_crossing_fits(world: &World, t: &Terrain, v: &Visit, at: &str) {
    let w = width(t);
    assert!(w >= 320.0 && (v.kind != Swordfish || w <= 2500.0), "{at}: {:?} in {w} mm", v.kind);
    let e = v.kind.extent();
    let screens = test_rule_screens(world, t);
    let top = screens.iter().map(|s| s.visible.y).fold(t.surface, f64::max);
    let bottom = screens.iter().map(|s| s.visible.bottom()).fold(highest(t), f64::min);
    let room = bottom - top - e.up - e.down;
    let most = if v.kind == Manta { 10.0 } else { 0.0 };
    assert!(room >= -1e-6 && (v.bob - f64::min(most, room / 3.0)).abs() < 1e-6, "{at}: {v:?}, room {room}");
    assert!(v.y - v.bob - e.up >= top - 1e-6 && v.y + v.bob + e.down <= bottom + 1e-6, "{at}: {v:?} outside {top} .. {bottom}");
    assert!(v.moving_steps(t) <= 200 * 30, "{at}: takes {} steps", v.moving_steps(t));
    assert_eq!(v.detail, Detail::None);
}

/// The bottle's column is 30 mm of shown floor that nothing stands on, even, clear of vents, rock and cliffs.
fn assert_bottle_fits(world: &World, t: &Terrain, scene: &Scene, v: &Visit, at: &str) {
    let Detail::Bottle { x } = v.detail else { panic!("{at}: a bottle without a column") };
    let (a, b) = (x - 15.0, x + 15.0);
    let shown = shown_floor(world, t).into_iter().filter(|&s| s > a && s < b).count();
    assert!(shown >= 29, "{at}: {shown} mm of 30 shown at {x}");
    for (lo, hi) in first_steps(scene).into_iter().chain(scene.clusters.iter().copied()) {
        assert!(hi <= a + 1e-6 || lo >= b - 1e-6, "{at}: column {a} .. {b} on {lo} .. {hi}");
    }
    assert!(scene.vents.iter().all(|&s| (s - x).abs() >= 25.0 - 1e-6), "{at}: over a vent");
    let grounds: Vec<f64> = (0..=30).map(|i| t.ground(a + f64::from(i))).collect();
    let (hi, lo) = grounds.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(h, l), &g| (h.min(g), l.max(g)));
    assert!(lo - hi <= 6.0 + 1e-6, "{at}: ground varies {}", lo - hi);
    assert!(t.cliffs().iter().all(|c| c.x <= a || c.x >= b), "{at}: a cliff in the column");
    for (i, &g) in grounds.iter().enumerate().step_by(5) {
        let mut y = t.surface;
        while y < g - 5.0 {
            assert!(t.wall(a + i as f64, y).is_none(), "{at}: rock at {y} over the column");
            y += 5.0;
        }
    }
    assert!((v.y - t.surface).abs() < 1e-9 && v.bob == 0.0, "{at}: {v:?}");
    assert!(v.moving_steps(t) <= 200 * 30, "{at}: sinks for {} steps", v.moving_steps(t));
}

/// Every fixture over 200 real scenes: a slot without a rare visit is the common lane's, each rare kind comes at
/// most once and where it fits, and nothing meets but with a lying bottle.
#[test]
fn a_rare_kind_replaces_only_its_own_slot_and_only_where_it_fits() {
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        let mut kinds = Vec::new();
        for seed in 0..200u64 {
            let s = new_scene(&world, seed, 0);
            let (t, visits, at) = (&s.terrain, &s.scene.visits, format!("{name} s{seed}"));
            let slots = common_slots(&world, t, s.scene_seed);
            for (start, common) in &slots {
                let got = visits.iter().find(|v| v.start_step == *start);
                if got.is_none_or(|v| matches!(v.kind, Whale | Turtle)) {
                    assert_eq!(got, common.as_ref(), "{at}: the slot at {start}");
                }
            }
            for (i, v) in visits.iter().enumerate() {
                assert!(slots.iter().any(|(start, _)| *start == v.start_step), "{at}: {v:?} between slots");
                assert!(v.start_step + v.moving_steps(t) < SEGMENT_STEPS, "{at}: {v:?} still moving at the end");
                if let Some(next) = visits.get(i + 1) {
                    assert!(v.start_step + v.moving_steps(t) < next.start_step, "{at}: {v:?} meets {next:?}");
                }
                if !matches!(v.kind, Whale | Turtle) {
                    assert!(visits.iter().filter(|o| o.kind == v.kind).count() == 1, "{at}: two of {:?}", v.kind);
                    kinds.push(v.kind);
                }
                match v.kind {
                    Manta | Swordfish => assert_crossing_fits(&world, t, v, &at),
                    Bottle => assert_bottle_fits(&world, t, &s.scene, v, &at),
                    Whale | Turtle => {}
                }
            }
        }
        let must: &[VisitorKind] = match name {
            "docked" | "row3" | "wide-right" => &[Manta, Swordfish, Bottle],
            "mobile" => &[Bottle],
            _ => &[],
        };
        assert!(must.iter().all(|k| kinds.contains(k)), "{name}: only {kinds:?}");
        if name == "small" {
            assert!(!kinds.contains(&Manta) && !kinds.contains(&Swordfish), "{name}: {kinds:?}");
        }
    }
}

/// The pinned hashes and pixels of seed 7 cover its whole schedule.
#[test]
fn seed_7_has_no_rare_visit_on_any_fixture() {
    for name in fixtures::scene_worlds() {
        let (_, scene) = scene_of(&world_of(name), 7);
        assert!(scene.visits.iter().all(|v| matches!(v.kind, Whale | Turtle)), "{name}: {:?}", scene.visits);
    }
}

#[test]
fn the_cuts_and_their_shares_are_the_spec_s() {
    let cuts = [(0.0, Some(Manta)), (0.0899, Some(Manta)), (0.09, None), (0.3099, None), (0.31, Some(Bottle)), (0.3499, Some(Bottle)), (0.35, None), (0.36, Some(Swordfish)), (0.3699, Some(Swordfish)), (0.37, None), (0.999, None)];
    for (roll, kind) in cuts {
        assert_eq!(rare_kind(roll), kind, "roll {roll}");
    }
    // What the lane really draws over 3,000 seeds, five slots each.
    let rolls: Vec<f64> = (0..3000u64)
        .flat_map(|seed| {
            let mut rng = Rng::new(mix(mix(seed, 0), RARE_LANE));
            std::array::from_fn::<f64, 5, _>(|_| rng.f64())
        })
        .collect();
    for (kind, weight, slack) in [(Manta, 0.09, 0.008), (Bottle, 0.04, 0.005), (Swordfish, 0.01, 0.003)] {
        let share = rolls.iter().filter(|&&r| rare_kind(r) == Some(kind)).count() as f64 / rolls.len() as f64;
        assert!((share - weight).abs() < slack, "{kind:?}: {share}");
    }
}

#[test]
fn the_bottle_sinks_from_the_surface_onto_its_column_and_stays() {
    for name in ["docked", "mobile"] {
        let world = world_of(name);
        for seed in 0..12u64 {
            let (t, scene) = scene_of(&world, seed);
            let Some((v, _)) = forced(&world, &t, &scene, Bottle, 0.0, 100) else { continue };
            let Detail::Bottle { x } = v.detail else { panic!("{v:?}") };
            assert!(bottle_at(&v, &t, v.start_step - 1).is_none());
            assert!(visitor_at(&v, &t, v.start_step).is_none(), "the bottle does not cross");
            let first = bottle_at(&v, &t, v.start_step).unwrap();
            assert!((first.pos.y - t.surface).abs() < 1e-9 && !first.lying, "{first:?}");
            let (mut last, mut landed, mut tilts) = (first, None, std::collections::BTreeSet::new());
            for k in v.start_step..SEGMENT_STEPS {
                let b = bottle_at(&v, &t, k).unwrap();
                assert!((b.pos.x - last.pos.x).hypot(b.pos.y - last.pos.y) <= 1.0, "{name} s{seed}: jumps at {k}");
                assert!((b.pos.x - x).abs() <= 5.0, "{name} s{seed}: strays to {}", b.pos.x);
                tilts.insert(b.tilt);
                if let Some(at) = landed {
                    assert_eq!(b, at, "{name} s{seed}: moves after landing");
                } else if b.lying {
                    landed = Some(b);
                }
                last = b;
            }
            let at = landed.expect("it lands");
            let low = t.ground_range(x - 15.0, x + 15.0).unwrap().1;
            assert!(at.tilt == 0 && at.pos.x == x && (at.pos.y - low).abs() < 1e-9, "{name} s{seed}: {at:?}, ground {low}");
            assert_eq!(tilts.into_iter().collect::<Vec<_>>(), [-1, 0, 1], "{name} s{seed}: it rocks");
        }
    }
    let world = world_of("docked");
    let (t, scene) = scene_of(&world, 1);
    let (whale, step) = forced(&world, &t, &scene, Whale, 0.5, 0).unwrap();
    assert!(bottle_at(&whale, &t, step).is_none());
}

#[test]
fn every_kind_can_be_forced_to_any_point_at_any_time() {
    let world = world_of("docked");
    let (t, scene) = scene_of(&world, 1);
    let last = SEGMENT_STEPS - 1;
    for kind in VisitorKind::ALL {
        for p in [0.0, 0.5, 1.0] {
            for min_step in [0, last] {
                let (v, step) = forced(&world, &t, &scene, kind, p, min_step).expect("docked holds every kind");
                assert!(step >= min_step && step <= last, "{kind:?} p {p}: step {step}");
                let span = if kind == Bottle { v.moving_steps(&t) + 10 * 30 } else { v.steps(&t) };
                assert_eq!(step - v.start_step, (p * span as f64).round() as u64, "{kind:?} p {p}");
                let sim = Sim::with_forced_visit(world.clone(), 1, min_step, kind, p).unwrap();
                assert_eq!((sim.state.segment, sim.state.local_step), (0, step), "{kind:?} p {p}");
                assert_eq!(sim.state.scene.visits, [v], "{kind:?} p {p}: the visit is lost");
            }
        }
        assert_eq!(VisitorKind::parse(kind.name()), Some(kind));
    }
    let small = world_of("small");
    assert!(Sim::with_forced_visit(small, 3, 0, Manta, 0.5).is_none());
}
