//! Corals and starfish: branching, brain, tube, fan and table corals in the mockup's six
//! palettes. Sizes come from the scene in mm and become art pixels on the 1.5 mm basis.

use super::{coral_palette, h2, round, Pen};
use crate::render::pixel::frame::PX;
use crate::render::pixel::light::{hex, Rgb};
use crate::rng::Rng;
use crate::sim::{Coral, CoralKind};

pub fn draw(p: &mut Pen, c: &Coral) {
    let cs = coral_palette(c.palette);
    let mut rng = Rng::new(c.seed);
    let px = c.size / PX;
    match c.kind {
        CoralKind::Branch => {
            // Mockup angle -1.4..-1.75 (reef.rs's extent assumes it), width 3-4, depth 3-4.
            let a = rng.range(-1.75, -1.4);
            let (w, d) = (3 + ((c.seed >> 8) % 2) as i32, 3 + ((c.seed >> 16) % 2) as i32);
            branch(p, &mut rng, (0.0, 0.0), a, round(px), w, &cs, d);
        }
        CoralKind::Brain => brain(p, round(px) as i32, &cs),
        CoralKind::Tube => tubes(p, &mut rng, round(c.size / (5.0 * PX)).max(1.0) as i32, &cs),
        CoralKind::Fan => fan(p, &mut rng, round(px), &cs),
        CoralKind::Table => table(p, round(px), &cs),
    }
}

fn rr(rng: &mut Rng, a: f64, b: f64) -> f64 {
    rng.range(a, b)
}

#[allow(clippy::too_many_arguments)]
fn branch(p: &mut Pen, rng: &mut Rng, at: (f64, f64), a: f64, l: f64, w: i32, cs: &[Rgb; 4], d: i32) {
    let end = (at.0 + a.cos() * l, at.1 + a.sin() * l);
    p.line(at, end, w, |k| cs[if k < 0.34 { 2 } else if k > 0.7 { 0 } else { 1 }]);
    if d > 0 {
        let n = 2 + usize::from(rng.f64() > 0.6);
        for i in 0..n {
            let turn = (i as f64 - (n as f64 - 1.0) / 2.0) * rr(rng, 0.55, 0.85) + rr(rng, -0.12, 0.12);
            let len = l * rr(rng, 0.62, 0.85);
            branch(p, rng, end, a + turn, len, (w - 1).max(1), cs, d - 1);
        }
    } else {
        p.pl(end.0, end.1 - 1.0, cs[3]);
    }
}

fn brain(p: &mut Pen, r: i32, cs: &[Rgb; 4]) {
    let rf = f64::from(r);
    for y in -r..=2 {
        for x in -r - 2..=r + 2 {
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
                p.pl(xf, yf, cs[s.clamp(0, 3) as usize]);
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
