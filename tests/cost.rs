use fishlock::calendar::{days_from_civil, LocalClock, DAY};
use fishlock::fixtures;
use fishlock::geom::RectPx;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::{anchor_window, boat_at, forced_visit, lid_window, Anchor, Detail, Mode, Picks, ResidentKind, Sim, State, Visit, VisitorKind, SEGMENT_STEPS, STEP_HZ};
use std::sync::atomic::{AtomicU64, Ordering};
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
/// The most a resident may add to a screen's mean changed share, on a screen where it draws. The limits above do
/// not see an expensive resident where the quiet tank is cheap: a flounder on docked's left screen (tank 2.7%) could
/// cost 5 points and pass. The largest measured is the flounder's, 0.26 points on the laptop.
const ADDED_MAX: f64 = 0.005;
/// The quiet tank's worst ten seconds found on docked's right external at 23:00 with no resident: (seed, start step).
/// Fixed `STARTS` miss them: they are where 30-45 fish happen to be on the screen at once. The number on each row is
/// its mean changed share with fish and bubbles drawn at 30 Hz, over the 8% limit in every one.
const WORST_QUIET: [(u64, u64); 8] = [
    (16, 21_244), // 9.51%
    (13, 22_190), // 9.25%
    (11, 36_883), // 9.22%
    (31, 47_558), // 8.99%
    (10, 17_320), // 8.53%
    (23, 3_000),  // 8.52%
    (20, 9_001),  // 8.25%
    (8, 9_001),   // 8.16%
];

struct Run {
    /// Mean changed share of the screen, worst frame share, most rects in a frame.
    mean: f64,
    worst: f64,
    rects: usize,
    /// Draw time per frame, ms, sorted.
    ms: Vec<f64>,
}

impl Run {
    fn p99(&self) -> f64 {
        self.ms[self.ms.len() * 99 / 100]
    }
}

