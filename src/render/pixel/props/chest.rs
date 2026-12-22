//! The treasure chest: banded wooden body, a heap of gold and a lid propped open behind it.
//! Ports the mockup's `chest`.

use super::{h2, round, Pen, WOOD};
use crate::render::pixel::light::hex;

/// Mockup x of the centre of the drawn extent (lid -5..16, body 0..21).
const CENTRE: f64 = 8.0;

/// The body's columns in local cells, and the lid's first column: it sticks out past the body there.
pub const BODY: std::ops::Range<i32> = -(CENTRE as i32)..22 - CENTRE as i32;
pub const LID_END: i32 = -5 - CENTRE as i32;

/// Rows of gold in column `k` of the heap (the mockup's `h`).
fn heap(k: i32) -> i32 {
    let kf = f64::from(k);
    3 + round(2.0 * (kf * 1.1).sin() + h2(kf, 2.0) * 2.0) as i32
}

/// Where the glint shows, in turn: the top gold cell of four columns of the heap, in the pen's local
/// cells (x right of the anchor, y down from it).
pub fn glint_spots() -> [(i32, i32); 4] {
    [5, 12, 17, 8].map(|k| (k - CENTRE as i32, -10 - heap(k)))
}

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
        for j in 0..heap(k) {
            let r = h2(kf, f64::from(j));
            let c = if r > 0.6 { 0xfff0a0 } else if r > 0.25 { 0xf2c23a } else { 0xb07a1c };
            p.pl_hex(x + kf, y - 11.0 - f64::from(j), c);
        }
    }
    lid(0, &mut |x, y, c| p.put_i(x, y, hex(c)));
}

/// The chest's mouth under the lid raised by `open` rows, in local cells: what shows between the gold and the lid.
pub fn mouth(open: i32) -> Vec<(i32, i32)> {
    // The lowest lid cell over each column of the heap.
    let mut under = [i32::MIN; 22];
    lid(open, &mut |x, y, _| {
        if let Some(u) = usize::try_from(x + CENTRE as i32).ok().and_then(|k| under.get_mut(k)) {
            *u = (*u).max(y);
        }
    });
    let columns = (1..21).zip(under.into_iter().skip(1)).filter(|c| c.1 > i32::MIN);
    columns.flat_map(|(k, u)| (u + 1..=-11 - heap(k)).map(move |y| (k - CENTRE as i32, y))).collect()
}

/// The lid's local cells (the module's `off` applied) with their colours, raised by `open` rows.
pub fn lid(open: i32, put: &mut dyn FnMut(i32, i32, u32)) {
    for k in 0..22 {
        for j in 0..7 {
            let (sx, kf) = (f64::from(k) - 5.0, f64::from(k));
            let yy = -19.0 - f64::from(j) - round((21.0 - kf) * -0.15);
            if j > 4 && (k < 2 || k > 19) {
                continue;
            }
            let c = if k < 2 || k > 19 || (k > 9 && k < 12) || j == 0 {
                0xd9a63a
            } else {
                WOOD[if j > 4 { 5 } else { 3 }]
            };
            put((sx - CENTRE).floor() as i32, yy.floor() as i32 - open, c);
        }
    }
}
