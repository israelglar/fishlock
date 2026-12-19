//! The ruined temple: two fluted columns under a lintel and a pediment, one broken column and a
//! fallen block. Ports the mockup's `column` and `ruins`.

use super::{h2, round, Pen};
use crate::noise::n2;
use crate::render::pixel::ground::MOSS;
use crate::render::pixel::light::hex;

const ST: [u32; 6] = [0x3d4658, 0x5b6678, 0x7f8b98, 0xa7b1b6, 0xced4cf, 0xeef0e2];

/// Mockup x of the centre of the drawn extent (-7..117).
const CENTRE: f64 = 55.0;

fn column(p: &mut Pen, x: f64, by: f64, h: i32, broken: bool) {
    const W: i32 = 10;
    const FLUTES: [usize; 10] = [4, 5, 3, 4, 2, 3, 2, 2, 1, 1];
    for y in 0..h {
        for k in 0..W {
            if broken && y > h - 6 && h2(f64::from(k) / 2.0, f64::from(h)) * 7.0 < f64::from(y - (h - 6)) {
                continue;
            }
            let mut s = FLUTES[k as usize];
            if y % 17 == 0 {
                s = s.saturating_sub(2);
            }
            let mut c = hex(ST[s]);
            if n2((x + f64::from(k)) / 6.0, (by - f64::from(y)) / 8.0, 18) > 0.72 {
                c = hex(MOSS[if s > 3 { 2 } else if s > 1 { 1 } else { 0 }]);
            }
            p.pl(x + f64::from(k), by - f64::from(y), c);
        }
    }
    for k in -2..W + 2 {
        for y in 0..4 {
            let s = if y == 3 { 5 } else if k > W - 2 { 1 } else { 3 };
            p.pl_hex(x + f64::from(k), by - f64::from(y), ST[s]);
            if !broken {
                p.pl_hex(x + f64::from(k), by - f64::from(h + y), ST[s]);
            }
        }
    }
}

/// The open cells between the two columns, in local cells with the module's `off` applied: below the
/// lintel (rows -69 and up) and above the sunk base, between the flanges (-43..=-24).
pub fn doorway() -> Vec<(i32, i32)> {
    (-69..=-2).flat_map(|y| (-43..=-24).map(move |x| (x, y))).collect()
}

pub fn draw(p: &mut Pen) {
    p.off = -CENTRE;
    let (x, by) = (0.0, 0.0);
    column(p, x, by, 66, false);
    column(p, x + 34.0, by, 66, false);
    for k in -7..52 {
        for y in 0..11 {
            if k > 46 && h2(f64::from(y), 4.0) > 0.5 {
                continue;
            }
            let mut s = if y == 10 { 5 } else if y == 7 { 1 } else if y < 2 { 2 } else { 3 };
            if y > 2 && y < 7 && (k + 70) % 9 < 3 {
                s = 1;
            }
            let moss = n2(f64::from(k) / 6.0, f64::from(y) / 4.0, 22) > 0.72;
            let c = if moss { hex(MOSS[if y == 10 { 2 } else { 1 }]) } else { hex(ST[s]) };
            p.pl(x + f64::from(k), by - 70.0 - f64::from(y), c);
        }
    }
    // Pediment.
    for y in 0..15 {
        let yf = f64::from(y);
        let mut k = -4.0 + yf * 1.7;
        while k < 48.0 - yf * 1.7 {
            let s = if y > 13 || k < -2.0 + yf * 1.7 {
                5
            } else if k > 44.0 - yf * 1.7 {
                1
            } else if h2(k / 3.0, yf / 2.0) > 0.8 {
                2
            } else {
                3
            };
            p.pl_hex(x + k, by - 81.0 - yf, ST[s]);
            k += 1.0;
        }
    }
    column(p, x + 74.0, by, 31, true);
    const BLOCK: [usize; 9] = [5, 4, 3, 4, 3, 2, 2, 1, 0];
    for k in 0..26 {
        for y in 0..9 {
            let mut s = BLOCK[y as usize];
            if k % 13 == 0 {
                s = s.saturating_sub(2);
            }
            p.pl_hex(x + 92.0 + f64::from(k), by + 2.0 - 9.0 + f64::from(y) - round(f64::from(k) * 0.06), ST[s]);
        }
    }
}