/// The share of a screen of `area` pixels that a frame's rects changed.
fn share(rects: &[RectPx], area: f64) -> f64 {
    rects.iter().map(|q| q.area()).sum::<i64>() as f64 / area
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

/// The visit of a run of `FRAMES` frames of screen `i` that begins at `start`; `sim` is of that step's segment.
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
        // He does not cross: on an external his visit starts with the run, on the laptop, where the chest is, its lid
        // starts to open 2 s into it.
        VisitorKind::Diver => {
            let mut v = forced_visit(world, t, &sim.state.scene, kind, 0.0, start).expect("docked seeds 1-3 hold a diver").0;
            if s.px.w != 2560 || s.px.h != 1440 {
                v.start_step = 0;
                let (opens, _) = lid_window(&v, t).expect("he opens the chest");
                v.start_step = (start + 2 * STEP_HZ).checked_sub(opens).expect("the run starts late enough");
            }
            v
        }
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
    let mut sim = unvisited(world, seed, start, clock, picks);
    let mut scene = (*sim.state.scene).clone();
    match crossing {
        Crossing::None => {}
        Crossing::Visitor(kind) => scene.visits.push(crossing_visit(world, i, &sim, start, kind)),
        Crossing::Anchoring => scene.visits.push(anchoring_visit(world, i, &sim, start)),
    }
    sim.state.scene = Arc::new(scene);
    sim.advance_to(start);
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
        let share = share(&d, area);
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
    let mut cases: Vec<(f64, u64, u64, usize, Picks)> = Vec::new();
    for hour in [12.0, 23.0] {
        for (k, &start) in STARTS.iter().enumerate() {
            cases.extend((0..world.screens.len()).map(|i| (hour, k as u64 + 1, start, i, Picks::default())));
        }
    }
    // Screen 1 is the right external.
    cases.extend(WORST_QUIET.map(|(seed, start)| (23.0, seed, start, 1, Picks { mode: Mode::Off, force: Vec::new() })));
    println!("hour seed start screen |  mean%  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    for (hour, seed, start, i, picks) in cases {
        let s = &world.screens[i];
        let external = s.px.w == 2560 && s.px.h == 1440;
        let limit = if external { EXTERNAL_MAX } else { LAPTOP_MAX };
        let go = || run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), picks.clone());
        let r = go();
        let (med, p99) = (r.ms[r.ms.len() / 2], retried_p99(r.p99(), || go().p99()));
        println!("{hour:4} {seed:4} {start:5} {i:6} {}| {:6.2} {:7.1} {:6} | {med:9.2} {p99:8.2}", if external { "ext " } else { "lap " }, r.mean * 100.0, r.worst * 100.0, r.rects);
        let case = format!("hour {hour} seed {seed} start {start} screen {i}");
        if r.mean > limit {
            failures.push(format!("{case}: mean damage {:.2}% over {:.0}%", r.mean * 100.0, limit * 100.0));
        }
        if r.worst >= FULL_FRAME {
            failures.push(format!("{case}: a frame changed {:.0}% (full-frame fallback)", r.worst * 100.0));
        }
        if p99 > DRAW_P99_MS {
            failures.push(format!("{case}: draw p99 {p99:.2} ms over {DRAW_P99_MS}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The p99 that judges a case whose first run measured `p99`. Damage repeats exactly, so only a slow p99 gets another
/// try: one of `REPEATS` runs within the limit will do.
fn retried_p99(mut p99: f64, again: impl Fn() -> f64) -> f64 {
    for _ in 1..REPEATS {
        if p99 <= DRAW_P99_MS {
            break;
        }
        p99 = p99.min(again());
    }
    p99
}

/// Records (does not gate) the worst ten seconds of every docked seed 1-40 on the right external at 23:00, no resident
/// and no visit: every frame of segment 0, the worst mean of any `FRAMES` in a row and the step it starts at, worst
/// seed first. It is where `WORST_QUIET` comes from. About an hour of CPU (4.5 to 7 minutes on 11 threads); it
/// takes half the cores. The worst found, with fish and bubbles at 15 Hz: 7.63% (seed 16, start 21247).
/// `cargo test --release --test cost -- --ignored --nocapture record_quiet_tank_sweep`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_quiet_tank_sweep() {
    const SEEDS: u64 = 40;
    const PARTS: u64 = 4;
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let s = &world.screens[1];
    let vp = Viewport::new(s, s.px.w, s.px.h);
    let area = (s.px.w * s.px.h) as f64;
    // Window starts, so that the last frame is still in segment 0, where `unvisited` cleared the visits.
    let starts = SEGMENT_STEPS - FRAMES;
    // The worst window that starts in part `part` of `seed`: (mean, start). It draws `FRAMES` frames into the next part.
    let worst_of = |seed: u64, part: u64| {
        let (lo, hi) = (starts * part / PARTS, starts * (part + 1) / PARTS);
        let mut sim = quiet_sim(&world, seed, lo, Picks { mode: Mode::Off, force: Vec::new() });
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, 23.0, &mut fb);
        let shares: Vec<f64> = (lo + 1..hi + FRAMES)
            .map(|step| {
                sim.advance_to(step);
                share(&r.draw(&sim.state, 23.0, &mut fb), area)
            })
            .collect();
        let windows = shares.windows(FRAMES as usize).map(|w| w.iter().sum::<f64>() / FRAMES as f64);
        windows.zip(lo..).max_by(|a, b| a.0.total_cmp(&b.0)).expect("a part holds a window")
    };
    let next = AtomicU64::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).max(1));
    let found: Vec<(u64, (f64, u64))> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let job = next.fetch_add(1, Ordering::Relaxed);
                        if job >= SEEDS * PARTS {
                            return mine;
                        }
                        let seed = 1 + job / PARTS;
                        mine.push((seed, worst_of(seed, job % PARTS)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("a sweep thread")).collect()
    });
    let mut seeds: Vec<(u64, f64, u64)> = (1..=SEEDS)
        .map(|seed| {
            let (mean, start) = found.iter().filter(|f| f.0 == seed).map(|f| f.1).max_by(|a, b| a.0.total_cmp(&b.0)).expect("every seed was swept");
            (seed, mean, start)
        })
        .collect();
    seeds.sort_by(|a, b| b.1.total_cmp(&a.1));
    println!("seed  start |  mean%");
    for (seed, mean, start) in seeds {
        println!("{seed:4} {start:6} | {:6.2}", mean * 100.0);
    }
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

