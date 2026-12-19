//! New Year fireworks (spec 3.3): on Jan 1 a rocket every 3-6 minutes from a random bubble vent,
//! and from 00:00 to 00:05 every vent fires every ~1.5 s. The schedule and the spark motion are pure
//! functions of the clock, the scene seed and the step; the renderer only draws what they say.
//! Geometry (`fits`) only ever changes *where* a burst goes, never how many random numbers a burst
//! draws. A vent that cannot fire at all is dropped, so each show vent has its own stream keyed on
//! its index in the scene's vent list (a dropped vent does not shift the others), and the regular
//! rockets' times come from a stream keyed on the local day, so their rhythm survives segment bounds.
use super::clock::{civil_from_days, days_from_civil, LocalClock, DAY};
use crate::geom::RectMm;
use crate::rng::{mix, Rng};
use crate::sim::{SEGMENT_STEPS, STEP_HZ};
use crate::terrain::Terrain;
use crate::world::World;
use std::f64::consts::TAU;

// Must be unique; the lane test reads the rest of the line, so no comment after the value.
const FIREWORK_LANE: u64 = 0xF12E_0001;
/// Seconds: the rocket rises for RISE, then the sparks live for SPREAD.
pub const RISE: f64 = 1.2;
pub const SPREAD: f64 = 4.8;
/// Jan 1: seconds between rocket starts.
const GAP: (f64, f64) = (180.0, 360.0);
/// The midnight show: its length after 00:00, and each vent's period with jitter, seconds.
const SHOW_SECS: i64 = 300;
const SHOW_PERIOD: (f64, f64) = (1.2, 1.8);
/// Burst height as a share of the water column above the vent (surface or the screen's top, whichever is lower).
const HEIGHT: (f64, f64) = (0.4, 0.7);
/// Spark spread radius, mm; sparks sink by SINK * t^2 mm (t seconds since the burst).
const RADIUS: (f64, f64) = (18.0, 30.0);
const MIN_RADIUS: f64 = 12.0;
const SINK: f64 = 0.8;
/// Clear water kept between the spread sparks and the screen's top edge or the surface, mm.
const MARGIN: f64 = 4.0;
const PALETTE: [u32; 5] = [0xffd84a, 0xff6ab4, 0x5ae8ff, 0x7cff6a, 0xfff8f0]; // gold, pink, cyan, green, white

/// One firework. `start_step` is segment-local (0..SEGMENT_STEPS), like `Visit::start_step`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub start_step: u64,
    /// Vent x and the ground under it (the rocket's start), mm.
    pub x: f64,
    pub y0: f64,
    /// Where it bursts, mm (above `y0`), and how far the sparks spread.
    pub top: f64,
    pub radius: f64,
    /// Colours, spark count and directions.
    pub seed: u64,
}

pub struct Spark {
    pub x: f64,
    pub y: f64,
    pub colour: u32,
    pub alpha: f32,
}

impl Burst {
    pub fn steps() -> u64 {
        ((RISE + SPREAD) * STEP_HZ as f64).round() as u64
    }
    pub fn spark_count(&self) -> usize {
        24 + (self.seed % 13) as usize
    }
    /// The rocket's head at `t` seconds after start (t < RISE): eases out as it climbs.
    pub fn head(&self, t: f64) -> Option<(f64, f64)> {
        (0.0..RISE).contains(&t).then(|| {
            let p = t / RISE;
            (self.x, self.y0 - (self.y0 - self.top) * (1.0 - (1.0 - p) * (1.0 - p)))
        })
    }
    /// The sparks at `t` seconds after the start; empty before the burst and after it fades.
    pub fn sparks(&self, t: f64) -> Vec<Spark> {
        let s = t - RISE;
        if !(0.0..SPREAD).contains(&s) {
            return Vec::new();
        }
        let n = self.spark_count();
        let (a, b) = (PALETTE[(self.seed / 11 % 5) as usize], PALETTE[(self.seed / 55 % 5) as usize]);
        let alpha = if s < SPREAD / 2.0 { 1.0 } else { 1.0 - (s - SPREAD / 2.0) / (SPREAD / 2.0) } as f32;
        (0..n)
            .map(|i| {
                let h = mix(self.seed, i as u64);
                let unit = |k: u32| ((h >> k) & 0xFFFF) as f64 / 65535.0;
                let ang = TAU * (i as f64 + 0.3 * (unit(0) - 0.5)) / n as f64;
                let r = self.radius * (0.35 + 0.65 * unit(16)) * (1.0 - (-2.5 * s).exp());
                Spark { x: self.x + ang.cos() * r, y: self.top + ang.sin() * r + SINK * s * s, colour: if i % 2 == 0 { a } else { b }, alpha }
            })
            .collect()
    }
}

