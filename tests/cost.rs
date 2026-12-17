use fishlock::fixtures;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::Sim;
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

/// `FRAMES` frames of screen `i` of `docked`, after one warm-up frame.
fn run(world: &World, i: usize, seed: u64, start: u64, hour: f64) -> Run {
    let s = &world.screens[i];
    let vp = Viewport::new(s, s.px.w, s.px.h);
    let area = (s.px.w * s.px.h) as f64;
    let mut sim = Sim::new(world.clone(), seed, start);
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
                    let r = run(&world, i, seed, start, hour);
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