/// The step the host first arrives at the station in `sim`'s segment; None when it never does.
fn first_arrival(mut sim: Sim) -> Option<u64> {
    // A run stays in the state until the next visit's, so looking once a second misses none.
    (1..SEGMENT_STEPS / STEP_HZ).find_map(|s| {
        sim.advance_to(s * STEP_HZ);
        sim.state.cleaning.as_ref().and_then(|r| r.arrived)
    })
}

/// The residents' cases, all ten kinds: (kind, hour, seed, start step). Seeds are the first three of 1..=20 whose
/// segment 0 holds the kind when it is forced. Spec 5: the 10 s run starts one second before the kind's first behaviour
/// window: the ghost's first glow at 23:00; at noon and at 23:00 for the others: the seahorses' first turn, the lid's and
/// the ring's first window, the cleaner's first arrival (a seed with no arrival in segment 0 passed over), the flounder's
/// first move, the octopus's crawl (its first peek when it does not crawl) and the hermit's shell swap. The starfish and
/// the baby (no window), and a hermit that does not swap, start at step 3000.
fn resident_cases(world: &World) -> Vec<(ResidentKind, f64, u64, u64)> {
    let mut out = Vec::new();
    for kind in ResidentKind::ALL {
        let forced = Picks { force: vec![kind], ..Picks::default() };
        let seeds: Vec<(u64, Sim, Option<u64>)> = (1..=20u64)
            .map(|seed| (seed, Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), forced.clone())))
            .filter(|(_, sim)| sim.state.scene.residents.has(kind))
            .filter_map(|(seed, sim)| {
                if kind != ResidentKind::Cleaner {
                    return Some((seed, sim, None));
                }
                let arrived = first_arrival(unvisited(world, seed, 0, LocalClock::none(), forced.clone()))?;
                Some((seed, sim, Some(arrived)))
            })
            .take(3)
            .collect();
        assert_eq!(seeds.len(), 3, "{kind:?}: fewer than three of seeds 1-20 hold it");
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
                        ResidentKind::Flounder => r.flounder.as_ref().unwrap().moves[0].start_step - 30,
                        ResidentKind::Octopus => {
                            let o = r.octopus.as_ref().unwrap();
                            o.crawl.as_ref().map_or_else(|| o.peeks[0].start_step, |c| c.legs[0].start_step) - 30
                        }
                        ResidentKind::Hermit => r.hermit.as_ref().unwrap().swap.map_or(3_000, |swap| swap - 30),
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

/// A sim with no visits at the first step of `start`'s segment. A shark moves the fish, so the visits are settled
/// before the sim advances: the limits are for the tank without them.
fn unvisited(world: &World, seed: u64, start: u64, clock: LocalClock, picks: Picks) -> Sim {
    let mut sim = Sim::with_residents(world.clone(), seed, start - start % SEGMENT_STEPS, clock, picks);
    let mut scene = (*sim.state.scene).clone();
    scene.visits.clear();
    sim.state.scene = Arc::new(scene);
    sim
}

/// A sim at `start` with no visits, as `run_picked` leaves it for `Crossing::None`.
fn quiet_sim(world: &World, seed: u64, start: u64, picks: Picks) -> Sim {
    let mut sim = unvisited(world, seed, start, LocalClock::none(), picks);
    sim.advance_to(start);
    sim
}

/// What takes `kind` out of any state of `of`'s segment, so it is not drawn; the sim that made the state is untouched.
fn without(of: &State, kind: ResidentKind) -> impl Fn(&mut State) {
    let mut scene = (*of.scene).clone();
    let r = &mut scene.residents;
    match kind {
        ResidentKind::Flounder => r.flounder = None,
        ResidentKind::Octopus => r.octopus = None,
        ResidentKind::Starfish => r.starfish = None,
        ResidentKind::Seahorses => r.seahorses = None,
        ResidentKind::Lid => r.lid = None,
        ResidentKind::Hermit => r.hermit = None,
        ResidentKind::Cleaner => r.cleaner = None,
        ResidentKind::Baby => r.baby = None,
        ResidentKind::Ghost => r.ghost = None,
        ResidentKind::Ring => r.ring = None,
    }
    let scene = Arc::new(scene);
    move |state| {
        state.scene = scene.clone();
        // The babies are drawn from the state, not from the plan.
        if kind == ResidentKind::Baby {
            state.babies = None;
        }
    }
}