/// A vent that can fire: where, which screen shows it, and one burst that is known to fit.
struct Spot {
    /// Index in the scene's vent list.
    idx: usize,
    x: f64,
    y0: f64,
    vis: RectMm,
    ceiling: f64,
    /// How many 1 mm samples up from `y0` are clear water on the screen (the rocket's column).
    clear: usize,
    /// `(top, radius)` of the fallback burst.
    safe: (f64, f64),
}

fn inside(r: &RectMm, x: f64, y: f64) -> bool {
    r.contains_x(x) && y >= r.y && y < r.bottom()
}

/// Samples `y0, y0-1, ...` that are open water on the screen, before the first rock or screen edge.
fn clear_samples(t: &Terrain, x: f64, y0: f64, vis: &RectMm) -> usize {
    let mut n = 0;
    while !t.solid(x, y0 - n as f64) && inside(vis, x, y0 - n as f64) {
        n += 1;
    }
    n
}

/// Does the rocket's column reach `top`? (Independent of the burst's radius.)
fn column_ok(spot: &Spot, top: f64) -> bool {
    let reach = spot.y0 - top;
    reach < 0.0 || (reach.floor() as usize) < spot.clear
}

/// The sparks' reach stays in open water on the screen (the column is `column_ok`'s business).
fn ring_fits(t: &Terrain, spot: &Spot, top: f64, radius: f64) -> bool {
    let sink = SINK * SPREAD * SPREAD;
    if spot.y0 - top < radius + sink + MARGIN {
        return false;
    }
    (0..32).all(|k| {
        let a = k as f64 * TAU / 32.0;
        let (px, py) = (spot.x + a.cos() * (radius + 1.0), top + a.sin() * (radius + 1.0));
        [0.0, sink / 2.0, sink].iter().all(|d| {
            let y = py + d;
            !t.solid(px, y) && inside(&spot.vis, px, y) && px >= t.x_min && px <= t.x_max && y >= spot.ceiling
        })
    })
}

fn spots(world: &World, t: &Terrain, vents: &[f64]) -> Vec<Spot> {
    vents
        .iter()
        .enumerate()
        .filter_map(|(idx, &x)| {
            let y0 = t.ground(x) - 1.0;
            let vis = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).find(|v| inside(v, x, y0))?;
            let ceiling = world.surface.max(vis.y) + MARGIN;
            let mut spot = Spot { idx, x, y0, vis, ceiling, clear: clear_samples(t, x, y0, &vis), safe: (0.0, MIN_RADIUS) };
            spot.safe.0 = (0..7).map(|k| 0.40 + 0.05 * k as f64).find_map(|frac| {
                let top = y0 - frac * (y0 - ceiling);
                (column_ok(&spot, top) && ring_fits(t, &spot, top, MIN_RADIUS)).then_some(top)
            })?;
            Some(spot)
        })
        .collect()
}

