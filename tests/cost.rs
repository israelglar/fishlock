use fishlock::calendar::{days_from_civil, LocalClock, DAY};
use fishlock::fixtures;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::{anchor_window, boat_at, forced_visit, Anchor, Detail, Mode, Picks, ResidentKind, Sim, Visit, VisitorKind, SEGMENT_STEPS, STEP_HZ};
use std::sync::Arc;
use fishlock::world::World;
use std::time::Instant;

/// Ten seconds of the saver at its step rate.
const FRAMES: u64 = 300;
/// Seeds start at different times in the segment; seed 1 starts a second before the chest's
/// bubble burst (every 9 s, 0.7 s long), so its ten seconds contain one.
const STARTS: [u64; 6] = [270 * 20 - 30, 3_000, 9_001, 17_777, 26_500, 41_234];
/// Attempts at the timing, best one kept: a busy machine only makes one slower.
const REPEATS: usize = 3;

const EXTERNAL_MAX: f64 = 0.08;
const LAPTOP_MAX: f64 = 0.14;
const FULL_FRAME: f64 = 0.4;
const DRAW_P99_MS: f64 = 4.0;

struct Run {
    /// Mean changed share of the screen, worst frame share, most rects in a frame.
    mean: f64,
    worst: f64,
    rects: usize,
    /// Draw time per frame, ms, sorted.
    ms: Vec<f64>,
}

/// What crosses the tank during a run.
#[derive(Clone, Copy)]
enum Crossing {
    /// Nothing: the limits are defined for frames without a visitor, so the scene's own visits are cleared.
    None,
    /// One visitor. A whale, turtle or manta is 10% of the screen's width inside its left edge when the run starts;
    /// a swordfish starts with the run, so the whole visit is in it; a bottle, over the middle of the screen, enters
    /// its top as the run starts. A boat, without an anchor, has its hull's centre there. A pod on an external starts
    /// a dive over the middle of it with the run (two dives fit in it); on the laptop, where it never dives, its visit
    /// starts with the run.
    Visitor(VisitorKind),
    /// A boat that stands with its bow over the middle of the screen: its anchor leaves the hull as the run starts.
    Anchoring,
}

/// The visit of a run of `FRAMES` frames of screen `i` that begins at `start`; `sim` is at that step.
fn crossing_visit(world: &World, i: usize, sim: &Sim, start: u64, kind: VisitorKind) -> Visit {
    let s = &world.screens[i];
    let t = &sim.state.terrain;
    let x0 = s.visible.x + 0.1 * s.visible.w;
    let mid = s.visible.x + s.visible.w / 2.0;
    // Made here: not every scene has free floor for a bottle or an anchor (docked seed 3 has none).
    let by_hand = |start_step, detail| Visit { kind, start_step, y: t.surface, left_to_right: true, bob: 0.0, detail };
    match kind {
        VisitorKind::Bottle => {
            // It leaves the surface this many steps before it reaches the screen's top row, at 14 mm/s.
            let fall = ((s.visible.y - t.surface).max(0.0) / 14.0 * STEP_HZ as f64).round() as u64;
            by_hand(start.checked_sub(fall).expect("the run starts late enough"), Detail::Bottle { x: mid })
        }
        VisitorKind::Boat => {
            let mut v = by_hand(0, Detail::Boat { anchor: None });
            let there = (0..SEGMENT_STEPS).find(|&k| boat_at(&v, t, k).is_some_and(|b| b.x >= x0)).expect("the boat passes");
            v.start_step = start.checked_sub(there).expect("the run starts late enough");
            v
        }
        VisitorKind::Dolphins if s.px.w == 2560 && s.px.h == 1440 => by_hand(start, Detail::Dolphins { cx: [mid; 3] }),
        _ => {
            let half = kind.extent().half_w;
            let p = match kind {
                VisitorKind::Swordfish | VisitorKind::Dolphins => 0.0,
                _ => (x0 - (t.x_min - half)) / (t.x_max - t.x_min + 2.0 * half),
            };
            forced_visit(world, t, &sim.state.scene, kind, p, start).expect("docked seeds 1-3 hold every crossing kind").0
        }
    }
}

