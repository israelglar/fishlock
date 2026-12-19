use fishlock::calendar::{days_from_civil, LocalClock, DAY};
use fishlock::fixtures;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::{forced_visit, Sim, VisitorKind};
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
    /// One whale or turtle, 10% of the screen's width inside its left edge when the run starts.
    Visitor(VisitorKind),
}

/// `FRAMES` frames of screen `i` of `docked`, after one warm-up frame.
fn run(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing) -> Run {
    run_with(world, i, seed, start, hour, crossing, LocalClock::none())
}

/// `run` with a calendar clock (events draw only when it has a date).
fn run_with(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing, clock: LocalClock) -> Run {
    let s = &world.screens[i];
    let vp = Viewport::new(s, s.px.w, s.px.h);
    let area = (s.px.w * s.px.h) as f64;
    let mut sim = Sim::with_clock(world.clone(), seed, start, clock);
    let mut scene = (*sim.state.scene).clone();
    scene.visits.clear();
    if let Crossing::Visitor(kind) = crossing {
        // The visit that is at the right place at `start`: its crossing began `offset` steps before.
        let half = kind.extent().half_w;
        let t = &sim.state.terrain;
        let x0 = s.visible.x + 0.1 * s.visible.w;
        let p = (x0 - (t.x_min - half)) / (t.x_max - t.x_min + 2.0 * half);
        scene.visits.push(forced_visit(world, t, kind, p, start).0);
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

/// A whale and a turtle crossing the docked externals (and the laptop) cost more than the quiet tank,
/// by design: no mean limit, but a visitor must never push a frame to the full-frame fallback and
/// drawing must stay fast.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_visitor_crossing_stays_inside_the_frame_and_time_gates() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("visitor hour seed screen |  mean%  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    for (name, kind) in [("whale ", VisitorKind::Whale), ("turtle", VisitorKind::Turtle)] {
        for hour in [12.0, 23.0] {
            for (k, &start) in STARTS.iter().enumerate().take(3) {
                let seed = k as u64 + 1;
                for (i, s) in world.screens.iter().enumerate() {
                    let external = s.px.w == 2560 && s.px.h == 1440;
                    let mut best: Option<Run> = None;
                    for _ in 0..REPEATS {
                        let r = run(&world, i, seed, start, hour, Crossing::Visitor(kind));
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
    use fishlock::sim::SEGMENT_STEPS;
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
