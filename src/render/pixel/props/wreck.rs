//! The shipwreck: a listing hull of planks with portholes, a hole in the side, a broken mast
//! with a torn sail, rope, a crow's nest and a bowsprit. Ports the mockup's `wreck`.

use super::{h2, Pen, WOOD};
use crate::noise::{lerp, n1, n2};
use crate::render::pixel::ground::MOSS;
use crate::render::pixel::light::{hex, mul, Rgb};


/// Mockup x of the centre of the drawn extent (-73..+103 around the origin, bowsprit included).
const CENTRE: f64 = 15.0;

fn wood(i: usize) -> Rgb {
    hex(WOOD[i])
}

pub fn draw(p: &mut Pen) {
    p.off = -CENTRE;
    let a = -0.13f64;
    let (ca, sa) = (a.cos(), a.sin());
    let t = |u: f64, v: f64| (u * ca - v * sa, u * sa + v * ca);
    let mast = |p: &mut Pen, u: f64, h: f64, br: bool| {
        let (a, b) = (t(u, -28.0), t(u + if br { 3.0 } else { 0.0 }, -28.0 - h));
        p.line(a, b, 4, |k| wood(if k < 0.3 { 4 } else if k > 0.7 { 1 } else { 3 }));
        b
    };
    let q = mast(p, -12.0, 62.0, false);
    let yd = t(-12.0, -76.0);
    p.line((yd.0 - 25.0, yd.1 + 5.0), (yd.0 + 23.0, yd.1 - 4.0), 2, |k| wood(if k < 0.5 { 4 } else { 2 }));
    sail(p, yd);
    // Crow's nest.
    for x in -5..6 {
        for y in 0..5 {
            if y < 1 || y > 3 || x % 2 == 0 {
                p.pl(q.0 + f64::from(x), q.1 + 9.0 + f64::from(y), wood(if y < 1 { 5 } else { 2 }));
            }
        }
    }
    mast(p, 28.0, 30.0, true);
    for i in 0..=44 {
        let s = f64::from(i) / 44.0;
        let pt = t(lerp(-12.0, 56.0, s), lerp(-84.0, -38.0, s) + (s * std::f64::consts::PI).sin() * 6.0);
        if i % 9 < 8 {
            p.pl(pt.0, pt.1, wood(1));
        }
    }
    hull(&mut |x, y, c, _| p.pl(f64::from(x), f64::from(y), c));
    let (bs, be) = (t(80.0, -46.0), t(112.0, -62.0));
    p.line(bs, be, 2, |k| wood(if k < 0.5 { 5 } else { 2 }));
}

/// The torn sail hanging from the yard.
fn sail(p: &mut Pen, yd: (f64, f64)) {
    for x in -22..20 {
        let xf = f64::from(x);
        let l = 24.0 * (0.35 + 0.65 * n1(xf / 5.0, 31)) * if x > 4 { 0.62 } else { 1.0 };
        let mut y = 2.0;
        while y < l {
            if n2(xf / 5.0, y / 6.0, 4) <= 0.74 {
                let s = if (xf * 0.45 + y * 0.07).sin() > 0.0 { 0xb9b39a } else { 0x938d7c };
                p.pl(yd.0 + xf, yd.1 + y - xf * 0.19, mul(hex(s), (0.95 - 0.012 * y) as f32));
            }
            y += 1.0;
        }
    }
}

/// The hole's local cells, walked once per process like `glass`.
pub fn hole() -> &'static [(i32, i32)] {
    static ALL: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let mut out = Vec::new();
        hull(&mut |x, y, _, part| {
            if part == Part::Hole {
                out.push((x - CENTRE as i32, y));
            }
        });
        out
    })
}

/// `portholes()`, walked once per process: the hull is the same for every wreck and the walk is costly.
pub fn glass() -> &'static [Vec<(i32, i32)>; 4] {
    static ALL: std::sync::OnceLock<[Vec<(i32, i32)>; 4]> = std::sync::OnceLock::new();
    ALL.get_or_init(portholes)
}

