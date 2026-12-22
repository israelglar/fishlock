//! The pod of dolphins (spec 2.5): their bodies, and the bubbles and splashes they leave. A body is drawn by turning each
//! cell round it into mm along and across the body, the heading snapped to 16 directions and the centre to a cell,
//! so its edges only change when it turns or beats its flukes.

use crate::geom::V2;
use crate::noise::{hash2, lerp};
use crate::render::pixel::canvas::Canvas;
use crate::render::pixel::plants::Env;
use crate::sim::{dolphin_at, Visit, VisitorKind, DT};
use std::f64::consts::{PI, TAU};

/// Dolphins in the pod.
const POD: usize = 3;

/// Back and fins, flank, belly, the belly's shaded edge, eye.
const BACK: u32 = 0x6a7e94;
const FLANK: u32 = 0xa4b8c8;
const BELLY: u32 = 0xf0f4f2;
const BELLY_SHADE: u32 = 0xb4c6d0;
const EYE: u32 = 0x07080e;

/// Everything below is in mm: `s` along the body from its centre, positive towards the beak, `y` from the back (negative)
/// to the belly. Tip of the beak, where it meets the head, the root of the flukes and their tips.
const TIP: f64 = 34.0;
const HEAD: f64 = 26.5;
const ROOT: f64 = -27.0;
const TAIL: f64 = -34.0;
/// Height of the dorsal fin's tip, lowest point of the flipper, half the span of the flukes.
const DORSAL: f64 = -16.0;
const FLIPPER: f64 = 14.0;
const FLUKE: f64 = 8.0;

/// The body's top and bottom edge, (s, y) from the flukes to the head.
const TOP: [(f64, f64); 7] = [(ROOT, -1.3), (-20.0, -3.2), (-8.0, -7.0), (4.0, -8.8), (14.0, -8.4), (22.0, -6.4), (HEAD, -2.8)];
const BOTTOM: [(f64, f64); 7] = [(ROOT, 1.3), (-18.0, 3.4), (-6.0, 6.6), (6.0, 7.8), (15.0, 7.0), (22.0, 5.0), (HEAD, 3.6)];

/// The flukes beat this often, this far each way at their tips; the body in front of `STIFF` stays still.
const BEAT_HZ: f64 = 1.6;
const BEAT_MM: f64 = 4.0;
const STIFF: f64 = 4.0;
/// Directions a body is drawn in.
const HEADINGS: f64 = 16.0;

/// The y of an edge at `s`, straight between its points.
fn edge(points: &[(f64, f64)], s: f64) -> f64 {
    let mut y = f64::NAN;
    for w in points.windows(2) {
        let ((a, ya), (b, yb)) = (w[0], w[1]);
        if (a..=b).contains(&s) {
            y = lerp(ya, yb, (s - a) / (b - a));
        }
    }
    y
}

/// The colour of the point (s, y) of a body, if it covers it.
fn shade(s: f64, y: f64) -> Option<u32> {
    // The dorsal fin leans back and curves; `h` is 0 at its foot and 1 at its tip.
    let h = (y + 5.0) / (DORSAL + 5.0);
    let dorsal = (0.0..=1.0).contains(&h) && (lerp(-5.0, -10.0, h * h)..=lerp(8.0, -7.0, h.powf(1.2))).contains(&s);
    // The flukes, a crescent; `q` is 0 on the middle line and 1 at the tips.
    let q = y.abs() / FLUKE;
    let flukes = q <= 1.0 && (lerp(-30.0, TAIL, q * q)..=lerp(-23.0, -31.4, q)).contains(&s);
    // The flipper hangs down and back from behind the head.
    let p = (y - 3.0) / (FLIPPER - 3.0);
    let flipper = (0.0..=1.0).contains(&p) && (lerp(7.0, 0.0, p * p)..=lerp(15.0, 3.0, p)).contains(&s);
    if flipper {
        return Some(BACK);
    }
    if (HEAD..=TIP).contains(&s) {
        // The beak, blunt at its tip.
        let q = (s - HEAD) / (TIP - HEAD);
        return (lerp(-1.4, -0.4, q)..lerp(3.8, 2.0, q)).contains(&y).then_some(if y < 1.0 { BACK } else { BELLY_SHADE });
    }
    let (top, bottom) = (edge(&TOP, s), edge(&BOTTOM, s));
    if !(y >= top && y < bottom) {
        return (dorsal || flukes).then_some(BACK);
    }
    Some(if (19.0..21.6).contains(&s) && (-2.6..0.0).contains(&y) {
        EYE
    } else if y < top * 0.35 {
        BACK
    } else if y < bottom * 0.2 {
        FLANK
    } else if y < bottom - 1.5 {
        BELLY
    } else {
        BELLY_SHADE
    })
}

