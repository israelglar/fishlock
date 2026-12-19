//! The full moon, from the date alone: every saver of a lock computes the same answer (spec 3.2).
use super::clock::{LocalClock, DAY};
use super::schedule::Window;
use crate::rng::{mix, Rng};
use crate::sim::{Coral, SEGMENT_STEPS, STEP_HZ};
use crate::terrain::Terrain;
use std::f64::consts::TAU;

const SPAWN_LANE: u64 = 0xC05A_0001;
/// Spawning: local dates this many days after the full moon's local date, these local hours.
const SPAWN_DAYS: [i64; 3] = [3, 4, 5];
const SPAWN_HOURS: (i64, i64) = (20, 24);
pub const EPISODE_SECS: i64 = 180;
const SPAWN_CHANCE: f64 = 0.5;
/// Eggs per episode (the spec's cap on screen), release spread, one coral's puff, rise speed mm/s,
/// wobble mm, fade under the surface mm, fade at the episode's end s.
pub const EGGS: usize = 120;
const RELEASE: f64 = 100.0;
const PUFF: f64 = 12.0;
const RISE_SPEED: (f64, f64) = (1.5, 3.0);
const WOBBLE: f64 = 1.2;
const FADE: f64 = 25.0;
const END_FADE: f64 = 15.0;
const EGG_COLOURS: [u32; 2] = [0xffb6d5, 0xfff6f0]; // pink, white

const SYNODIC: f64 = 29.530588861;
/// JDE of lunation 0, the new moon of 2000-01-06 18:14 UTC; JD of the unix epoch.
const K0_JDE: f64 = 2_451_550.097_66;
const UNIX_JD: f64 = 2_440_587.5;
/// Moonlight while the full moon is at most this far from the segment's start, seconds.
const FULL_SPAN: i64 = DAY;

/// Unix seconds of full moon `k` (k = 0: 2000-01-21): Meeus ch. 49, mean phase plus its 7 largest terms.
/// The mean synodic month alone misses the published full moons by up to 13 h; this is within 4 min.
pub fn full_moon(k: i64) -> f64 {
    let k = k as f64 + 0.5;
    let r = f64::to_radians;
    let (m, mp, f) = (r(2.5534 + 29.105_356_70 * k), r(201.5643 + 385.816_935_28 * k), r(160.7108 + 390.670_502_84 * k));
    let c = -0.40614 * mp.sin() + 0.17302 * m.sin() + 0.01614 * (2.0 * mp).sin() + 0.01043 * (2.0 * f).sin()
        + 0.00734 * (mp - m).sin() - 0.00515 * (mp + m).sin() + 0.00209 * (2.0 * m).sin();
    (K0_JDE + SYNODIC * k + c - UNIX_JD) * DAY as f64
}

/// Unix seconds of the full moon nearest to unix second `t`.
pub fn nearest_full(t: i64) -> f64 {
    let k = ((t as f64 / DAY as f64 + UNIX_JD - K0_JDE) / SYNODIC - 0.5).round() as i64;
    let d = |v: f64| (v - t as f64).abs();
    [k - 1, k, k + 1].map(full_moon).into_iter().fold(f64::NAN, |best, v| if best.is_nan() || d(v) < d(best) { v } else { best })
}

/// 1 when the full moon is within a day of the segment's start, else 0 (spec 3.2).
pub fn moonlight(clock: &LocalClock, segment: u64) -> f64 {
    let Some(t) = clock.utc_at(segment.saturating_mul(SEGMENT_STEPS)) else { return 0.0 };
    if (nearest_full(t) - t as f64).abs() <= FULL_SPAN as f64 { 1.0 } else { 0.0 }
}

