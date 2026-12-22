use super::*;
use crate::fixtures;
use crate::sim::testkit::{first_steps, shown_floor, sized_world, world_of};
use crate::sim::{new_scene, Sim};
use VisitorKind::{Boat, Bottle, Diver, Dolphins, Manta, Shark, Swordfish, Turtle, Whale};

/// The kinds that cross the whole tank on a line (`visitor_at`).
fn crosses(v: &&Visit) -> bool {
    matches!(v.kind, Whale | Turtle | Manta | Swordfish | Shark)
}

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
            for v in scene.visits.iter().filter(crosses) {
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
        for v in scene.visits.iter().filter(crosses) {
            seen.push(v.kind);
            let n = crossing_steps(v.kind, &t);
            let per_step = match v.kind {
                Manta => 26.0 * DT,
                Shark => 45.0 * DT,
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
    assert!([Whale, Turtle, Manta, Swordfish, Shark].iter().all(|k| seen.contains(k)), "{seen:?}");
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
            for v in scene.visits.iter().filter(crosses) {
                let ext = v.kind.extent();
                rare += usize::from(matches!(v.kind, Manta | Swordfish | Shark));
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

/// A manta, swordfish or shark meets its row of the fit table: the width, and a real band round its line and bob.
fn assert_crossing_fits(world: &World, t: &Terrain, v: &Visit, at: &str) {
    let w = width(t);
    let least = if v.kind == Shark { 500.0 } else { 320.0 };
    assert!(w >= least && (v.kind != Swordfish || w <= 2500.0), "{at}: {:?} in {w} mm", v.kind);
    let e = v.kind.extent();
    let screens = test_rule_screens(world, t);
    let top = screens.iter().map(|s| s.visible.y).fold(t.surface, f64::max);
    let bottom = screens.iter().map(|s| s.visible.bottom()).fold(highest(t), f64::min);
    let room = bottom - top - e.up - e.down;
    let most = match v.kind {
        Manta => 10.0,
        Shark => 6.0,
        _ => 0.0,
    };
    // The shark keeps to the upper half of its band.
    assert!(v.kind != Shark || v.y <= (top + e.up + bottom - e.down) / 2.0 + 1e-6, "{at}: {v:?} low in {top} .. {bottom}");
    assert!(room >= -1e-6 && (v.bob - f64::min(most, room / 3.0)).abs() < 1e-6, "{at}: {v:?}, room {room}");
    assert!(v.y - v.bob - e.up >= top - 1e-6 && v.y + v.bob + e.down <= bottom + 1e-6, "{at}: {v:?} outside {top} .. {bottom}");
    assert!(v.moving_steps(t) <= 200 * 30, "{at}: takes {} steps", v.moving_steps(t));
    assert_eq!(v.detail, Detail::None);
}

/// The bottle's column is 30 mm of shown floor that nothing stands on, even, clear of vents, rock and cliffs.
fn assert_bottle_fits(world: &World, t: &Terrain, scene: &Scene, v: &Visit, at: &str) {
    let Detail::Bottle { x } = v.detail else { panic!("{at}: a bottle without a column") };
    assert_free_floor(world, t, scene, x, 15.0, at);
    assert!(scene.vents.iter().all(|&s| (s - x).abs() >= 25.0 - 1e-6), "{at}: over a vent");
    assert!((v.y - t.surface).abs() < 1e-9 && v.bob == 0.0, "{at}: {v:?}");
    assert!(v.moving_steps(t) <= 200 * 30, "{at}: sinks for {} steps", v.moving_steps(t));
}

fn surface_screens<'a>(world: &'a World, t: &'a Terrain) -> impl Iterator<Item = &'a Screen> {
    world.screens.iter().filter(move |s| !s.mirror && s.visible.y - t.surface <= 12.0)
}

/// A boat's tank is wide enough and shows its surface; its anchor's column is 20 mm of free, even, open floor with
/// the stopped hull in the tank.
fn assert_boat_fits(world: &World, t: &Terrain, scene: &Scene, v: &Visit, at: &str) {
    assert!(width(t) >= 320.0 && surface_screens(world, t).next().is_some(), "{at}: a boat");
    assert!((v.y - t.surface).abs() < 1e-9 && v.bob == 0.0 && v.steps(t) <= 200 * 30, "{at}: {v:?}");
    let Detail::Boat { anchor } = v.detail else { panic!("{at}: {v:?}") };
    let Some(Anchor { x, stay }) = anchor else { return };
    assert!((40 * 30..=70 * 30).contains(&stay), "{at}: stays {stay}");
    let centre = if v.left_to_right { x - 72.0 } else { x + 72.0 };
    assert!(centre - 80.0 >= t.x_min - 1e-6 && centre + 80.0 <= t.x_max + 1e-6, "{at}: hull at {centre} leaves the tank");
    assert_free_floor(world, t, scene, x, 10.0, at);
}

/// `x` ± `half` is shown floor that nothing stands on, even, with no cliff in it and no rock over it.
fn assert_free_floor(world: &World, t: &Terrain, scene: &Scene, x: f64, half: f64, at: &str) {
    let (a, b) = (x - half, x + half);
    let shown = shown_floor(world, t).into_iter().filter(|&s| s > a && s < b).count();
    assert!(shown as f64 >= 2.0 * half - 1.0, "{at}: {shown} mm shown at {x}");
    for (lo, hi) in first_steps(scene).into_iter().chain(scene.clusters.iter().copied()) {
        assert!(hi <= a + 1e-6 || lo >= b - 1e-6, "{at}: column {a} .. {b} on {lo} .. {hi}");
    }
    let grounds: Vec<f64> = (0..=(2.0 * half) as i32).map(|i| t.ground(a + f64::from(i))).collect();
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
}

/// Each dive is wholly on a screen that can hold one, and the centres run the way the pod goes.
fn assert_dolphins_fit(world: &World, t: &Terrain, v: &Visit, at: &str) {
    let Detail::Dolphins { cx } = v.detail else { panic!("{at}: {v:?}") };
    for x in cx {
        let holds = |s: &Screen| {
            let (a, b) = (s.visible.x, s.visible.right());
            s.visible.w >= 320.0 && x >= a + 138.0 - 1e-6 && x <= b - 138.0 + 1e-6 && (0..=s.visible.w as i32).all(|i| t.ground(a + f64::from(i)) - t.surface >= 150.0)
        };
        assert!(surface_screens(world, t).any(holds), "{at}: no screen holds a dive at {x}");
    }
    let ordered = cx.windows(2).all(|w| if v.left_to_right { w[0] < w[1] } else { w[0] > w[1] });
    assert!(ordered, "{at}: {cx:?}, left to right {}", v.left_to_right);
}

/// Every fixture over 200 real scenes: a slot without a rare visit is the common lane's, each rare kind comes at
/// most once and where it fits, and nothing meets but with a lying bottle.
#[test]
fn a_rare_kind_replaces_only_its_own_slot_and_only_where_it_fits() {
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        let mut kinds = Vec::new();
        let mut anchors = std::collections::BTreeSet::new();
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
                    Manta | Swordfish | Shark => assert_crossing_fits(&world, t, v, &at),
                    Diver => assert_diver_fits(t, &s.scene, v, &at),
                    Bottle => assert_bottle_fits(&world, t, &s.scene, v, &at),
                    Boat => {
                        assert_boat_fits(&world, t, &s.scene, v, &at);
                        anchors.insert(matches!(v.detail, Detail::Boat { anchor: Some(_) }));
                    }
                    Dolphins => assert_dolphins_fit(&world, t, v, &at),
                    Whale | Turtle => {}
                }
            }
        }
        let must: &[VisitorKind] = match name {
            "docked" | "row3" | "wide-right" => &[Manta, Swordfish, Bottle, Boat, Dolphins, Shark, Diver],
            "mobile" => &[Bottle, Boat, Dolphins, Diver],
            _ => &[],
        };
        assert!(must.iter().all(|k| kinds.contains(k)), "{name}: only {kinds:?}");
        if name == "small" {
            assert!([Manta, Swordfish, Boat, Shark, Diver].iter().all(|k| !kinds.contains(k)), "{name}: {kinds:?}");
        }
        assert_eq!(kinds.contains(&Boat), name != "small", "{name}: {kinds:?}");
        assert_eq!(kinds.contains(&Dolphins), !["tiny", "small", "lowres"].contains(&name), "{name}: {kinds:?}");
        if name == "docked" {
            assert_eq!(anchors.len(), 2, "boats with and without an anchor: {anchors:?}");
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
    let cuts = [(0.0, Some(Manta)), (0.0899, Some(Manta)), (0.09, Some(Dolphins)), (0.1799, Some(Dolphins)), (0.18, Some(Boat)), (0.2699, Some(Boat)), (0.27, Some(Shark)), (0.3099, Some(Shark)), (0.31, Some(Bottle)), (0.3499, Some(Bottle)), (0.35, Some(Diver)), (0.3599, Some(Diver)), (0.36, Some(Swordfish)), (0.3699, Some(Swordfish)), (0.37, None), (0.999, None)];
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
    for (kind, weight, slack) in [(Manta, 0.09, 0.008), (Dolphins, 0.09, 0.008), (Boat, 0.09, 0.008), (Shark, 0.04, 0.005), (Bottle, 0.04, 0.005), (Diver, 0.01, 0.003), (Swordfish, 0.01, 0.003)] {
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
    for kind in [Manta, Boat, Dolphins, Shark, Diver] {
        assert!(Sim::with_forced_visit(small.clone(), 3, 0, kind, 0.5).is_none(), "{kind:?}");
    }
}

/// The boat visits of 200 docked scenes, and each of them the other way round (the anchor's column is free either way).
fn docked_boats() -> Vec<(std::sync::Arc<Terrain>, Visit)> {
    let world = world_of("docked");
    let mut out = Vec::new();
    for seed in 0..200u64 {
        let (t, scene) = scene_of(&world, seed);
        out.extend(scene.visits.iter().filter(|v| v.kind == Boat).map(|v| (t.clone(), v.clone())));
    }
    out
}

#[test]
fn the_boat_runs_one_way_and_stops_only_to_anchor() {
    let boats = docked_boats();
    let mut seen = std::collections::BTreeSet::new();
    for (t, v) in &boats {
        let Detail::Boat { anchor } = v.detail else { panic!("{v:?}") };
        seen.insert((anchor.is_some(), v.left_to_right));
        let n = v.steps(t);
        let at = |k: u64| boat_at(v, t, v.start_step + k).unwrap();
        assert!(boat_at(v, t, v.start_step - 1).is_none() && boat_at(v, t, v.start_step + n + 1).is_none());
        assert!(visitor_at(v, t, v.start_step).is_none() && bottle_at(v, t, v.start_step).is_none());
        // Hull and shade, which reaches 0.42 x 300 mm further right, are outside at both ends.
        for x in [at(0).x, at(n).x] {
            assert!(x + 80.0 + 126.0 <= t.x_min || x - 80.0 >= t.x_max - 1e-6, "{v:?}: {x} in the tank at an end");
        }
        let sign = if v.left_to_right { 1.0 } else { -1.0 };
        let (mut last, mut stopped, mut lain) = (at(0), 0u64, 0u64);
        for k in 1..=n {
            let b = at(k);
            let dx = sign * (b.x - last.x);
            assert!((0.0..=40.0 * DT + 1e-9).contains(&dx), "{v:?}: moves {dx} at {k}");
            // Braking and pulling away are even: the speed never jumps.
            if k < n - 1 && k > 1 {
                let before = sign * (last.x - at(k - 2).x);
                assert!((dx - before).abs() <= 20.0 * DT * DT + 1e-9, "{v:?}: speed jumps at {k}");
            }
            if let (Some(p), Some(q)) = (last.anchor, b.anchor) {
                assert!((p.y - q.y).abs() <= 2.0 + 1e-9 && p.x == q.x, "{v:?}: the anchor jumps at {k}");
            }
            if dx == 0.0 {
                stopped += 1;
                assert!(anchor.is_some(), "{v:?}: stops without an anchor");
            }
            if let Some(p) = b.anchor {
                let a = anchor.unwrap();
                assert!(dx.abs() < 1e-9 && p.x == a.x && (b.x + sign * 72.0 - a.x).abs() < 1e-9, "{v:?} at {k}: {b:?}");
                if last.anchor.is_none() {
                    assert!(p.y - t.surface <= 2.0 + 1e-9, "{v:?}: the anchor appears at {}", p.y);
                }
            } else if let Some(p) = last.anchor {
                assert!((p.y - t.surface).abs() < 1e-9, "{v:?}: the anchor vanishes at {}", p.y);
            }
            if let Some(landed) = b.landed {
                let a = anchor.unwrap();
                let low = t.ground_range(a.x - 10.0, a.x + 10.0).unwrap().1;
                assert!(landed == lain && (b.anchor.unwrap().y - low).abs() < 1e-9, "{v:?}: {b:?}, ground {low}");
                lain += 1;
            }
            last = b;
        }
        match anchor {
            Some(a) => assert!(lain == a.stay && stopped > a.stay, "{v:?}: lay {lain}, stood {stopped}"),
            None => assert_eq!((lain, stopped), (0, 0)),
        }
    }
    assert_eq!(seen.len(), 4, "with and without an anchor, both ways: {seen:?}");
}

#[test]
fn the_anchor_keeps_clear_of_an_earlier_bottle() {
    let world = world_of("docked");
    let mut tried = 0;
    for seed in 0..10u64 {
        let (t, scene) = scene_of(&world, seed);
        for ltr in [true, false] {
            for roll in [0.0, 0.3, 0.7] {
                let boat = |earlier: &[Visit]| rare_visit(&world, &t, &scene, earlier, Boat, ltr, 0.5, [0.0, roll, 0.5]).and_then(|v| match v.detail {
                    Detail::Boat { anchor } => anchor.map(|a| a.x),
                    _ => None,
                });
                let Some(free) = boat(&[]) else { continue };
                let bottle = Visit { kind: Bottle, start_step: 0, y: t.surface, left_to_right: ltr, bob: 0.0, detail: Detail::Bottle { x: free + 5.0 } };
                if let Some(x) = boat(&[bottle]) {
                    assert!((x - free - 5.0).abs() >= 40.0, "s{seed}: anchor at {x}, bottle at {}", free + 5.0);
                    tried += 1;
                }
            }
        }
    }
    assert!(tried > 20, "{tried}");
}

#[test]
fn the_dolphins_dive_loop_and_leave_without_a_jump_clear_of_rock() {
    let mut seen = std::collections::BTreeSet::new();
    for name in ["docked", "row3", "wide-right", "mobile"] {
        let world = world_of(name);
        for seed in 0..200u64 {
            let (t, scene) = scene_of(&world, seed);
            let Some(v) = scene.visits.iter().find(|v| v.kind == Dolphins) else { continue };
            seen.insert(v.left_to_right);
            let sign = if v.left_to_right { 1.0 } else { -1.0 };
            let Detail::Dolphins { cx } = v.detail else { panic!("{v:?}") };
            let mut deepest: f64 = 0.0;
            let mut paths = [Vec::new(), Vec::new(), Vec::new()];
            for k in 0..=v.steps(&t) {
                for (i, path) in paths.iter_mut().enumerate() {
                    if let Some(d) = dolphin_at(v, &t, v.start_step + k, i) {
                        path.push((k, d));
                    }
                }
            }
            assert!(dolphin_at(v, &t, v.start_step, 3).is_none() && dolphin_at(v, &t, v.start_step - 1, 0).is_none());
            for (i, path) in paths.iter().enumerate() {
                let dives: Vec<&[(u64, DolphinAt)]> = path.chunk_by(|a, b| a.0 + 1 == b.0).collect();
                assert_eq!(dives.len(), 3, "{name} s{seed}");
                for (n, dive) in dives.into_iter().enumerate() {
                    assert_eq!(dive[0].0, 195 * n as u64 + 18 * i as u64, "{name} s{seed}: dive {n} of {i}");
                    // Nose and tail, 34 mm from the middle.
                    let ends = |d: &DolphinAt| {
                        let along = V2::new(sign * d.heading.cos(), d.heading.sin()) * 34.0;
                        [d.pos + along, d.pos - along]
                    };
                    for d in [&dive[0].1, &dive[dive.len() - 1].1] {
                        assert!(ends(d).iter().all(|p| p.y <= t.surface + 1e-6), "{name} s{seed}: ends under water {d:?}");
                    }
                    let screen = surface_screens(&world, &t).find(|s| cx[n] > s.visible.x && cx[n] < s.visible.right()).unwrap();
                    let mut turned = 0.0;
                    for w in dive.windows(3) {
                        let step = w[2].1.pos - w[1].1.pos;
                        assert!(step.x.hypot(step.y) <= 5.0 + 1e-9, "{name} s{seed}: jumps {step:?}");
                        // The way it went over two steps is the way it pointed between them.
                        let went = w[2].1.pos - w[0].1.pos;
                        let off = (went.y.atan2(sign * went.x) - w[1].1.heading + 3.0 * std::f64::consts::PI) % std::f64::consts::TAU - std::f64::consts::PI;
                        assert!(off.abs() < 0.07 && w[1].1.heading.abs() <= std::f64::consts::PI, "{name} s{seed}: heading off by {off}");
                        let turn = (w[2].1.heading - w[1].1.heading + 3.0 * std::f64::consts::PI) % std::f64::consts::TAU - std::f64::consts::PI;
                        assert!(turn <= 1e-9, "{name} s{seed}: turns nose down");
                        turned -= turn;
                    }
                    assert!((turned.to_degrees() - 470.0).abs() < 8.0, "{name} s{seed}: turned {}", turned.to_degrees());
                    for (_, d) in dive {
                        deepest = deepest.max(d.pos.y - t.surface);
                        for i in 0..16 {
                            let (s, c) = (f64::from(i) * std::f64::consts::TAU / 16.0).sin_cos();
                            let p = d.pos + V2::new(c, s) * 38.0;
                            assert!(t.wall(p.x, p.y).is_none() && p.y < t.ground(p.x), "{name} s{seed}: in rock or sand at {p:?}");
                        }
                        for p in ends(d).into_iter().filter(|p| p.y > t.surface) {
                            assert!(p.x >= screen.visible.x && p.x <= screen.visible.right(), "{name} s{seed}: off its screen at {p:?}");
                        }
                    }
                }
            }
            assert!((deepest - 124.0).abs() < 0.2, "{name} s{seed}: deepest {deepest}");
            // The other way is the same dive mirrored round its centre.
            let mut other = v.clone();
            other.left_to_right = !v.left_to_right;
            for &(k, d) in paths[0].iter().step_by(7) {
                let m = dolphin_at(&other, &t, v.start_step + k, 0).unwrap();
                let c = cx[(k / 195) as usize];
                assert!((m.pos.x + d.pos.x - 2.0 * c).abs() < 1e-9 && m.pos.y == d.pos.y && m.heading == d.heading);
            }
            let last = paths[2].last().unwrap().0;
            assert_eq!(v.steps(&t), last + 75, "{name} s{seed}: the visit ends with the last bubble");
        }
    }
    assert_eq!(seen.len(), 2);
}

/// No fixture has a screen wide enough for a dive and too shallow for one, so: tanks of every height.
#[test]
fn dolphins_need_150_mm_of_water_under_the_surface() {
    let (mut dived, mut refused) = (0, 0);
    for h in (150..=320).step_by(10) {
        let world = sized_world(1000.0, f64::from(h), 2000);
        for seed in 0..5u64 {
            let (t, scene) = scene_of(&world, seed);
            let water = highest(&t) - t.surface;
            match forced(&world, &t, &scene, Dolphins, 0.5, 0) {
                Some(_) => {
                    assert!(water >= 150.0, "h {h} s{seed}: dolphins in {water} mm of water");
                    dived += 1;
                }
                None => refused += 1,
            }
        }
    }
    assert!(dived > 0 && refused > 0, "{dived} dived, {refused} refused");
}

/// The diver's chest is the scene's, he hovers beside and over it in 60 mm of water or more, and both his lines cross
/// the surface on their own side of it (the way out may be the way in again).
fn assert_diver_fits(t: &Terrain, scene: &Scene, v: &Visit, at: &str) {
    let Detail::Diver { piece, enter, hover, leave } = v.detail else { panic!("{at}: {v:?}") };
    let chest = &scene.pieces[piece];
    assert_eq!(chest.kind, crate::sim::PieceKind::Chest, "{at}");
    let side = if v.left_to_right { -1.0 } else { 1.0 };
    assert!((hover.x - chest.x - side * 28.0).abs() < 1e-9 && (hover.y - t.ground(chest.x) + 45.0).abs() < 1e-9, "{at}: hovers at {hover:?}, chest at {}", chest.x);
    assert!(hover.y - t.surface >= 60.0 - 1e-9, "{at}: hovers at {}", hover.y);
    assert!(enter.y == t.surface && leave.y == t.surface, "{at}: {enter:?} {leave:?}");
    // How much further out than the hover point of its side of the chest each line crosses the surface.
    let out = side * (enter.x - hover.x);
    assert!((0.0..=160.0 + 1e-9).contains(&out), "{at}: enters {out} mm out");
    let out = -side * (leave.x - chest.x) - 28.0;
    assert!((-1e-9..=160.0 + 1e-9).contains(&out) || leave == enter, "{at}: leaves at {leave:?}");
}

#[test]
fn the_shark_is_on_its_line_before_and_after_its_visit() {
    let world = world_of("docked");
    let (t, scene) = scene_of(&world, 85);
    let v = scene.visits.iter().find(|v| v.kind == Shark).expect("seed 85 has a shark");
    for left_to_right in [v.left_to_right, !v.left_to_right] {
        let visits = [Visit { left_to_right, ..v.clone() }];
        let (start, n) = (v.start_step, crossing_steps(Shark, &t));
        let at = |k: u64| shark_at(&visits, &t, k);
        for k in start..=start + n {
            assert_eq!(at(k), visitor_at(&visits[0], &t, k), "step {k}");
        }
        for k in start - 110..start + n + 110 {
            let (a, b) = (at(k).expect("near the tank"), at(k + 1).expect("near the tank"));
            assert!((b - a).len() <= 1.6, "ltr {left_to_right}: jumps at {k}");
        }
        for k in [0, start - 112, start + n + 112, SEGMENT_STEPS - 1] {
            assert_eq!(at(k), None, "ltr {left_to_right}: step {k}");
        }
    }
    assert_eq!(shark_at(&[], &t, 0), None);
}

#[test]
fn fear_is_full_within_156_mm_and_gone_at_260() {
    let shark = Some(V2::new(100.0, 50.0));
    for (d, k) in [(0.0, 1.0), (156.0, 1.0), (208.0, 0.5), (260.0, 0.0), (900.0, 0.0)] {
        assert!((fear(shark, V2::new(100.0 + d, 50.0)) - k).abs() < 1e-9, "at {d} mm");
    }
    assert_eq!(fear(None, V2::new(100.0, 50.0)), 0.0);
}

/// Every scene with a chest, both ways: a smooth run from over the surface to over it, standing at the chest while he
/// works, the lid shut but in `lid_window`.
#[test]
fn the_diver_comes_down_opens_the_chest_and_leaves() {
    let mut ways = std::collections::BTreeSet::new();
    for name in ["docked", "row3", "mobile"] {
        let world = world_of(name);
        for seed in 0..200u64 {
            let (t, scene) = scene_of(&world, seed);
            for ltr in [true, false] {
                let Some(v) = rare_visit(&world, &t, &scene, &[], Diver, ltr, 0.5, [0.5; 3]) else { continue };
                let at = format!("{name} s{seed} ltr {ltr}");
                let v = Visit { start_step: 100, ..v };
                assert_diver_fits(&t, &scene, &v, &at);
                let Detail::Diver { enter, hover, leave, .. } = v.detail else { panic!("{at}: {v:?}") };
                for end in [enter, leave] {
                    let n = (hover - end).len().ceil();
                    for i in 0..=n as u32 {
                        let p = end + (hover - end) * (f64::from(i) / n);
                        for p in [p, p + V2::new(-11.0, 0.0), p + V2::new(11.0, 0.0), p + V2::new(0.0, 11.0)] {
                            assert!(t.wall(p.x, p.y).is_none() && p.y < t.ground(p.x), "{at}: rock or sand at {p:?}");
                        }
                    }
                }
                ways.insert((v.left_to_right == ltr, leave == enter));
                assert!(visitor_at(&v, &t, v.start_step).is_none() && diver_at(&v, &t, v.start_step - 1).is_none());
                let run: Vec<(u64, DiverAt)> = (v.start_step..=v.start_step + v.steps(&t)).map_while(|k| Some((k, diver_at(&v, &t, k)?))).collect();
                let (last, end) = run[run.len() - 1];
                assert_eq!(last + 60, v.start_step + v.steps(&t), "{at}: 60 steps of bubbles after him");
                assert!(diver_at(&v, &t, last + 1).is_none());
                assert!(run[0].1.pos.y < t.surface && end.pos.y < t.surface, "{at}: pops in or out, {:?} {:?}", run[0].1.pos, end.pos);
                let (from, to) = lid_window(&v, &t).unwrap();
                for w in run.windows(2) {
                    let ((k, a), (_, b)) = (w[0], w[1]);
                    assert!((b.pos - a.pos).len() <= 1.6, "{at}: moves {} at {k}", (b.pos - a.pos).len());
                    assert!((b.heading - a.heading).abs() <= 0.1, "{at}: turns {} at {k}", b.heading - a.heading);
                    assert!((b.lid - a.lid).abs() <= 1, "{at}: the lid jumps at {k}");
                }
                for &(k, d) in &run {
                    assert!((0..=4).contains(&d.lid) && (d.lid > 0) == (from..=to).contains(&k), "{at}: lid {} at {k}", d.lid);
                    assert!(!d.glint || d.lid == 4, "{at}: glints over a lid at {}", d.lid);
                    if d.working {
                        assert!(d.pos == hover && d.faces_right == v.left_to_right, "{at}: {d:?}");
                    }
                }
                assert_eq!(run.iter().filter(|(_, d)| d.glint).count(), 150, "{at}");
                assert!(run.iter().any(|(_, d)| d.working && (d.heading + std::f64::consts::FRAC_PI_2).abs() < 1e-9), "{at}: never upright");
                assert_eq!(end.faces_right, v.left_to_right != (leave == enter && enter.x != hover.x), "{at}");
            }
        }
    }
    // His own side and the other one; out over the chest and back the way he came.
    assert!(ways.iter().any(|w| !w.0) && ways.iter().any(|w| w.1) && ways.iter().any(|w| !w.1), "{ways:?}");
}