/// One screen of a measured case.
struct Measured {
    external: bool,
    /// The run with everything in it.
    run: Run,
    /// Its mean minus the mean of the run with the thing removed.
    added: f64,
    /// A frame differed between the two: the thing draws on this screen.
    draws: bool,
}

/// `FRAMES` frames of every screen from `sim`, which is at step `start`, each drawn as it is and with `remove` applied
/// to the state, after one warm-up frame. Only the first of the two is timed.
fn measure(world: &World, mut sim: Sim, start: u64, hour: f64, remove: impl Fn(&mut State)) -> Vec<Measured> {
    // `remove` may hold this segment's scene.
    assert!(start % SEGMENT_STEPS + FRAMES < SEGMENT_STEPS, "the run from step {start} leaves its segment");
    let mut gone = sim.state.clone();
    remove(&mut gone);
    let mut screens: Vec<_> = world
        .screens
        .iter()
        .map(|s| {
            let vp = Viewport::new(s, s.px.w, s.px.h);
            let [with, without] = [&sim.state, &gone].map(|state| {
                let mut r = PixelRenderer::default();
                r.prepare(world, &vp);
                let mut fb = Framebuffer::new(s.px.w, s.px.h);
                r.draw(state, hour, &mut fb);
                (r, fb)
            });
            let run = Run { mean: 0.0, worst: 0.0, rects: 0, ms: Vec::new() };
            let m = Measured { external: s.px.w == 2560 && s.px.h == 1440, run, added: 0.0, draws: false };
            ((s.px.w * s.px.h) as f64, with, without, m)
        })
        .collect();
    for f in 1..=FRAMES {
        sim.advance_to(start + f);
        let mut gone = sim.state.clone();
        remove(&mut gone);
        for (area, with, without, m) in &mut screens {
            let t = Instant::now();
            let d = with.0.draw(&sim.state, hour, &mut with.1);
            m.run.ms.push(t.elapsed().as_secs_f64() * 1000.0);
            let changed = share(&d, *area);
            m.run.mean += changed;
            m.run.worst = m.run.worst.max(changed);
            m.run.rects = m.run.rects.max(d.len());
            m.added += changed - share(&without.0.draw(&gone, hour, &mut without.1), *area);
            // Comparing two whole frames is slow: every fifth step is enough.
            m.draws = m.draws || (f % 5 == 0 && with.1 != without.1);
        }
    }
    screens
        .into_iter()
        .map(|(.., mut m)| {
            m.run.mean /= FRAMES as f64;
            m.added /= FRAMES as f64;
            m.run.ms.sort_by(f64::total_cmp);
            m
        })
        .collect()
}

/// What one screen of a resident's case fails. The damage limits hold only where it `draws`: elsewhere the mean is the
/// quiet tank's own.
fn judge_screen(external: bool, draws: bool, mean: f64, added: f64, worst: f64, p99: f64) -> Vec<String> {
    let limit = if external { EXTERNAL_MAX } else { LAPTOP_MAX };
    let mut failures = Vec::new();
    if draws && mean > limit {
        failures.push(format!("mean damage {:.2}% over {:.0}%", mean * 100.0, limit * 100.0));
    }
    if draws && added > ADDED_MAX {
        failures.push(format!("adds {:.3} points of mean damage, over {:.1}", added * 100.0, ADDED_MAX * 100.0));
    }
    if worst >= FULL_FRAME {
        failures.push(format!("a frame changed {:.0}% (full-frame fallback)", worst * 100.0));
    }
    if p99 > DRAW_P99_MS {
        failures.push(format!("draw p99 {p99:.2} ms over {DRAW_P99_MS}"));
    }
    failures
}

/// What a whole case fails, from where it draws: a wrong start step, or a kind that stopped drawing, must not pass.
fn judge_case(draws: &[bool]) -> Option<&'static str> {
    (!draws.contains(&true)).then_some("draws on no screen")
}