/// Draws one body with its centre in the cell of `pos`; `beat` is -1..=1, where its flukes are.
fn body(c: &mut Canvas, e: &Env, pos: V2, heading: f64, beat: f64, left_to_right: bool) {
    let f = e.f;
    let reach = VisitorKind::Dolphins.extent().half_w;
    if !(pos.y.is_finite() && heading.is_finite()) || !e.sees(pos.x, reach) {
        return;
    }
    let dir = if left_to_right { 1.0 } else { -1.0 };
    let (sin, cos) = ((heading / TAU * HEADINGS).round().rem_euclid(HEADINGS) * TAU / HEADINGS).sin_cos();
    let cell = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
    let (ax, ay) = (cell(f.u(pos.x)), cell((pos.y - f.oy) / f.ky));
    let (nx, ny) = (cell(reach / f.kx), cell(reach / f.ky));
    for cy in (ay - ny).max(0)..=(ay + ny).min(c.h - 1) {
        for cx in (ax - nx).max(0)..=(ax + nx).min(c.w - 1) {
            let (dx, dy) = (dir * f64::from(cx - ax) * f.kx, f64::from(cy - ay) * f.ky);
            let (s, y) = (dx * cos + dy * sin, dy * cos - dx * sin);
            let bend = ((STIFF - s) / (STIFF - TAIL)).max(0.0);
            if let Some(col) = shade(s, y - BEAT_MM * beat * bend * bend) {
                e.pl_hex(c, f64::from(cx), f64::from(cy), col);
            }
        }
    }
}

/// The bodies; nothing for a visit of another kind.
pub(super) fn draw(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64) {
    for i in 0..POD {
        if let Some(at) = dolphin_at(visit, e.terrain, local_step, i) {
            let t = local_step.saturating_sub(visit.start_step) as f64 * DT;
            let beat = (TAU * (BEAT_HZ * t + i as f64 / POD as f64)).sin();
            body(c, e, at.pos, at.heading, beat, visit.left_to_right);
        }
    }
}

/// A bubble every this many steps; it lasts `LIFE` and shows once the flukes have passed it.
const EVERY: u64 = 4;
const LIFE: u64 = 75;
const HIDDEN: u64 = 8;
/// Least and most a bubble rises in its life, and how far it wobbles to each side, mm.
const RISE: (f64, f64) = (16.0, 34.0);
const WOBBLE: f64 = 2.2;
/// Share of the bubbles that are 2 x 2 cells.
const BIG: f64 = 0.4;
/// How white a new bubble or splash is, and the levels they fade in.
const WHITE: f64 = 0.95;
const LEVELS: f64 = 6.0;
const BUBBLE: [f32; 3] = [235.0, 250.0, 255.0];
/// The splash starts this many steps before the middle of the body passes the surface, when the beak comes into view.
const SPLASH_LEAD: u64 = 4;
const SPLASH_STEPS: u64 = 24;
/// Its drops, how far they fly to each side, and the depths they are at: the foam rows, mm under the surface.
const DROPS: i32 = 16;
const SPREAD: f64 = 20.0;
const FOAM: (f64, f64) = (8.0, 22.0);
/// `noise` lanes, ten for each dolphin: rise, wobble, size; the drops' sides, depths.
const NOISE: i32 = 7401;

/// How white something is at `age` (0..1), in whole levels.
pub(super) fn fading(age: f64) -> f32 {
    (WHITE * ((1.0 - age * age) * LEVELS).ceil() / LEVELS) as f32
}