/// The four porthole glasses, in local cells (the module's `off` applied): the cells where the hull
/// draws glass and no moss covers it. Walks the whole hull, so call it only for a wreck that is seen.
pub fn portholes() -> [Vec<(i32, i32)>; 4] {
    let mut out: [Vec<(i32, i32)>; 4] = Default::default();
    hull(&mut |x, y, _, part| {
        if let Part::Glass(i) = part {
            out[i].push((x - CENTRE as i32, y));
        }
    });
    out
}

/// What a hull cell shows, for the overlays: porthole glass (by index), the hole in the side (its bared ribs too), or
/// anything else.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Hull,
    Glass(usize),
    Hole,
}

/// Planked hull in the ship's own (u, v) frame: top edge, keel, planks, joints, hole, portholes, moss.
/// Calls `put(x, y, colour, part)` for every cell, in mockup cells (before `off`).
fn hull(put: &mut dyn FnMut(i32, i32, Rgb, Part)) {
    let a = -0.13f64;
    let (ca, sa) = (a.cos(), a.sin());
    let top = |u: f64| -30.0 - if u > 38.0 { (u - 38.0) * 0.36 } else { 0.0 } - if u < -44.0 { 14.0 } else { 0.0 };
    let keel = |u: f64| -(u.abs() / 72.0).powi(3) * 22.0 + 6.0;
    for yy in -120..30 {
        for xx in -95..110 {
            let (x, y) = (f64::from(xx), f64::from(yy));
            let (u, v) = (x * ca + y * sa, -x * sa + y * ca);
            if u < -70.0 || u > 84.0 {
                continue;
            }
            let t = top(u) + if h2(u / 3.0, 77.0) > 0.75 { 2.0 } else { 0.0 };
            let b = if u > 60.0 { lerp(-12.0, -44.0, (u - 60.0) / 24.0) } else { keel(u) };
            if v < t || v > b {
                continue;
            }
            let pk = ((v + 60.0) / 4.0).floor();
            let edge = (v + 60.0) % 4.0 < 1.0;
            let joint = ((u + pk * 17.0 + 200.0) as i32) % 26 == 0;
            let mut s: i32 = if edge || joint { 1 } else { 3 + if h2(pk, (u + pk * 17.0 + 200.0) / 26.0) > 0.5 { 0 } else { -1 } };
            if v < t + 2.0 {
                s = 5;
            } else if v < t + 4.0 {
                s = 2;
            }
            if v > -2.0 {
                s = (s - 1).max(0);
            }
            let hole = ((u - 12.0) / 15.0).hypot((v + 12.0) / 8.5) + 0.35 * n2(u / 4.0, v / 4.0, 2);
            if hole < 0.95 {
                s = if ((u + 300.0) as i32) % 8 < 2 && hole < 0.85 { 2 } else { 0 };
            }
            let h3 = ((u + 40.0) / 7.0).hypot((v + 16.0) / 5.0) + 0.3 * n2(u / 3.0, v / 3.0, 6);
            if h3 < 0.9 {
                s = 0;
            }
            let mut c = wood(s as usize);
            let mut part = if hole < 0.95 { Part::Hole } else { Part::Hull };
            for (i, pu) in [-58.0, -26.0, 42.0, 54.0].into_iter().enumerate() {
                let d = (u - pu).hypot(v + 24.0 - if pu > 40.0 { 5.0 } else { 0.0 });
                if d < 2.2 {
                    c = wood(0);
                    part = Part::Glass(i);
                } else if d < 3.3 {
                    c = hex(0xb98a3a);
                    part = Part::Hull;
                }
            }
            if s != 0 && n2(u / 7.0, v / 5.0, 15) > 0.76 {
                c = hex(MOSS[if s > 3 { 2 } else if s > 2 { 1 } else { 0 }]);
                if part != Part::Hole {
                    part = Part::Hull;
                }
            }
            put(xx, yy, c, part);
        }
    }
}