/// The boat of `Crossing::Anchoring`.
fn anchoring_visit(world: &World, i: usize, sim: &Sim, start: u64) -> Visit {
    let t = &sim.state.terrain;
    let x = world.screens[i].visible.x + world.screens[i].visible.w / 2.0;
    let detail = Detail::Boat { anchor: Some(Anchor { x, stay: 40 * STEP_HZ }) };
    let mut v = Visit { kind: VisitorKind::Boat, start_step: 0, y: t.surface, left_to_right: true, bob: 0.0, detail };
    // Its first step out of the hull, counted from the visit's start.
    let (out, _) = anchor_window(&v, t).expect("it anchors");
    v.start_step = start.checked_sub(out - 1).expect("the run starts late enough");
    v
}

/// `FRAMES` frames of screen `i` of `docked`, after one warm-up frame.
fn run(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing) -> Run {
    run_with(world, i, seed, start, hour, crossing, LocalClock::none())
}

/// `run` with a calendar clock (events draw only when it has a date).
fn run_with(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing, clock: LocalClock) -> Run {
    run_picked(world, i, seed, start, hour, crossing, clock, Picks::default())
}

/// `run_with` with the scenes' residents picked by `picks`.
#[allow(clippy::too_many_arguments)]
fn run_picked(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing, clock: LocalClock, picks: Picks) -> Run {
    let s = &world.screens[i];
    let vp = Viewport::new(s, s.px.w, s.px.h);
    let area = (s.px.w * s.px.h) as f64;
    let mut sim = Sim::with_residents(world.clone(), seed, start, clock, picks);
    let mut scene = (*sim.state.scene).clone();
    scene.visits.clear();
    match crossing {
        Crossing::None => {}
        Crossing::Visitor(kind) => scene.visits.push(crossing_visit(world, i, &sim, start, kind)),
        Crossing::Anchoring => scene.visits.push(anchoring_visit(world, i, &sim, start)),
    }
    sim.state.scene = Arc::new(scene);
    let mut r = PixelRenderer::default();
    r.prepare(world, &vp);
    let mut fb = Framebuffer::new(s.px.w, s.px.h);
    r.draw(&sim.state, hour, &mut fb);
    let (mut sum, mut worst, mut rects, mut ms) = (0.0, 0.0f64, 0, Vec::new());
    for f in 1..=FRAMES {
        sim.advance_to(start + f);
        let t = Instant::now();
        let d = r.draw(&sim.state, hour, &mut fb);
        ms.push(t.elapsed().as_secs_f64() * 1000.0);
        let share = d.iter().map(|q| q.area()).sum::<i64>() as f64 / area;
        sum += share;
        worst = worst.max(share);
        rects = rects.max(d.len());
    }
    ms.sort_by(f64::total_cmp);
    Run { mean: sum / FRAMES as f64, worst, rects, ms }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn damage_and_draw_time_stay_inside_the_cost_gates() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("hour seed screen |  mean%  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    for hour in [12.0, 23.0] {
        for (k, &start) in STARTS.iter().enumerate() {
            let seed = k as u64 + 1;
            for (i, s) in world.screens.iter().enumerate() {
                let external = s.px.w == 2560 && s.px.h == 1440;
                let limit = if external { EXTERNAL_MAX } else { LAPTOP_MAX };
                let mut best: Option<Run> = None;
                for _ in 0..REPEATS {
                    let r = run(&world, i, seed, start, hour, Crossing::None);
                    let p99 = |r: &Run| r.ms[r.ms.len() * 99 / 100];
                    if best.as_ref().is_none_or(|b| p99(&r) < p99(b)) {
                        best = Some(r);
                    }
                }
                let r = best.unwrap();
                let (med, p99) = (r.ms[r.ms.len() / 2], r.ms[r.ms.len() * 99 / 100]);
                println!("{hour:4} {seed:4} {i:6} {}| {:6.2} {:7.1} {:6} | {med:9.2} {p99:8.2}", if external { "ext " } else { "lap " }, r.mean * 100.0, r.worst * 100.0, r.rects);
                if r.mean > limit {
                    failures.push(format!("hour {hour} seed {seed} screen {i}: mean damage {:.2}% over {:.0}%", r.mean * 100.0, limit * 100.0));
                }
                if r.worst >= FULL_FRAME {
                    failures.push(format!("hour {hour} seed {seed} screen {i}: a frame changed {:.0}% (full-frame fallback)", r.worst * 100.0));
                }
                if p99 > DRAW_P99_MS {
                    failures.push(format!("hour {hour} seed {seed} screen {i}: draw p99 {p99:.2} ms over {DRAW_P99_MS}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A visitor on the docked externals (and the laptop) costs more than the quiet tank,
/// by design: no mean limit, but a visitor must never push a frame to the full-frame fallback and
/// drawing must stay fast.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_visitor_crossing_stays_inside_the_frame_and_time_gates() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("visitor hour seed screen |  mean%  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    let crossings = VisitorKind::ALL.map(|k| (k.name(), Crossing::Visitor(k)));
    for (name, crossing) in crossings.into_iter().chain([("anchor", Crossing::Anchoring)]) {
        let name = format!("{name:9}");
        for hour in [12.0, 23.0] {
            for (k, &start) in STARTS.iter().enumerate().take(3) {
                let seed = k as u64 + 1;
                for (i, s) in world.screens.iter().enumerate() {
                    let external = s.px.w == 2560 && s.px.h == 1440;
                    // A passing hull never shows on the laptop: there the boat's run is the anchoring one.
                    if !external && matches!(crossing, Crossing::Visitor(VisitorKind::Boat)) {
                        continue;
                    }
                    let mut best: Option<Run> = None;
                    for _ in 0..REPEATS {
                        let r = run(&world, i, seed, start, hour, crossing);
                        let p99 = |r: &Run| r.ms[r.ms.len() * 99 / 100];
                        if best.as_ref().is_none_or(|b| p99(&r) < p99(b)) {
                            best = Some(r);
                        }
                    }
                    let r = best.unwrap();
                    let (med, p99) = (r.ms[r.ms.len() / 2], r.ms[r.ms.len() * 99 / 100]);
                    println!("{name} {hour:4} {seed:4} {i:6} {}| {:6.2} {:7.1} {:6} | {med:9.2} {p99:8.2}", if external { "ext " } else { "lap " }, r.mean * 100.0, r.worst * 100.0, r.rects);
                    if external && r.worst >= FULL_FRAME {
                        failures.push(format!("{name} hour {hour} seed {seed} screen {i}: a frame changed {:.0}% (full-frame fallback)", r.worst * 100.0));
                    }
                    if p99 > DRAW_P99_MS {
                        failures.push(format!("{name} hour {hour} seed {seed} screen {i}: draw p99 {p99:.2} ms over {DRAW_P99_MS}"));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Records (does not gate) what the calendar's advent decorations cost: mean and worst damage share
/// per screen over seeds 1-6, with the clock against the same seeds with none.
/// `cargo test --release --test cost -- --ignored --nocapture record_advent`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_advent_cost() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let cases = [("Dec 24 22:00", 22.0, LocalClock::at(days_from_civil(2026, 12, 24) * DAY + 22 * 3600)), ("Dec 19 12:00", 12.0, LocalClock::at(days_from_civil(2026, 12, 19) * DAY + 12 * 3600))];
    println!("case          screen | clock mean%  worst% | none mean%  worst%");
    for (name, hour, clock) in cases {
        for i in 0..world.screens.len() {
            let (mut a, mut b) = ((0.0, 0.0f64), (0.0, 0.0f64));
            for (k, &start) in STARTS.iter().enumerate() {
                let seed = k as u64 + 1;
                let r = run_with(&world, i, seed, start, hour, Crossing::None, clock.clone());
                a = (a.0 + r.mean, a.1.max(r.worst));
                let r = run(&world, i, seed, start, hour, Crossing::None);
                b = (b.0 + r.mean, b.1.max(r.worst));
            }
            let n = STARTS.len() as f64;
            println!("{name} {i:6} | {:10.3} {:7.2} | {:9.3} {:7.2}", a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
        }
    }
}

/// Records (does not gate) what the New Year fireworks cost, as `record_advent_cost` does. Start steps
/// come from the schedule: the midnight show at fixed steps, Jan 1 noon 30 steps before each of the
/// first three bursts of segment 0 (per seed), each against the same steps with no clock.
/// `cargo test --release --test cost -- --ignored --nocapture record_new_year`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_new_year_cost() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let show = LocalClock::at(days_from_civil(2026, 12, 31) * DAY + 23 * 3600 + 58 * 60);
    let noon = LocalClock::at(days_from_civil(2027, 1, 1) * DAY + 12 * 3600);
    println!("case      screen | clock mean%  worst% | none mean%  worst%");
    for (name, hour, clock) in [("show", 0.0, show), ("Jan 1 noon", 12.0, noon)] {
        for i in 0..world.screens.len() {
            let (mut a, mut b, mut n) = ((0.0, 0.0f64), (0.0, 0.0f64), 0.0);
            for seed in 1..=6u64 {
                let starts: Vec<u64> = if name == "show" {
                    vec![3600, 6000, 9000, 12000]
                } else {
                    let sim = Sim::with_clock(world.clone(), seed, 0, clock.clone());
                    sim.state.scene.events.bursts.iter().take(3).map(|b| b.start_step.saturating_sub(30)).collect()
                };
                for start in starts {
                    let r = run_with(&world, i, seed, start, hour, Crossing::None, clock.clone());
                    a = (a.0 + r.mean, a.1.max(r.worst));
                    let r = run(&world, i, seed, start, hour, Crossing::None);
                    b = (b.0 + r.mean, b.1.max(r.worst));
                    n += 1.0;
                }
            }
            println!("{name:10} {i:4} | {:10.3} {:7.2} | {:9.3} {:7.2}", a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
        }
    }
}

/// Records (does not gate) what moonlight, coral spawning and the 11:11 details cost, as
/// `record_new_year_cost` does, each case against the same start steps with no clock.
/// `cargo test --release --test cost -- --ignored --nocapture record_moon`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_moon_cost() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let at = |y: i32, mo: u32, d: u32, h: i64, mi: i64| LocalClock::at(days_from_civil(y, mo, d) * DAY + h * 3600 + mi * 60);
    let full = at(2026, 11, 24, 22, 0);
    let spawn = at(2026, 11, 27, 21, 0);
    let eleven = at(2026, 6, 15, 11, 10);
    assert_eq!(Sim::with_clock(world.clone(), 1, STARTS[0], full.clone()).state.scene.events.moon, 1.0, "moon must be on");
    let mut contributed = Vec::new();
    println!("case       screen | clock mean%  worst% | none mean%  worst%");
    for (name, hour, clock) in [("full moon", 22.0, full), ("spawning", 21.0, spawn), ("11:11", 11.15, eleven)] {
        // (seed, start) pairs for this case
        let mut cases: Vec<(u64, u64)> = Vec::new();
        for seed in 1..=6u64 {
            match name {
                "full moon" => cases.push((seed, STARTS[seed as usize - 1])),
                "11:11" => cases.push((seed, 1800)),
                _ => {
                    for k in 0..6u64 {
                        let sim = Sim::with_clock(world.clone(), seed, k * SEGMENT_STEPS, clock.clone());
                        if let Some(w) = sim.state.scene.events.spawns.first() {
                            cases.push((seed, k * SEGMENT_STEPS + w.start_step + 1800));
                            contributed.push((seed, k));
                            break;
                        }
                    }
                }
            }
        }
        if name == "spawning" {
            println!("spawning contributors (seed, segment): {contributed:?}");
            assert!(cases.len() >= 3, "too few seeds spawn: {contributed:?}");
        }
        for i in 0..world.screens.len() {
            let (mut a, mut b, mut n) = ((0.0, 0.0f64), (0.0, 0.0f64), 0.0);
            for &(seed, start) in &cases {
                let r = run_with(&world, i, seed, start, hour, Crossing::None, clock.clone());
                a = (a.0 + r.mean, a.1.max(r.worst));
                let r = run(&world, i, seed, start, hour, Crossing::None);
                b = (b.0 + r.mean, b.1.max(r.worst));
                n += 1.0;
            }
            println!("{name:10} {i:4} | {:10.3} {:7.2} | {:9.3} {:7.2}", a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
        }
    }
}

/// Records (does not gate) what a birthday heart costs: per seed 1-6 whose segment-0 heart forms, ten seconds from one
/// second before its gather (6 s gather, 3 s of hold), noon and 22:00, against the same steps with no clock.
/// `cargo test --release --test cost -- --ignored --nocapture record_heart`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_heart_cost() {
    use fishlock::calendar::MonthDay;
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("case       screen | clock mean%  worst% | none mean%  worst%");
    for (name, hour, h) in [("heart noon", 12.0, 12i64), ("heart 22h", 22.0, 22)] {
        let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + h * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        let mut cases: Vec<(u64, u64)> = Vec::new();
        for seed in 1..=6u64 {
            let Some(w) = Sim::with_clock(world.clone(), seed, 0, clock.clone()).state.scene.events.heart else { continue };
            if Sim::with_clock(world.clone(), seed, w.start_step, clock.clone()).state.heart.is_some() {
                cases.push((seed, w.start_step - 30));
            }
        }
        println!("{name} contributors (seed, start): {cases:?}");
        assert!(cases.len() >= 3, "too few hearts: {cases:?}");
        for i in 0..world.screens.len() {
            let (mut a, mut b, mut n) = ((0.0, 0.0f64), (0.0, 0.0f64), 0.0);
            for &(seed, start) in &cases {
                let r = run_with(&world, i, seed, start, hour, Crossing::None, clock.clone());
                a = (a.0 + r.mean, a.1.max(r.worst));
                let r = run(&world, i, seed, start, hour, Crossing::None);
                b = (b.0 + r.mean, b.1.max(r.worst));
                n += 1.0;
            }
            println!("{name:10} {i:4} | {:10.3} {:7.2} | {:9.3} {:7.2}", a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
        }
    }
}

/// The gated kinds. The three floor walkers (flounder, octopus, hermit) are drawn but left out: the old tank alone is
/// over 8% in some scenes outside these seeds (docked seed 10), so their gate is an open question to the owner.
const DRAWN: [ResidentKind; 7] =
    [ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost, ResidentKind::Lid, ResidentKind::Ring, ResidentKind::Cleaner, ResidentKind::Baby];

/// The step the host first arrives at the station in `sim`'s segment; None when it never does.
fn first_arrival(mut sim: Sim) -> Option<u64> {
    // A run stays in the state until the next visit's, so looking once a second misses none.
    (1..SEGMENT_STEPS / STEP_HZ).find_map(|s| {
        sim.advance_to(s * STEP_HZ);
        sim.state.cleaning.as_ref().and_then(|r| r.arrived)
    })
}

/// The drawn residents' cases: (kind, hour, seed, start step). Seeds are the first three of 1..=10 whose segment 0 holds
/// the kind when it is forced. Spec 5: the 10 s run starts one second before the kind's first behaviour window: the
/// ghost's first glow at 23:00, the seahorses' first turn at noon and at 23:00; the starfish (no window) at step 3000
/// at noon and at 23:00; the lid and the ring from one second before their first window, at noon and at 23:00; the
/// baby (no window) at step 3000; the cleaner from one second before its first arrival, at noon and at 23:00, a seed
/// with no arrival in segment 0 passed over.
fn resident_cases(world: &World) -> Vec<(ResidentKind, f64, u64, u64)> {
    let mut out = Vec::new();
    for kind in DRAWN {
        let forced = Picks { force: vec![kind], ..Picks::default() };
        let seeds: Vec<(u64, Sim, Option<u64>)> = (1..=10u64)
            .map(|seed| (seed, Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), forced.clone())))
            .filter(|(_, sim)| sim.state.scene.residents.has(kind))
            .filter_map(|(seed, sim)| {
                if kind != ResidentKind::Cleaner {
                    return Some((seed, sim, None));
                }
                let arrived = first_arrival(Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), forced.clone()))?;
                Some((seed, sim, Some(arrived)))
            })
            .take(3)
            .collect();
        assert_eq!(seeds.len(), 3, "{kind:?}: fewer than three of seeds 1-10 hold it");
        for (seed, sim, arrived) in seeds {
            let r = &sim.state.scene.residents;
            match kind {
                ResidentKind::Ghost => out.push((kind, 23.0, seed, r.ghost.as_ref().unwrap().glows[0].start_step - 30)),
                ResidentKind::Lid | ResidentKind::Ring => {
                    let w = if kind == ResidentKind::Lid { r.lid.as_ref().unwrap().burps[0] } else { r.ring.as_ref().unwrap().rings[0] };
                    out.push((kind, 12.0, seed, w.start_step - 30));
                    out.push((kind, 23.0, seed, w.start_step - 30));
                }
                _ => {
                    let start = match kind {
                        ResidentKind::Seahorses => r.seahorses.as_ref().unwrap().turns[0].start_step - 30,
                        ResidentKind::Cleaner => arrived.expect("an arrival") - 30,
                        _ => 3_000,
                    };
                    out.push((kind, 12.0, seed, start));
                    out.push((kind, 23.0, seed, start));
                }
            }
        }
    }
    out
}

/// The residents drawn so far, each forced into its scene, stay inside the same gates as the quiet tank.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn drawn_residents_stay_inside_the_cost_gates() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("kind       hour seed screen |  mean%  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    for (kind, hour, seed, start) in resident_cases(&world) {
        let picks = Picks { force: vec![kind], ..Picks::default() };
        for (i, s) in world.screens.iter().enumerate() {
            let external = s.px.w == 2560 && s.px.h == 1440;
            let limit = if external { EXTERNAL_MAX } else { LAPTOP_MAX };
            let mut best: Option<Run> = None;
            for _ in 0..REPEATS {
                let r = run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), picks.clone());
                let p99 = |r: &Run| r.ms[r.ms.len() * 99 / 100];
                if best.as_ref().is_none_or(|b| p99(&r) < p99(b)) {
                    best = Some(r);
                }
            }
            let r = best.unwrap();
            let (med, p99) = (r.ms[r.ms.len() / 2], r.ms[r.ms.len() * 99 / 100]);
            println!("{:10} {hour:4} {seed:4} {i:6} | {:6.2} {:7.1} {:6} | {med:9.2} {p99:8.2}", kind.name(), r.mean * 100.0, r.worst * 100.0, r.rects);
            if r.mean > limit {
                failures.push(format!("{kind:?} hour {hour} seed {seed} screen {i}: mean damage {:.2}% over {:.0}%", r.mean * 100.0, limit * 100.0));
            }
            if r.worst >= FULL_FRAME {
                failures.push(format!("{kind:?} hour {hour} seed {seed} screen {i}: a frame changed {:.0}% (full-frame fallback)", r.worst * 100.0));
            }
            if p99 > DRAW_P99_MS {
                failures.push(format!("{kind:?} hour {hour} seed {seed} screen {i}: draw p99 {p99:.2} ms over {DRAW_P99_MS}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Records (does not gate) what each drawn resident costs: the cases of `drawn_residents_stay_inside_the_cost_gates`,
/// the kind forced against the same steps with `Mode::Off`.
/// `cargo test --release --test cost -- --ignored --nocapture record_resident`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_resident_cost() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let off = Picks { mode: Mode::Off, force: Vec::new() };
    println!("case            screen | forced mean%  worst% | off mean%  worst%");
    let cases = resident_cases(&world);
    for kind in DRAWN {
        for hour in [12.0, 23.0] {
            let mine: Vec<(u64, u64)> = cases.iter().filter(|c| c.0 == kind && c.1 == hour).map(|c| (c.2, c.3)).collect();
            if mine.is_empty() {
                continue;
            }
            let forced = Picks { force: vec![kind], ..Picks::default() };
            for i in 0..world.screens.len() {
                let (mut a, mut b, n) = ((0.0, 0.0f64), (0.0, 0.0f64), mine.len() as f64);
                for &(seed, start) in &mine {
                    let r = run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), forced.clone());
                    a = (a.0 + r.mean, a.1.max(r.worst));
                    let r = run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), off.clone());
                    b = (b.0 + r.mean, b.1.max(r.worst));
                }
                println!("{:10} {hour:4} {i:4} | {:11.3} {:7.2} | {:8.3} {:7.2}", kind.name(), a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
            }
        }
    }
}
