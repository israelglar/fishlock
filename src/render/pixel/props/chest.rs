//! The treasure chest: banded wooden body, a heap of gold and a lid propped open behind it.
//! Ports the mockup's `chest`.

use super::{h2, round, Pen};
use crate::render::pixel::light::hex;

const WOOD: [u32; 6] = [0x2a1a18, 0x46291f, 0x633b28, 0x835236, 0xa66f48, 0xc79264];

/// Mockup x of the centre of the drawn extent (spilled coins -9..26 around lid -5..16 and body 0..21).
const CENTRE: f64 = 8.0;

/// The heap and the lid sit this many rows higher than in the mockup: its 26-row chest is shorter
/// than the 45 mm footprint.
const LIFT: f64 = 5.0;

pub fn draw(p: &mut Pen) {
    p.off = -CENTRE;
    let (x, y) = (0.0, 0.0);
    for k in 0..22 {
        for j in 0..11 {
            let mut c = hex(WOOD[if j % 4 == 0 { 2 } else { 4 - usize::from(k > 16) }]);
            if k < 2 || k > 19 || (k > 9 && k < 12) || j == 0 {
                c = hex(if j < 2 { 0xffe08a } else { 0xc9942e });
            }
            p.pl(x + f64::from(k), y - f64::from(j), c);
        }
    }
    for k in 1..21 {
        let kf = f64::from(k);
        let h = LIFT as i32 + 3 + round(2.0 * (kf * 1.1).sin() + h2(kf, 2.0) * 2.0) as i32;
        for j in 0..h {
            let r = h2(kf, f64::from(j));
            let c = if r > 0.6 { 0xfff0a0 } else if r > 0.25 { 0xf2c23a } else { 0xb07a1c };
            p.pl_hex(x + kf, y - 11.0 - f64::from(j), c);
        }
    }
    // Coins spilled in the sand: the mockup chest alone is only 27 px wide, short of its 50 mm footprint.
    for (cx, cy) in [(-9, 0), (-8, -1), (-7, 0), (-6, -1), (22, 0), (23, -1), (24, 0), (25, -1), (26, 0), (21, -1)] {
        let r = h2(f64::from(cx), 5.0);
        p.pl_hex(x + f64::from(cx), y + f64::from(cy), if r > 0.5 { 0xf2c23a } else { 0xfff0a0 });
    }
    for k in 0..22 {
        for j in 0..7 {
            let (sx, kf) = (x + f64::from(k) - 5.0, f64::from(k));
            let yy = y - 19.0 - LIFT - f64::from(j) - round((21.0 - kf) * -0.15);
            if j > 4 && (k < 2 || k > 19) {
                continue;
            }
            if k < 2 || k > 19 || (k > 9 && k < 12) || j == 0 {
                p.pl_hex(sx, yy, 0xd9a63a);
            } else {
                p.pl_hex(sx, yy, WOOD[if j > 4 { 5 } else { 3 }]);
            }
        }
    }
}
