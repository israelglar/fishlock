//! The full moon, from the date alone: every saver of a lock computes the same answer (spec 3.2).
use super::clock::{LocalClock, DAY};
use crate::sim::SEGMENT_STEPS;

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
}