/// Bubbles and splashes; nothing for a visit of another kind.
pub(super) fn trail(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64) {
    let (f, t) = (e.f, e.terrain);
    let Some(k) = local_step.checked_sub(visit.start_step).filter(|_| visit.kind == VisitorKind::Dolphins) else { return };
    let cell = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
    let cell_of = |x: f64, y: f64| (cell(f.u(x)), cell((y - f.oy) / f.ky));
    let at = |b: u64, i: usize| dolphin_at(visit, t, visit.start_step.saturating_add(b), i).map(|d| d.pos).filter(|p| p.x.is_finite() && p.y.is_finite());
    for i in 0..POD {
        let roll = |n: i32, lane: i32| hash2(n, NOISE + 10 * i as i32 + lane);
        // Bubbles born from `LIFE` steps ago on; the newest still lie under the body.
        for b in (k.saturating_sub(LIFE - 1)..(k + 1).saturating_sub(HIDDEN)).filter(|b| b % EVERY == 0) {
            let Some(born) = at(b, i).filter(|p| p.y > t.surface) else { continue };
            let (n, age) = (b as i32, (k - b) as f64 / LIFE as f64);
            let y = born.y - lerp(RISE.0, RISE.1, roll(n, 0)) * age;
            if y <= t.surface {
                continue;
            }
            let x = born.x + WOBBLE * (TAU * (roll(n, 1) + 2.0 * age)).sin();
            let (cx, cy) = cell_of(x, y);
            let size = if roll(n, 2) < BIG { 2 } else { 1 };
            for (dx, dy) in (0..size).flat_map(|dy| (0..size).map(move |dx| (dx, dy))) {
                // The big ones are lit from the top left.
                let k = if dx + dy == 0 { 1.0 } else { 0.6 };
                c.blend(cx + dx, cy + dy, BUBBLE, fading(age) * k);
            }
        }
        for b in k.saturating_sub(SPLASH_STEPS)..k + SPLASH_LEAD {
            let (Some(p), Some(q)) = (at(b, i), at(b + 1, i)) else { continue };
            // Steps since the splash began.
            let since = k + SPLASH_LEAD - 1 - b;
            if (p.y > t.surface) == (q.y > t.surface) || since >= SPLASH_STEPS {
                continue;
            }
            let age = since as f64 / SPLASH_STEPS as f64;
            // The drops fly apart fast, then slow down.
            let out = 1.0 - (1.0 - age) * (1.0 - age);
            for d in 0..DROPS {
                let n = (b as i32).wrapping_mul(DROPS).wrapping_add(d);
                let side = roll(n, 3) * 2.0 - 1.0;
                // Deepest in the middle, and up again as it fades.
                let depth = lerp(FOAM.0, FOAM.1, roll(n, 4) * (1.0 - side.abs() * 0.6) * (PI * lerp(0.3, 0.9, age)).sin());
                let (cx, cy) = cell_of(q.x + side * SPREAD * lerp(0.25, 1.0, out), t.surface + depth);
                c.blend(cx, cy, [255.0; 3], fading(age));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::light::{hex, pack};
    use crate::render::pixel::plants::tests::drawn;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::Detail;

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    const START: u64 = 100;
    /// Off the middle of a cell.
    const AT: V2 = V2 { x: 60.3, y: 60.4 };

    fn pose(rig: &Rig, heading: f64, beat: f64, ltr: bool) -> Canvas {
        let mut c = rig.canvas();
        body(&mut c, &rig.env(), AT, heading, beat, ltr);
        c
    }

    /// Every heading, at both ends and the middle of the beat.
    fn poses() -> impl Iterator<Item = (f64, f64)> {
        (-8..8).flat_map(|k| [-1.0, 0.0, 1.0].map(|beat| (f64::from(k) * TAU / HEADINGS, beat)))
    }

    /// The cells reached from `from` over cells for which `open` holds; `diagonal` steps count too if asked for.
    fn flood(c: &Canvas, from: (i32, i32), diagonal: bool, open: impl Fn(i32, i32) -> bool) -> Vec<bool> {
        let mut seen = vec![false; (c.w * c.h) as usize];
        let mut todo = vec![from];
        while let Some((x, y)) = todo.pop() {
            if x < 0 || y < 0 || x >= c.w || y >= c.h || seen[(y * c.w + x) as usize] || !open(x, y) {
                continue;
            }
            seen[(y * c.w + x) as usize] = true;
            todo.extend((-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).filter(|(dx, dy)| diagonal || dx * dy == 0).map(|(dx, dy)| (x + dx, y + dy)));
        }
        seen
    }

    fn visit(left_to_right: bool) -> Visit {
        Visit { kind: VisitorKind::Dolphins, start_step: START, y: 0.0, left_to_right, bob: 0.0, detail: Detail::Dolphins { cx: [300.0; 3] } }
    }

    fn trail_at(rig: &Rig, v: &Visit, step: u64) -> Canvas {
        let mut c = rig.canvas();
        trail(&mut c, &rig.env(), v, step);
        c
    }

    #[test]
    fn it_is_68_mm_long_at_level_and_inside_its_extent_at_every_heading() {
        let reach = VisitorKind::Dolphins.extent().half_w;
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 120.0, 120.0);
            let cells = drawn(&pose(&rig, 0.0, 0.0, true));
            let (x0, x1) = (cells.iter().map(|p| p.0).min().unwrap(), cells.iter().map(|p| p.0).max().unwrap());
            let long = f64::from(x1 - x0 + 1) * rig.frame.kx;
            assert!((long - 68.0).abs() <= 2.0, "ppm {ppm}: {long:.1} mm");
            for (heading, beat) in poses() {
                for (x, y) in drawn(&pose(&rig, heading, beat, true)) {
                    let d = (rig.frame.col_x(x) - AT.x).hypot(rig.frame.row_y(y) - AT.y);
                    assert!(d <= reach, "ppm {ppm} heading {heading:.2} beat {beat}: a cell {d:.1} mm off");
                }
            }
        }
    }

    #[test]
    fn at_every_heading_it_is_one_piece_without_holes() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 120.0, 120.0);
            for (heading, beat) in poses() {
                let c = pose(&rig, heading, beat, true);
                let cells = drawn(&c);
                let whole = flood(&c, cells[0], true, |x, y| c.get(x, y) != 0);
                let outside = flood(&c, (0, 0), false, |x, y| c.get(x, y) == 0);
                for y in 0..c.h {
                    for x in 0..c.w {
                        let i = (y * c.w + x) as usize;
                        assert!(whole[i] || outside[i], "ppm {ppm} heading {heading:.2} beat {beat}: a hole or a stray cell at ({x},{y})");
                    }
                }
            }
        }
    }

    #[test]
    fn right_to_left_is_the_mirror_image() {
        let rig = Rig::new(EXT, 120.0, 120.0);
        let ax = rig.frame.u(AT.x).floor() as i32;
        for (heading, beat) in poses() {
            let (a, b) = (pose(&rig, heading, beat, true), pose(&rig, heading, beat, false));
            assert!(!drawn(&a).is_empty());
            for y in 0..a.h {
                for x in 0..a.w {
                    assert_eq!(a.get(x, y), b.get(2 * ax - x, y), "heading {heading:.2} cell ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn the_back_is_up_at_level_and_down_at_the_top_of_the_loop() {
        let rig = Rig::new(EXT, 120.0, 120.0);
        for ltr in [true, false] {
            // Mean row of a colour.
            let row = |c: &Canvas, col: u32| {
                let lit = |y: i32| pack(rig.light.lit(hex(col), rig.frame.t(rig.frame.row_y(y)), 0.0));
                let rows: Vec<i32> = drawn(c).into_iter().filter(|&(x, y)| c.get(x, y) == lit(y)).map(|p| p.1).collect();
                f64::from(rows.iter().sum::<i32>()) / rows.len() as f64
            };
            let (level, over) = (pose(&rig, 0.0, 0.0, ltr), pose(&rig, PI, 0.0, ltr));
            assert!(row(&level, BELLY) - row(&level, BACK) > 3.0, "ltr {ltr}: level");
            assert!(row(&over, BACK) - row(&over, BELLY) > 3.0, "ltr {ltr}: over");
        }
    }

    #[test]
    fn bubbles_come_behind_their_dolphin_and_are_gone_after_the_visit() {
        let rig = Rig::new(EXT, 600.0, 300.0);
        let foam = rig.terrain.surface + FOAM.1 + rig.frame.ky;
        for ltr in [true, false] {
            let v = visit(ltr);
            let dir = if ltr { 1.0 } else { -1.0 };
            let mut seen = 0;
            // The first dolphin on its straight way down; the second one is behind it.
            for k in 0..30 {
                let at = dolphin_at(&v, &rig.terrain, START + k, 0).unwrap();
                let (sin, cos) = at.heading.sin_cos();
                for (x, y) in drawn(&trail_at(&rig, &v, START + k)).into_iter().filter(|p| rig.frame.row_y(p.1) > foam) {
                    let ahead = dir * (rig.frame.col_x(x) - at.pos.x) * cos + (rig.frame.row_y(y) - at.pos.y) * sin;
                    assert!(ahead < -TIP, "ltr {ltr} step {k}: a bubble {ahead:.1} mm ahead of the centre");
                    seen += 1;
                }
            }
            assert!(seen > 0, "ltr {ltr}: no bubbles");
            let end = START + v.steps(&rig.terrain);
            assert!(!drawn(&trail_at(&rig, &v, end - 30)).is_empty(), "ltr {ltr}: the trail ends early");
            for step in [START - 1, end, end + 1, end + 40, u64::MAX] {
                assert!(drawn(&trail_at(&rig, &v, step)).is_empty(), "ltr {ltr}: something at step {step}");
            }
        }
    }

    #[test]
    fn it_splashes_only_where_and_when_a_dolphin_passes_the_surface() {
        let rig = Rig::new(EXT, 600.0, 300.0);
        let v = visit(true);
        // (step, x) of every passing.
        let passings: Vec<(u64, f64)> = (0..3)
            .flat_map(|i| (START..START + 600).map(move |s| (s, i)))
            .filter_map(|(s, i)| {
                let (a, b) = (dolphin_at(&v, &rig.terrain, s, i)?.pos, dolphin_at(&v, &rig.terrain, s + 1, i)?.pos);
                ((a.y > rig.terrain.surface) != (b.y > rig.terrain.surface)).then_some((s, b.x))
            })
            .collect();
        assert_eq!(passings.len(), 18);
        // Bubbles are never pure white on black.
        let white = |step: u64| {
            let c = trail_at(&rig, &v, step);
            drawn(&c).into_iter().filter(|&(x, y)| c.get(x, y) & 255 == c.get(x, y) >> 16).collect::<Vec<_>>()
        };
        for step in START..START + 640 {
            for (x, y) in white(step) {
                let (x, depth) = (rig.frame.col_x(x), rig.frame.row_y(y) - rig.terrain.surface);
                let near = passings.iter().any(|&(s, px)| (s.saturating_sub(SPLASH_LEAD)..s + SPLASH_STEPS).contains(&step) && (x - px).abs() <= SPREAD + rig.frame.kx);
                assert!(near, "step {step}: a drop at {x:.1}, no dolphin passes there");
                assert!(depth > 0.0 && depth <= FOAM.1 + rig.frame.ky, "step {step}: a drop {depth:.1} mm deep");
            }
        }
        for (s, _) in passings {
            assert!(white(s + 4).len() >= 4, "no splash at step {s}");
        }
    }

    #[test]
    fn bad_input_draws_nothing() {
        let rig = Rig::new(EXT, 600.0, 300.0);
        let both = |v: &Visit, step: u64| {
            let mut c = trail_at(&rig, v, step);
            draw(&mut c, &rig.env(), v, step);
            drawn(&c).len()
        };
        assert!(both(&visit(true), START + 60) > 0);
        for x in [f64::NAN, f64::INFINITY, 1.0e300, -9000.0, 9000.0] {
            assert_eq!(both(&Visit { detail: Detail::Dolphins { cx: [x; 3] }, ..visit(true) }, START + 60), 0, "centre {x}");
        }
        assert_eq!(both(&Visit { kind: VisitorKind::Turtle, detail: Detail::None, ..visit(true) }, START + 60), 0);
        for (pos, heading) in [(V2::new(300.0, f64::NAN), 0.0), (V2::new(300.0, 1.0e300), 0.0), (V2::new(300.0, 400.0), 0.0), (V2::new(300.0, 100.0), f64::NAN)] {
            let mut c = rig.canvas();
            body(&mut c, &rig.env(), pos, heading, 0.0, true);
            assert!(drawn(&c).is_empty(), "{pos:?} {heading}");
        }
    }
}