/// The segment's coral spawning episode, if any (spec 3.2): the local date at the segment's start is 3-5 days after the
/// local date of the full moon, at least EPISODE_SECS of 20:00-24:00 fall inside the segment, and a 50% draw says yes.
pub fn spawns(clock: &LocalClock, has_corals: bool, scene_seed: u64, segment: u64) -> Vec<Window> {
    let Some(l0) = clock.secs_at(segment.saturating_mul(SEGMENT_STEPS)) else { return Vec::new() };
    if !has_corals {
        return Vec::new();
    }
    let day = l0.div_euclid(DAY);
    // The full moon whose local date is 3-5 days back is the one nearest to 4 days back.
    let probe = (day - 4) * DAY + DAY / 2 - clock.utc_offset;
    let full_day = (nearest_full(probe).floor() as i64).saturating_add(clock.utc_offset).div_euclid(DAY);
    if !SPAWN_DAYS.contains(&(day - full_day)) {
        return Vec::new();
    }
    let len = (SEGMENT_STEPS / STEP_HZ) as i64;
    let (o0, o1) = (l0.max(day * DAY + SPAWN_HOURS.0 * 3600), (l0 + len).min(day * DAY + SPAWN_HOURS.1 * 3600));
    if o1 - o0 < EPISODE_SECS {
        return Vec::new();
    }
    let mut rng = Rng::new(mix(scene_seed, SPAWN_LANE));
    if rng.f64() >= SPAWN_CHANCE {
        return Vec::new();
    }
    let (lo, hi) = ((o0 - l0) as u64 * STEP_HZ, (o1 - EPISODE_SECS - l0) as u64 * STEP_HZ);
    let start = (lo + (rng.f64() * (hi - lo + 1) as f64) as u64).min(hi);
    vec![Window { start_step: start, end_step: start + EPISODE_SECS as u64 * STEP_HZ }]
}

pub struct Egg {
    /// Which of the episode's `EGGS` this is.
    pub index: usize,
    pub x: f64,
    pub y: f64,
    pub colour: u32,
    pub alpha: f32,
}

