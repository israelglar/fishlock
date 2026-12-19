//! Clock light: the mockup's time-of-day table, interpolated to any hour.
//! `Light` owns the water colours, the tint for lit things and a precomputed
//! depth ramp, so per-pixel `water()` is a lookup. It never enters the sim.

use crate::noise::lerp;

/// Colour as 0..255 channel values (float so blends do not band before the final pack).
pub type Rgb = [f32; 3];

/// `0xRRGGBB` to channels.
pub fn hex(c: u32) -> Rgb {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

/// Linear blend; with `a == b` the result is exactly `a`.
pub fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |i: usize| lerp(f64::from(a[i]), f64::from(b[i]), t) as f32;
    [m(0), m(1), m(2)]
}

/// Scale every channel.
pub fn mul(a: Rgb, k: f32) -> Rgb {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// `0x00RRGGBB`, clamped and rounded like a JS `Uint8ClampedArray` store (ties to even, NaN to 0).
pub fn pack(c: Rgb) -> u32 {
    let ch = |v: f32| if v.is_nan() { 0 } else { v.clamp(0.0, 255.0).round_ties_even() as u32 };
    ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2])
}

/// One keyframe: hour, top, mid, deep colours, tint, shaft strength, night amount.
type Key = (f64, u32, u32, u32, [f64; 3], f64, f64);

/// Copied as is from the mockup's `TOD`.
const TOD: [Key; 9] = [
    (0.0, 0x1c3f78, 0x0d2350, 0x050c26, [0.40, 0.52, 0.88], 0.20, 1.0),
    (4.8, 0x1c3f78, 0x0d2350, 0x050c26, [0.40, 0.52, 0.88], 0.20, 1.0),
    (6.8, 0xf2b8a0, 0x5f7fb0, 0x17264e, [0.92, 0.82, 0.88], 0.55, 0.35),
    (9.5, 0x8fe6e4, 0x2596bd, 0x0a3358, [1.0, 1.0, 1.0], 1.0, 0.0),
    (15.5, 0x8fe6e4, 0x2596bd, 0x0a3358, [1.0, 1.0, 1.0], 1.0, 0.0),
    (18.6, 0xffbe6e, 0xb8527c, 0x2a1748, [1.0, 0.78, 0.74], 0.8, 0.3),
    (20.2, 0x5a4a8c, 0x2c2a66, 0x0a0d2c, [0.6, 0.58, 0.86], 0.3, 0.8),
    (21.8, 0x1c3f78, 0x0d2350, 0x050c26, [0.40, 0.52, 0.88], 0.20, 1.0),
    (24.0, 0x1c3f78, 0x0d2350, 0x050c26, [0.40, 0.52, 0.88], 0.20, 1.0),
];

/// Full-moon night colours mixed into top, mid and deep by `MOON_MIX` x w, the tint by `MOON_TINT_MIX` x w, and the
/// shaft strength pulled to `MOON_SHAFT` by w, where w is the moonlight times the night amount.
const MOON_TOP: u32 = 0x4a6f9e;
const MOON_MID: u32 = 0x1a3a6e;
const MOON_DEEP: u32 = 0x0a1838;
const MOON_MIX: (f64, f64, f64) = (0.30, 0.25, 0.15);
const MOON_TINT: [f32; 3] = [0.62, 0.70, 0.92];
const MOON_TINT_MIX: f32 = 0.35;
const MOON_SHAFT: f32 = 0.6;

/// Depth ramp resolution: `RAMP_N + 1` entries over depth 0..1.
const RAMP_N: usize = 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub top: Rgb,
    pub mid: Rgb,
    pub deep: Rgb,
    pub tint: [f32; 3],
    pub shaft: f32,
    pub night: f32,
    /// Moonlight in force: the segment's moon times the night amount.
    pub moon: f32,
    ramp: Vec<Rgb>,
}

/// Exact water colour at depth `t` (0 surface .. 1 floor), the mockup's `waterF`.
fn water_exact(top: Rgb, mid: Rgb, deep: Rgb, t: f64) -> Rgb {
    if t < 0.42 {
        mix(top, mid, (t / 0.42).powf(0.8))
    } else {
        mix(mid, deep, ((t - 0.42) / 0.58).powf(0.75))
    }
}

impl Light {
    /// Light at a local `hour` without moonlight.
    pub fn at(hour: f64) -> Light {
        Light::at_moon(hour, 0.0)
    }

