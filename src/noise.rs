//! Deterministic value noise, ported from the rich-tank mockup
//! (`docs/superpowers/mockups/2026-12-17-rich-tank.html`: `h2`, `n1`, `f1`, `n2`, `bay`).
//! Pure integer hashing, so every saver and every platform draws the same water.
//! JS `Math.imul` is `wrapping_mul`; `>>>` is a logical shift on `u32`.

/// Integer lattice hash to [0, 1).
pub fn hash2(x: i32, y: i32) -> f64 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    f64::from((h ^ ((h as u32) >> 16) as i32) as u32) / 4_294_967_296.0
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Mockup `h2` on float inputs (`|0` truncates towards zero, like `as i32`).
pub fn h2(x: f64, y: f64) -> f64 {
    hash2(x as i32, y as i32)
}

/// Smoothstep of `v` clamped to 0..1.
pub fn smoothstep(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// One-dimensional value noise in [0, 1). `seed` picks the lane.
pub fn n1(x: f64, seed: i32) -> f64 {
    let f = x.floor();
    let i = f as i32;
    lerp(hash2(i, seed), hash2(i.wrapping_add(1), seed), smooth(x - f))
}

/// Three octaves of `n1`, weighted .6/.28/.12.
pub fn f1(x: f64, seed: i32) -> f64 {
    n1(x, seed) * 0.6 + n1(x * 2.3, seed.wrapping_add(9)) * 0.28 + n1(x * 5.1, seed.wrapping_add(21)) * 0.12
}

/// Two-dimensional value noise in [0, 1).
pub fn n2(x: f64, y: f64, seed: i32) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let (i, j) = (fx as i32, fy as i32);
    let (a, b) = (smooth(x - fx), smooth(y - fy));
    let k = seed.wrapping_mul(57);
    let (i0, i1) = (i.wrapping_add(k), i.wrapping_add(1).wrapping_add(k));
    let j1 = j.wrapping_add(1);
    lerp(
        lerp(hash2(i0, j), hash2(i1, j), a),
        lerp(hash2(i0, j1), hash2(i1, j1), a),
        b,
    )
}

const BAYER: [u8; 64] = [
    0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28, 52, 20, 62, 30,
    54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23,
    61, 29, 53, 21,
];

/// 8x8 ordered-dither threshold in (0, 1), tiling over all integer coordinates.
pub fn bayer(x: i32, y: i32) -> f64 {
    (f64::from(BAYER[((y & 7) * 8 + (x & 7)) as usize]) + 0.5) / 64.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    // Expected values below were produced by running the mockup's own JS functions in node.

    #[test]
    fn hash2_matches_mockup() {
        let cases = [
            (0, 0, 0.0),
            (1, 2, 0.49724659905768931),
            (-1, -1, 0.062055924907326698),
            (123456, -98765, 0.85322878276929259),
            (2147483647, -2147483648, 0.54049834539182484),
            (-7, 300, 0.54213094362057745),
        ];
        for (x, y, want) in cases {
            assert!(close(hash2(x, y), want), "hash2({x},{y}) = {}", hash2(x, y));
        }
    }

    #[test]
    fn n1_matches_mockup() {
        let cases = [
            (0.5, 3, 0.57002611807547510),
            (-2.3, 7, 0.73452035134471960),
            (10.75, -4, 0.37001017506554490),
            (1234.567, 99, 0.83346263465069004),
        ];
        for (x, s, want) in cases {
            assert!(close(n1(x, s), want), "n1({x},{s}) = {}", n1(x, s));
        }
    }

    #[test]
    fn f1_matches_mockup() {
        let cases = [
            (0.5, 3, 0.57023963007591205),
            (-2.3, 7, 0.53385038817978292),
            (10.75, -4, 0.53464366632364202),
            (1234.567, 99, 0.79525750827015929),
        ];
        for (x, s, want) in cases {
            assert!(close(f1(x, s), want), "f1({x},{s}) = {}", f1(x, s));
        }
    }

    #[test]
    fn n2_matches_mockup() {
        let cases = [
            (0.5, 0.5, 1, 0.22794697660719976),
            (-3.2, 4.7, 2, 0.22999265660469231),
            (12.3, -8.1, 5, 0.63524027009564610),
            (100.9, 200.1, -3, 0.83549499739523003),
        ];
        for (x, y, s, want) in cases {
            assert!(close(n2(x, y, s), want), "n2({x},{y},{s}) = {}", n2(x, y, s));
        }
    }

    #[test]
    fn bayer_matches_mockup() {
        let cases = [
            (0, 0, 0.0078125),
            (1, 0, 0.5078125),
            (0, 1, 0.7578125),
            (7, 7, 0.3359375),
            (8, 8, 0.0078125),
            (-1, -1, 0.3359375),
            (-3, 5, 0.2734375),
            (13, -2, 0.7109375),
        ];
        for (x, y, want) in cases {
            assert_eq!(bayer(x, y), want, "bayer({x},{y})");
        }
    }

    #[test]
    fn everything_stays_in_unit_interval() {
        for i in -60..60 {
            for j in -60..60 {
                let (x, y) = (i as f64 * 0.37 + 0.11, j as f64 * 0.53 - 0.07);
                for v in [hash2(i * 997, j * 1013), n1(x, j), f1(x, j), n2(x, y, i), bayer(i, j)] {
                    assert!((0.0..1.0).contains(&v), "{v} out of range at {i},{j}");
                }
            }
        }
    }

    #[test]
    fn extreme_inputs_do_not_panic() {
        for s in [i32::MIN, i32::MAX, 0] {
            for x in [f64::MAX, f64::MIN, 1e300, -1e300, f64::NAN, f64::INFINITY, 2147483647.5] {
                let _ = (n1(x, s), f1(x, s), n2(x, x, s));
            }
        }
        let _ = (hash2(i32::MIN, i32::MAX), bayer(i32::MIN, i32::MIN));
    }
}