/// The eggs of episode `w` at segment step `step`; empty outside it. Pure in (episode, egg index, step):
/// each coral lets its eggs go in one puff, they rise with a slight wobble and fade under the surface and at the end.
pub fn eggs(w: &Window, scene_seed: u64, corals: &[Coral], terrain: &Terrain, surface: f64, step: u64) -> Vec<Egg> {
    if corals.is_empty() || !w.contains(step) {
        return Vec::new();
    }
    let seed = mix(scene_seed ^ w.start_step, SPAWN_LANE);
    let t = (step - w.start_step) as f64 / STEP_HZ as f64;
    let end = (((w.end_step - step) as f64 / STEP_HZ as f64) / END_FADE).clamp(0.0, 1.0);
    let unit = |h: u64, k: u32| ((h >> k) & 0xFFFF) as f64 / 65535.0;
    (0..EGGS)
        .filter_map(|i| {
            let (h, g) = (mix(seed, i as u64), mix(seed, (i + EGGS) as u64));
            let ci = (h >> 48) as usize % corals.len();
            let c = &corals[ci];
            let puff = unit(mix(seed, 1_000_000 + ci as u64), 0) * (RELEASE - PUFF);
            let age = t - puff - unit(h, 0) * PUFF;
            if age < 0.0 {
                return None;
            }
            let b = c.bounds();
            let x0 = c.x - b.left * 0.6 + unit(h, 16) * (b.left + b.right) * 0.6;
            let y = c.base_y - b.up * (0.5 + 0.4 * unit(h, 32)) - age * (RISE_SPEED.0 + (RISE_SPEED.1 - RISE_SPEED.0) * unit(g, 0));
            let x = x0 + WOBBLE * (age * 0.9 + unit(g, 16) * TAU).sin();
            if y <= surface || !(terrain.x_min..terrain.x_max).contains(&x) || terrain.solid(x, y) {
                return None;
            }
            let alpha = (((y - surface) / FADE).clamp(0.0, 1.0) * age.min(1.0) * end) as f32;
            (alpha > 0.0).then(|| Egg { index: i, x, y, colour: EGG_COLOURS[(g >> 40) as usize % 2], alpha })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::clock::{days_from_civil, LocalClock, DAY};

    /// Full moons of 2025-2027 (UTC, to the minute).
    /// Source: Fred Espenak, astropixels.com "Phases of the Moon 2001-2100 (GMT)".
    const TABLE: [(i32, u32, u32, i64, i64); 37] = [
        (2025, 1, 13, 22, 27), (2025, 2, 12, 13, 53), (2025, 3, 14, 6, 55), (2025, 4, 13, 0, 22),
        (2025, 5, 12, 16, 56), (2025, 6, 11, 7, 44), (2025, 7, 10, 20, 37), (2025, 8, 9, 7, 55),
        (2025, 9, 7, 18, 9), (2025, 10, 7, 3, 48), (2025, 11, 5, 13, 19), (2025, 12, 4, 23, 14),
        (2026, 1, 3, 10, 3), (2026, 2, 1, 22, 9), (2026, 3, 3, 11, 38), (2026, 4, 2, 2, 12),
        (2026, 5, 1, 17, 23), (2026, 5, 31, 8, 45), (2026, 6, 29, 23, 57), (2026, 7, 29, 14, 36),
        (2026, 8, 28, 4, 18), (2026, 9, 26, 16, 49), (2026, 10, 26, 4, 12), (2026, 11, 24, 14, 53),
        (2026, 12, 24, 1, 28), (2027, 1, 22, 12, 17), (2027, 2, 20, 23, 23), (2027, 3, 22, 10, 44),
        (2027, 4, 20, 22, 27), (2027, 5, 20, 10, 59), (2027, 6, 19, 0, 44), (2027, 7, 18, 15, 45),
        (2027, 8, 17, 7, 29), (2027, 9, 15, 23, 3), (2027, 10, 15, 13, 47), (2027, 11, 14, 3, 26),
        (2027, 12, 13, 16, 9),
    ];

    fn utc(y: i32, m: u32, d: u32, h: i64, min: i64) -> i64 {
        days_from_civil(y, m, d) * DAY + h * 3600 + min * 60
    }

    #[test]
    fn full_moons_match_the_published_table() {
        for &(y, m, d, h, min) in &TABLE {
            let t = utc(y, m, d, h, min);
            for probe in [t - 10 * DAY, t, t + 10 * DAY] {
                let err = (nearest_full(probe) - t as f64).abs();
                assert!(err < 3600.0, "{y}-{m:02}-{d:02} {h:02}:{min:02} off by {err} s from {probe}");
            }
        }
    }

    #[test]
    fn moonlight_is_on_within_a_day_of_full() {
        let at = |y, m, d, h, min| LocalClock::at(utc(y, m, d, h, min));
        assert_eq!(moonlight(&at(2026, 12, 24, 0, 0), 0), 1.0);
        assert_eq!(moonlight(&at(2026, 12, 25, 1, 0), 0), 1.0); // 23.5 h after
        assert_eq!(moonlight(&at(2026, 12, 26, 0, 0), 0), 0.0);
        assert_eq!(moonlight(&at(2026, 12, 19, 12, 0), 0), 0.0);
        assert_eq!(moonlight(&LocalClock::none(), 0), 0.0);
        // segment 1 starts 30 minutes later: 01:50, 24.4 h after
        assert_eq!(moonlight(&at(2026, 12, 25, 1, 20), 1), 0.0);
        // local 03:00 at +2 h is 01:00 UTC
        let zoned = LocalClock { utc_offset: 7200, ..LocalClock::at(utc(2026, 12, 25, 3, 0)) };
        assert_eq!(moonlight(&zoned, 0), 1.0);
    }

    fn local(y: i32, m: u32, d: u32, h: i64, min: i64) -> LocalClock {
        LocalClock::at(utc(y, m, d, h, min))
    }
    fn spawn_in(c: &LocalClock, seed: u64, s: u64) -> Vec<Window> {
        spawns(c, true, mix(seed, s), s)
    }
    fn any_spawn(c: &LocalClock, segment: u64) -> bool {
        (0..200).any(|seed| !spawn_in(c, seed, segment).is_empty())
    }

    #[test]
    fn spawning_comes_three_to_five_evenings_after_full_moon() {
        let c = local(2026, 12, 27, 20, 0);
        let (mut yes, mut all) = (0, 0);
        for seed in 0..200 {
            for s in 0..8 {
                let ws = spawn_in(&c, seed, s);
                all += 1;
                assert!(ws.len() <= 1);
                let Some(w) = ws.first() else { continue };
                yes += 1;
                assert_eq!(w.end_step - w.start_step, EPISODE_SECS as u64 * STEP_HZ);
                assert!(w.end_step <= SEGMENT_STEPS);
                let l = c.secs_at(s * SEGMENT_STEPS + w.start_step).unwrap();
                let (day, sec) = (l.div_euclid(DAY), l.rem_euclid(DAY));
                assert_eq!(day, days_from_civil(2026, 12, 27));
                assert!((20 * 3600..=23 * 3600 + 57 * 60).contains(&sec), "starts at {sec}");
            }
        }
        let share = yes as f64 / all as f64;
        println!("spawning share {share}");
        assert!((0.35..0.65).contains(&share), "share {share}");
        assert!(any_spawn(&local(2026, 12, 28, 20, 0), 0));
        assert!(any_spawn(&local(2026, 12, 29, 20, 0), 0));
        assert!(!any_spawn(&local(2026, 12, 26, 20, 0), 0));
        assert!(!any_spawn(&local(2026, 12, 30, 20, 0), 0));
        assert!(!any_spawn(&local(2026, 12, 27, 12, 0), 0));
        assert!(spawns(&c, false, 1, 0).is_empty());
    }

    #[test]
    fn spawning_needs_three_minutes_of_the_window() {
        for seed in 0..200 {
            for w in spawn_in(&local(2026, 12, 27, 19, 45), seed, 0) {
                assert!(w.start_step >= 27000);
            }
        }
        assert!(!any_spawn(&local(2026, 12, 27, 23, 58), 0));
        let c = local(2026, 12, 27, 23, 57);
        let want = vec![Window { start_step: 0, end_step: 5400 }];
        assert!((0..200).any(|seed| spawn_in(&c, seed, 0) == want));
    }

    #[test]
    fn spawning_follows_the_local_date_of_the_full_moon() {
        // full moon 2026-12-24 01:28 UTC is Dec 23 23:28 at -2 h
        let zoned = |d, h| LocalClock { utc_offset: -7200, ..local(2026, 12, d, h, 0) };
        assert!(any_spawn(&zoned(26, 21), 0));
        assert!(!any_spawn(&zoned(29, 21), 0));
    }

    fn scene_of(name: &str, seed: u64) -> crate::sim::State {
        let (m, c) = crate::fixtures::by_name(name).unwrap();
        crate::sim::Sim::new(crate::world::World::build(&m, &c), seed, 0).state
    }

    #[test]
    fn eggs_rise_from_corals_and_stay_in_water() {
        let w = Window { start_step: 1000, end_step: 1000 + 5400 };
        let (mut most, mut scenes) = (0, 0);
        for name in crate::fixtures::scene_worlds() {
            for seed in 0..20 {
                let st = scene_of(name, seed);
                let corals = &st.scene.corals;
                if corals.is_empty() {
                    assert!(eggs(&w, st.scene_seed, corals, &st.terrain, st.terrain.surface, 3000).is_empty());
                    continue;
                }
                scenes += 1;
                let mut prev: Vec<Egg> = Vec::new();
                let mut peak = 0;
                for step in (1000..6400).step_by(30) {
                    let es = eggs(&w, st.scene_seed, corals, &st.terrain, st.terrain.surface, step);
                    assert!(es.len() <= EGGS);
                    peak = peak.max(es.len());
                    for e in &es {
                        assert!(e.y > st.terrain.surface && !st.terrain.solid(e.x, e.y));
                        assert!((st.terrain.x_min..st.terrain.x_max).contains(&e.x));
                        assert!(e.alpha > 0.0 && e.alpha <= 1.0);
                        if let Some(p) = prev.iter().find(|p| p.index == e.index) {
                            assert!(e.y <= p.y, "egg {} sank", e.index);
                        }
                    }
                    prev = es;
                }
                most = most.max(peak);
                for step in [0, 999, 6400, 9000] {
                    assert!(eggs(&w, st.scene_seed, corals, &st.terrain, st.terrain.surface, step).is_empty());
                }
            }
        }
        assert!(scenes > 0);
        assert!(most >= 40, "at most {most} eggs at once");
    }

    #[test]
    fn eggs_are_a_function_of_the_step() {
        let w = Window { start_step: 1000, end_step: 6400 };
        let mut seen = 0;
        for name in crate::fixtures::scene_worlds() {
            let st = scene_of(name, 3);
            let run = || {
                eggs(&w, st.scene_seed, &st.scene.corals, &st.terrain, st.terrain.surface, 3000)
                    .iter()
                    .map(|e| (e.x.to_bits(), e.y.to_bits()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(run(), run());
            seen += usize::from(!run().is_empty());
        }
        assert!(seen > 0, "no fixture had eggs at step 3000: the test compared nothing");
    }
}