/// One burst at `spot`; always draws the same three numbers, so the stream never depends on geometry.
/// A burst that is not `keep`t skips the geometry and returns `None`.
fn burst(rng: &mut Rng, t: &Terrain, spot: &Spot, start_step: u64, keep: bool) -> Option<Burst> {
    let frac = rng.range(HEIGHT.0, HEIGHT.1);
    let mut radius = rng.range(RADIUS.0, RADIUS.1);
    let seed = rng.next_u64();
    if !keep {
        return None;
    }
    let top = (spot.y0 - frac * (spot.y0 - spot.ceiling)).max(spot.ceiling + radius + 1.0);
    if column_ok(spot, top) {
        while radius >= MIN_RADIUS && !ring_fits(t, spot, top, radius) {
            radius -= 2.0;
        }
    } else {
        radius = 0.0;
    }
    let (top, radius) = if radius >= MIN_RADIUS { (top, radius) } else { spot.safe };
    Some(Burst { start_step, x: spot.x, y0: spot.y0, top, radius, seed })
}

/// The fireworks of `segment`, sorted by start; empty unless the segment touches Jan 1.
pub fn fireworks(clock: &LocalClock, world: &World, terrain: &Terrain, vents: &[f64], scene_seed: u64, segment: u64) -> Vec<Burst> {
    let first = segment.saturating_mul(SEGMENT_STEPS);
    let Some(l0) = clock.secs_at(first) else { return Vec::new() };
    let is_jan1 = |secs: i64| {
        let d = civil_from_days(secs.div_euclid(DAY));
        (d.m == 1 && d.d == 1).then_some(d.y)
    };
    let seg_secs = (SEGMENT_STEPS / STEP_HZ) as i64;
    let Some(year) = is_jan1(l0).or_else(|| is_jan1(l0.saturating_add(seg_secs))) else { return Vec::new() };
    let spots = spots(world, terrain, vents);
    if spots.is_empty() {
        return Vec::new();
    }
    let lane = mix(scene_seed, FIREWORK_LANE);
    let day = days_from_civil(year, 1, 1);
    // The show window in segment seconds (may start before the segment).
    let show_start = (day * DAY - l0) as f64;
    let show_end = show_start + SHOW_SECS as f64;
    let step_of = |t: f64| (t * STEP_HZ as f64).floor() as u64;
    let steps = Burst::steps();
    let mut out = Vec::new();

    // Regular rockets: start times walk from 00:00 of Jan 1 on a stream keyed on the day, so the
    // rhythm continues across segments; this segment keeps those outside the show that end inside it.
    let mut rng = Rng::new(lane);
    let mut days_rng = Rng::new(mix(FIREWORK_LANE, day as u64));
    let mut t_day = days_rng.range(0.0, GAP.1);
    while t_day < DAY as f64 {
        let t = show_start + t_day; // segment seconds
        if t >= seg_secs as f64 {
            break;
        }
        let start = step_of(t.max(0.0));
        if t >= 0.0 && start + steps <= SEGMENT_STEPS && !(show_start..show_end).contains(&t) {
            let idx = (rng.next_u64() % spots.len() as u64) as usize;
            out.extend(burst(&mut rng, terrain, &spots[idx], start, true));
        }
        t_day += days_rng.range(GAP.0, GAP.1);
    }

    // The midnight show: every vent, every ~1.5 s, each vent on its own stream.
    if show_start < seg_secs as f64 && show_end > 0.0 {
        for spot in &spots {
            let mut rng = Rng::new(mix(lane, spot.idx as u64 + 1));
            let mut t = show_start + rng.range(0.0, SHOW_PERIOD.0);
            while t < show_end {
                let start = step_of(t.max(0.0));
                let keep = t >= 0.0 && start + steps <= SEGMENT_STEPS;
                out.extend(burst(&mut rng, terrain, spot, start, keep));
                t += rng.range(SHOW_PERIOD.0, SHOW_PERIOD.1);
            }
        }
    }
    out.sort_by_key(|b| b.start_step);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{new_scene, State};

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }
    fn at(y: i32, m: u32, d: u32, secs: i64) -> LocalClock {
        LocalClock::at(days_from_civil(y, m, d) * DAY + secs)
    }
    fn run(w: &World, st: &State, c: &LocalClock, segment: u64) -> Vec<Burst> {
        fireworks(c, w, &st.terrain, &st.scene.vents, st.scene_seed, segment)
    }

    #[test]
    fn jan_1_gets_rockets_every_three_to_six_minutes() {
        let w = world_of("docked");
        let c = at(2027, 1, 1, 12 * 3600);
        for seed in 0..20 {
            let st = new_scene(&w, seed, 0);
            let b = run(&w, &st, &c, 0);
            assert!(b.len() >= 4, "seed {seed}: {} bursts", b.len());
            for pair in b.windows(2) {
                let gap = pair[1].start_step - pair[0].start_step;
                assert!((5400..=10800).contains(&gap), "seed {seed}: gap {gap}");
            }
            for x in &b {
                assert!(x.start_step + Burst::steps() <= SEGMENT_STEPS);
                assert!(st.scene.vents.contains(&x.x), "seed {seed}: not a vent");
            }
        }
    }

    #[test]
    fn the_rhythm_continues_across_segment_boundaries() {
        let w = world_of("docked");
        let c = at(2027, 1, 1, 6 * 3600);
        for seed in 0..20 {
            let st = new_scene(&w, seed, 0);
            for seg in 0..4u64 {
                let a = run(&w, &st, &c, seg);
                let b = run(&w, &st, &c, seg + 1);
                let (Some(last), Some(next)) = (a.last(), b.first()) else { panic!("seed {seed} seg {seg}: empty") };
                let gap = (seg + 1) * SEGMENT_STEPS + next.start_step - (seg * SEGMENT_STEPS + last.start_step);
                // Over 6 min only when the rocket that fell in the last 6 s of the segment was dropped
                // for crossing its end: then the gap is two walk gaps (3-6 min each), never more.
                let ok = (5400..=10800 + 6 * STEP_HZ).contains(&gap) || (10800..=21600).contains(&gap);
                assert!(ok, "seed {seed} seg {seg}: gap {gap}");
            }
        }
    }

    #[test]
    fn other_days_get_none() {
        let w = world_of("docked");
        let st = new_scene(&w, 3, 0);
        assert!(run(&w, &st, &at(2026, 12, 31, 12 * 3600), 0).is_empty());
        assert!(run(&w, &st, &at(2027, 1, 2, 12 * 3600), 0).is_empty());
        assert!(run(&w, &st, &LocalClock::none(), 0).is_empty());
    }

    #[test]
    fn the_midnight_show_fires_every_vent() {
        let w = world_of("docked");
        let c = at(2026, 12, 31, 23 * 3600 + 58 * 60);
        let (m0, m5) = (3600u64, 12600u64);
        for seed in 0..20 {
            let st = new_scene(&w, seed, 0);
            let b = run(&w, &st, &c, 0);
            let mut shown = 0;
            for &v in &st.scene.vents {
                let mine: Vec<u64> = b.iter().filter(|x| x.x == v && (m0..m5).contains(&x.start_step)).map(|x| x.start_step).collect();
                if mine.is_empty() {
                    continue; // a vent that cannot fire at all is dropped
                }
                shown += 1;
                assert!(mine[0] <= m0 + 54, "seed {seed}: first at {}", mine[0]);
                assert!(*mine.last().unwrap() >= m5 - 54, "seed {seed}: last at {}", mine.last().unwrap());
                for p in mine.windows(2) {
                    assert!((36..=54).contains(&(p[1] - p[0])), "seed {seed}: period {}", p[1] - p[0]);
                }
            }
            assert!(shown >= 1, "seed {seed}: no vent fired");
            assert_eq!(shown, spots(&w, &st.terrain, &st.scene.vents).len(), "seed {seed}: a spot did not fire");
            // none on Dec 31, regular rockets resume after the show
            assert!(b.iter().all(|x| x.start_step >= m0), "seed {seed}: a burst before midnight");
            let after = b.iter().filter(|x| x.start_step >= m5 + 54).count();
            assert!(after >= 1, "seed {seed}: nothing after the show");
        }
    }

    #[test]
    fn every_spark_stays_in_open_water_on_its_screen() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let mut total = 0;
            for seed in 0..20 {
                let st = new_scene(&w, seed, 0);
                for c in [at(2027, 1, 1, 12 * 3600), at(2026, 12, 31, 23 * 3600 + 58 * 60)] {
                    for b in run(&w, &st, &c, 0) {
                        total += 1;
                        let vis = w.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).find(|v| inside(v, b.x, b.y0)).unwrap();
                        let ok = |x: f64, y: f64, what: &str, t: f64| {
                            let t_ = &st.terrain;
                            assert!(x >= t_.x_min && x <= t_.x_max, "{name} {seed} {what} t{t}: x {x} out of tank");
                            assert!(y > w.surface, "{name} {seed} {what} t{t}: above the surface");
                            assert!(!t_.solid(x, y), "{name} {seed} {what} t{t}: in the ground");
                            assert!(inside(&vis, x, y), "{name} {seed} {what} t{t}: off its screen");
                        };
                        let mut k = 0;
                        while k <= 60 {
                            let t = k as f64 * 0.1;
                            if let Some((x, y)) = b.head(t) {
                                ok(x, y, "head", t);
                            }
                            for s in b.sparks(t) {
                                ok(s.x, s.y, "spark", t);
                            }
                            k += 1;
                        }
                    }
                }
            }
            let has_vents = (0..20).any(|seed| !new_scene(&w, seed, 0).scene.vents.is_empty());
            assert!(!has_vents || total > 0, "{name}: has vents but no burst in 20 seeds");
        }
    }

    #[test]
    fn most_vents_get_a_safe_burst() {
        for name in ["docked", "row3"] {
            let w = world_of(name);
            let (mut vents, mut safe) = (0, 0);
            for seed in 0..20 {
                let st = new_scene(&w, seed, 0);
                vents += st.scene.vents.len();
                safe += spots(&w, &st.terrain, &st.scene.vents).len();
            }
            // Measured over seeds 0..20: docked 65/80 (81%), row3 56/74 (76%); the rest sit in rock or tight nooks.
            assert!(vents > 0 && safe * 100 >= vents * 70, "{name}: only {safe} of {vents} vents get a safe burst");
        }
    }

    #[test]
    fn short_screens_keep_sparks_in_open_water() {
        use crate::geom::RectPx;
        use crate::layout::Source;
        use crate::world::Screen;
        for h in [40.0, 55.0, 70.0, 90.0, 120.0] {
            let visible = RectMm { x: 0.0, y: 0.0, w: 300.0, h };
            let outer = visible.grow(8.0, 8.0, 8.0, 8.0);
            let sc = Screen { px: RectPx::new(0, 0, 1000, (1000.0 * h / 300.0) as i32), visible, outer, mirror: false };
            let w = World { screens: vec![sc], surface: -8.0, x_min: outer.x, x_max: outer.right(), source: Source::Auto };
            for seed in 0..20 {
                let st = new_scene(&w, seed, 0);
                for c in [at(2027, 1, 1, 12 * 3600), at(2026, 12, 31, 23 * 3600 + 58 * 60)] {
                    for b in run(&w, &st, &c, 0) {
                        for k in 0..=60 {
                            let t = k as f64 * 0.1;
                            let pts: Vec<(f64, f64)> = b.head(t).into_iter().chain(b.sparks(t).iter().map(|s| (s.x, s.y))).collect();
                            for (x, y) in pts {
                                assert!(!st.terrain.solid(x, y) && inside(&visible, x, y) && y > w.surface, "h {h} seed {seed} t{t}: ({x},{y})");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn no_vents_no_fireworks() {
        let w = world_of("docked");
        let st = new_scene(&w, 3, 0);
        let b = fireworks(&at(2027, 1, 1, 12 * 3600), &w, &st.terrain, &[], st.scene_seed, 0);
        assert!(b.is_empty());
    }
}