#[test]
fn the_resident_judge_holds_the_damage_limits_only_where_it_draws() {
    let passes = |external, draws, mean, added| judge_screen(external, draws, mean, added, 0.1, 1.0).is_empty();
    assert!(passes(true, false, 0.085, 0.0), "the quiet tank's own excess");
    assert!(!passes(true, true, 0.085, 0.0));
    assert!(!passes(true, true, 0.04, 0.006));
    assert!(passes(true, true, 0.04, 0.003));
    assert!(passes(false, true, 0.13, 0.0));
    assert!(!passes(false, true, 0.145, 0.0));
    assert_eq!(judge_screen(true, false, 0.04, 0.0, FULL_FRAME, 1.0).len(), 1, "full frame where it does not draw");
    assert_eq!(judge_screen(true, false, 0.04, 0.0, 0.1, DRAW_P99_MS + 1.0).len(), 1, "slow where it does not draw");
    assert!(judge_case(&[false, false, false]).is_some());
    assert!(judge_case(&[false, true, false]).is_none());
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn the_resident_gate_fails_something_as_expensive_as_the_fish() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let start = 5_370;
    let screens = measure(&world, quiet_sim(&world, 1, start, Picks::default()), start, 12.0, |s| s.fish.clear());
    for (i, m) in screens.iter().enumerate() {
        assert!(m.draws, "screen {i}");
        assert!(m.run.mean < if m.external { EXTERNAL_MAX } else { LAPTOP_MAX }, "screen {i}: {}", m.run.mean);
        assert!(m.added > 0.01, "screen {i}: {}", m.added);
        let failures = judge_screen(m.external, m.draws, m.run.mean, m.added, m.run.worst, 0.0);
        assert!(failures.len() == 1 && failures[0].starts_with("adds"), "screen {i}: {failures:?}");
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_resident_that_is_not_in_the_scene_adds_nothing_and_draws_nowhere() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let start = 3_000;
    let sim = quiet_sim(&world, 1, start, Picks::default());
    let kind = ResidentKind::ALL.into_iter().find(|&k| !sim.state.scene.residents.has(k)).expect("no scene holds all ten");
    let remove = without(&sim.state, kind);
    for (i, m) in measure(&world, sim, start, 12.0, remove).iter().enumerate() {
        assert!(!m.draws && m.added == 0.0, "{kind:?} screen {i}: added {}", m.added);
    }
}

/// All ten residents, each forced into its scene (`resident_cases`, seeds 1..=20): every screen stays inside the frame
/// and time gates, and a screen where the resident draws inside the damage limits too, its own share included
/// (`judge_screen`).
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn drawn_residents_stay_inside_the_cost_gates() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("kind       hour seed screen |  mean%  added  own  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    for (kind, hour, seed, start) in resident_cases(&world) {
        let picks = Picks { force: vec![kind], ..Picks::default() };
        let sim = quiet_sim(&world, seed, start, picks.clone());
        let remove = without(&sim.state, kind);
        let screens = measure(&world, sim, start, hour, remove);
        for (i, m) in screens.iter().enumerate() {
            let r = &m.run;
            let p99 = retried_p99(r.p99(), || run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), picks.clone()).p99());
            let (med, own) = (r.ms[r.ms.len() / 2], if m.draws { "*" } else { "" });
            println!("{:10} {hour:4} {seed:4} {i:6} | {:6.2} {:6.3} {own:>4} {:7.1} {:6} | {med:9.2} {p99:8.2}", kind.name(), r.mean * 100.0, m.added * 100.0, r.worst * 100.0, r.rects);
            let screen = judge_screen(m.external, m.draws, r.mean, m.added, r.worst, p99);
            failures.extend(screen.into_iter().map(|f| format!("{kind:?} hour {hour} seed {seed} screen {i}: {f}")));
        }
        let draws: Vec<bool> = screens.iter().map(|m| m.draws).collect();
        failures.extend(judge_case(&draws).map(|f| format!("{kind:?} hour {hour} seed {seed}: {f}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Records (does not gate) what each of the ten residents changes in the whole tank: the cases of
/// `drawn_residents_stay_inside_the_cost_gates`, the kind forced against the same steps with `Mode::Off`. The gate, not
/// this, shows what a resident's drawing adds.
/// `cargo test --release --test cost -- --ignored --nocapture record_resident`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_resident_cost() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let off = Picks { mode: Mode::Off, force: Vec::new() };
    println!("case            screen | forced mean%  worst% | off mean%  worst%");
    let cases = resident_cases(&world);
    for kind in ResidentKind::ALL {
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
