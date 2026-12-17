//! Corals and starfish: branching, brain, tube, fan and table corals in the mockup's six
//! palettes. Sizes come from the scene in mm and become art pixels on the 1.5 mm basis.

use super::{coral_palette, h2, round, Pen};
use crate::noise::n1;
use crate::render::pixel::frame::PX;
use crate::render::pixel::light::{hex, Rgb};
use crate::rng::Rng;
use crate::sim::{Coral, CoralKind};

/// `ground(x)` is the local row of the first ground row in local column `x`.
pub fn draw(p: &mut Pen, c: &Coral, ground: &dyn Fn(i32) -> i32) {
    let cs = coral_palette(c.palette);
    let mut rng = Rng::new(c.seed);
    let px = c.size / PX;
    match c.kind {
        CoralKind::Branch => c.branch_strokes(&mut |s| {
            p.line(s.from, s.to, s.width, |k| cs[if k < 0.34 { 2 } else if k > 0.7 { 0 } else { 1 }]);
            if s.tip {
                p.pl(s.to.0, s.to.1 - 1.0, cs[3]);
            }
        }),
        CoralKind::Brain => brain(p, round(px) as i32, &cs, (c.seed % 997) as i32, ground),
        CoralKind::Tube => tubes(p, &mut rng, round(c.size / (5.0 * PX)).max(1.0) as i32, &cs),
        CoralKind::Fan => fan(p, &mut rng, round(px), &cs),
        CoralKind::Table => table(p, round(px), &cs),
    }
}

fn rr(rng: &mut Rng, a: f64, b: f64) -> f64 {
    rng.range(a, b)
}

/// A dome lying on the sand. Its lower edge is uneven and follows the ground: the mockup's
/// straight one would show.
fn brain(p: &mut Pen, r: i32, cs: &[Rgb; 4], seed: i32, ground: &dyn Fn(i32) -> i32) {
    let rf = f64::from(r);
    let lie = ground(0);
    for x in -r - 2..=r + 2 {
        let u = f64::from(x) / (rf + 2.0);
        let dip = (2.6 * (1.0 - u.powi(4)) + 1.6 * (n1(f64::from(x) / 2.5, seed) - 0.5)).round().clamp(0.0, 3.0) as i32;
        // Uphill it lies on the sand; downhill it reaches down to it.
        let sand = (ground(x) - lie).clamp(0, 3) + dip;
        for y in -r..sand {
            let (xf, yf) = (f64::from(x), f64::from(y));
            if (xf / (rf + 2.0)).powi(2) + (yf / rf).powi(2) < 1.0 {
                let w = (xf * 0.95 + (yf * 0.8).sin() * 1.7).sin() * (yf * 0.7 + xf * 0.2).cos();
                let mut s: i32 = i32::from(w > 0.1);
                if yf < -rf * 0.35 && xf < rf * 0.4 {
                    s += 1;
                }
                if (xf / (rf + 2.0)).powi(2) + ((yf - 1.2) / rf).powi(2) >= 1.0 {
                    s = 3;
                }
                p.pl(xf, yf + f64::from(lie), cs[s.clamp(0, 3) as usize]);
            }
        }
    }
}

/// `n` tubes of 5 px; the group is centred on the anchor.
fn tubes(p: &mut Pen, rng: &mut Rng, n: i32, cs: &[Rgb; 4]) {
    let cx = -f64::from(n - 1) / 2.0;
    for i in 0..n {
        let x = cx + f64::from(i * 5 - n * 2) + round(rr(rng, -1.0, 1.0));
        let h = round(rr(rng, 10.0, 24.0));
        let w = 4;
        let mut y = 0.0;
        while y < h {
            for k in 0..w {
                p.pl(x + f64::from(k), -y, cs[if k == 0 { 2 } else if k == w - 1 { 0 } else { 1 }]);
            }
            y += 1.0;
        }
        for k in -1..=w {
            p.pl(x + f64::from(k), -h, cs[2]);
        }
        for k in 0..w {
            p.pl(x + f64::from(k), -h - 1.0, cs[if k == 0 || k == w - 1 { 3 } else { 0 }]);
        }
    }
}

fn fan(p: &mut Pen, rng: &mut Rng, r: f64, cs: &[Rgb; 4]) {
    let mut a: f64 = -2.75;
    while a <= -0.4 {
        let l = r * (0.8 + 0.2 * (a * 7.0).sin() + rr(rng, -0.06, 0.06));
        p.line((0.0, 0.0), (a.cos() * l, a.sin() * l), 1, |_| cs[1]);
        a += 0.14;
    }
    let mut q: f64 = 0.35;
    while q < 1.0 {
        let mut a: f64 = -2.75;
        while a <= -0.4 {
            if h2(a * 40.0, q * 50.0) > 0.25 {
                p.pl(a.cos() * r * q * 0.95, a.sin() * r * q * 0.95, cs[if q > 0.75 { 3 } else { 2 }]);
            }
            a += 0.02;
        }
        q += 0.16;
    }
    p.line((0.0, 2.0), (0.0, -5.0), 3, |k| cs[usize::from(k >= 0.5)]);
}

fn table(p: &mut Pen, w: f64, cs: &[Rgb; 4]) {
    p.line((0.0, 0.0), (0.0, -9.0), 4, |k| cs[usize::from(k >= 0.4)]);
    p.line((3.0, -9.0), (3.0, -15.0), 3, |k| cs[usize::from(k >= 0.4)]);
    for t in 0..2 {
        let (y, q, tf) = (-9.0 - f64::from(t * 7), w - f64::from(t * 7), f64::from(t));
        let mut x = -q;
        while x <= q {
            let b = round((x / q).powi(2) * -2.4);
            let shift = tf * 3.0;
            p.pl(x + shift, y + b, cs[2 + usize::from(h2(x, tf) > 0.5)]);
            p.pl(x + shift, y + b + 1.0, cs[1]);
            if x.abs() < q * 0.7 {
                p.pl(x + shift, y + b + 2.0, cs[0]);
            }
            x += 1.0;
        }
    }
}

/// A five-armed starfish lying on the sand.
pub fn starfish(p: &mut Pen, i: usize) {
    const COLOURS: [u32; 4] = [0xf0704e, 0xe85c8a, 0xf0a040, 0xf0704e];
    let c = hex(COLOURS[i % 4]);
    for a in 0..5 {
        let t = f64::from(a) * 1.2566 - 1.57;
        p.line((0.0, 0.0), (t.cos() * 5.0, t.sin() * 3.4), 2, |_| c);
    }
    p.pl_hex(0.0, 0.0, 0xffe0b0);
}