    /// Light at a local `hour` with `moon` (0..1) extra moonlight, which counts only as far as it is night.
    /// Wraps into 0..24; non-finite becomes noon.
    pub fn at_moon(hour: f64, moon: f64) -> Light {
        let h = if hour.is_finite() { hour.rem_euclid(24.0) } else { 12.0 };
        let mut i = 0;
        while i < TOD.len() - 2 && h >= TOD[i + 1].0 {
            i += 1;
        }
        let (a, b) = (&TOD[i], &TOD[i + 1]);
        let t = ((h - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        let mut top = mix(hex(a.1), hex(b.1), t);
        let mut mid = mix(hex(a.2), hex(b.2), t);
        let mut deep = mix(hex(a.3), hex(b.3), t);
        let tint = |k: usize| lerp(a.4[k], b.4[k], t) as f32;
        let mut tints = [tint(0), tint(1), tint(2)];
        let mut shaft = lerp(a.5, b.5, t) as f32;
        let night = lerp(a.6, b.6, t) as f32;
        // Moonlight: nights only. Day (w == 0) keeps exactly the expressions above.
        let w = if moon.is_finite() { moon.clamp(0.0, 1.0) as f32 * night } else { 0.0 };
        if w > 0.0 {
            let wf = f64::from(w);
            top = mix(top, hex(MOON_TOP), MOON_MIX.0 * wf);
            mid = mix(mid, hex(MOON_MID), MOON_MIX.1 * wf);
            deep = mix(deep, hex(MOON_DEEP), MOON_MIX.2 * wf);
            for (k, t) in tints.iter_mut().enumerate() {
                *t += (MOON_TINT[k] - *t) * MOON_TINT_MIX * w;
            }
            shaft = MOON_SHAFT * w + shaft * (1.0 - w);
        }
        let ramp = (0..=RAMP_N).map(|k| water_exact(top, mid, deep, k as f64 / RAMP_N as f64)).collect();
        Light {
            top,
            mid,
            deep,
            tint: tints,
            shaft,
            night,
            moon: w,
            ramp,
        }
    }

    /// Water colour at depth `t` (clamped to 0..1), interpolated from the ramp so it has no steps.
    pub fn water(&self, t: f64) -> Rgb {
        let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
        let p = t * RAMP_N as f64;
        let i = (p as usize).min(RAMP_N - 1);
        mix(self.ramp[i], self.ramp[i + 1], p - i as f64)
    }

    /// Colour `c` as seen in the water at depth `t`: tinted, then hazed towards the water colour.
    pub fn lit(&self, c: Rgb, t: f64, haze: f32) -> Rgb {
        let d = (0.07 + 0.30 * t + f64::from(haze)).clamp(0.0, 1.0);
        let tinted = [c[0] * self.tint[0], c[1] * self.tint[1], c[2] * self.tint[2]];
        mix(tinted, self.water(t), d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_every_keyframe_equals_the_table() {
        for k in &TOD[..TOD.len() - 1] {
            let l = Light::at(k.0);
            assert_eq!(l.top, hex(k.1), "top at {}", k.0);
            assert_eq!(l.mid, hex(k.2));
            assert_eq!(l.deep, hex(k.3));
            assert_eq!(l.tint, [k.4[0] as f32, k.4[1] as f32, k.4[2] as f32]);
            assert_eq!(l.shaft, k.5 as f32);
            assert_eq!(l.night, k.6 as f32);
        }
    }

    #[test]
    fn midpoint_is_the_linear_blend() {
        let l = Light::at(8.15); // halfway from 6.8 to 9.5
        let want = mix(hex(0xf2b8a0), hex(0x8fe6e4), 0.5);
        for c in 0..3 {
            assert!((l.top[c] - want[c]).abs() < 1e-3);
        }
        assert!((l.night - 0.175).abs() < 1e-5);
    }

    #[test]
    fn midnight_wraps_and_is_continuous() {
        assert_eq!(Light::at(0.0), Light::at(24.0));
        assert_eq!(Light::at(-1.0), Light::at(23.0));
        assert_eq!(Light::at(49.5), Light::at(1.5));
        let steps = 24 * 60 * 4; // every 15 s of a day
        let mut prev = Light::at(0.0);
        for s in 1..=steps {
            let l = Light::at(s as f64 / (steps as f64 / 24.0));
            for c in 0..3 {
                assert!((l.top[c] - prev.top[c]).abs() < 0.5, "top jumps at step {s}");
                assert!((l.mid[c] - prev.mid[c]).abs() < 0.5);
                assert!((l.deep[c] - prev.deep[c]).abs() < 0.5);
                assert!((l.tint[c] - prev.tint[c]).abs() < 0.01);
            }
            assert!((l.shaft - prev.shaft).abs() < 0.01 && (l.night - prev.night).abs() < 0.01);
            prev = l;
        }
    }

    #[test]
    fn steady_day_and_night_compare_equal() {
        assert_eq!(Light::at(9.5), Light::at(12.0));
        assert_eq!(Light::at(12.0), Light::at(15.5));
        assert_eq!(Light::at(21.8), Light::at(23.9));
        assert_eq!(Light::at(0.0), Light::at(3.0));
        assert_eq!(Light::at(3.0), Light::at(4.8));
        assert_ne!(Light::at(12.0), Light::at(12.0 + 4.0));
    }

    #[test]
    fn odd_hours_do_not_panic() {
        for h in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e300, 1e300, -0.0, 24.0, -1e-20] {
            let l = Light::at(h);
            let _ = (l.water(0.5), l.lit([1.0; 3], 0.5, 0.1));
        }
        assert_eq!(Light::at(f64::NAN), Light::at(12.0));
    }

    #[test]
    fn ramp_is_within_one_unit_of_exact() {
        for hour in [0.0, 6.8, 8.0, 12.0, 18.6, 19.5, 20.2, 21.0] {
            let l = Light::at(hour);
            for k in 0..=5000 {
                let t = k as f64 / 5000.0;
                let (got, want) = (l.water(t), water_exact(l.top, l.mid, l.deep, t));
                for c in 0..3 {
                    assert!((got[c] - want[c]).abs() <= 1.0, "hour {hour} t {t} ch {c}: {} vs {}", got[c], want[c]);
                }
            }
        }
    }

    #[test]
    fn water_clamps_depth() {
        let l = Light::at(12.0);
        assert_eq!(l.water(-3.0), l.water(0.0));
        assert_eq!(l.water(9.0), l.water(1.0));
        assert_eq!(l.water(f64::NAN), l.water(0.0));
        assert_eq!(l.water(0.0), l.top);
        assert_eq!(l.water(1.0), l.deep);
    }

    #[test]
    fn lit_tints_then_hazes() {
        let l = Light::at(7.0);
        let c = [200.0, 100.0, 50.0];
        // haze large enough to saturate: pure water
        assert_eq!(l.lit(c, 0.3, 5.0), l.water(0.3));
        // surface, no haze: 7 % towards water
        let d = 0.07;
        let got = l.lit(c, 0.0, 0.0);
        for k in 0..3 {
            let want = c[k] * l.tint[k] * (1.0 - d) + l.top[k] * d;
            assert!((got[k] - want).abs() < 1e-3);
        }
    }

    #[test]
    fn moonlight_changes_only_nights() {
        assert_eq!(Light::at_moon(12.0, 1.0), Light::at(12.0));
        let (plain, lit) = (Light::at(23.0), Light::at_moon(23.0, 1.0));
        assert_eq!(lit.moon, 1.0);
        assert!(lit.shaft > plain.shaft + 0.2, "shaft {} vs {}", lit.shaft, plain.shaft);
        let sum = |c: Rgb| c[0] + c[1] + c[2];
        assert!(sum(lit.top) > sum(plain.top));
        assert!(sum(lit.mid) > sum(plain.mid));
    }

    #[test]
    fn pack_clamps_and_rounds() {
        assert_eq!(pack([255.0, 0.0, 128.0]), 0x00ff0080);
        assert_eq!(pack([300.0, -5.0, 0.4]), 0x00ff0000);
        assert_eq!(pack([0.5, 1.5, 2.5]), 0x0000_0202);
        assert_eq!(pack([f32::NAN, 0.6, 254.5]), 0x0000_01fe);
        assert_eq!(hex(0x12abef), [18.0, 171.0, 239.0]);
        assert_eq!(mul([1.0, 2.0, 3.0], 2.0), [2.0, 4.0, 6.0]);
        assert_eq!(mix([0.0; 3], [10.0; 3], 0.25), [2.5; 3]);
    }
}
