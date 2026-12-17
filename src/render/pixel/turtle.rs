//! The turtle visitor, ported from the mockup's `drawTurtle`: a 70 mm sea turtle with a hexagon-plated
//! shell, a head and eye, and flippers that row. It is a sprite in whole art pixels round an anchor
//! cell (the mm position of the visitor), lit by the depth of each cell's row like the plants, and
//! drawn in front of rocks. The mockup's turtle swims left; `left_to_right` mirrors it.

use super::canvas::{line, round_half_up, Canvas};
use super::light::{hex, Rgb};
use super::plants::Env;
use crate::geom::V2;
use std::f64::consts::PI;

/// Shell and skin shades, dark to light.
const TU: [u32; 5] = [0x24402e, 0x3f6a3c, 0x6c9448, 0xa8b860, 0xdcd89a];
/// Eye colour, and the lit cell above it.
const EYE: Rgb = [10.0, 10.0, 16.0];
/// Flipper beat, rad/s.
const ROW: f64 = 2.2;

/// A pen in cell offsets from the anchor, mockup x to the left. Mirrored, it maps offset `d` to cell
/// `anchor - floor(d)`, which is the exact mirror image about the anchor cell.
struct Pen<'a, 'b> {
    c: &'a mut Canvas,
    e: &'a Env<'b>,
    ax: i32,
    ay: i32,
    dir: i32,
}

impl Pen<'_, '_> {
    fn put(&mut self, dx: f64, dy: f64, col: Rgb) {
        let (ox, oy) = (dx.floor().clamp(-1.0e4, 1.0e4) as i32, dy.floor().clamp(-1.0e4, 1.0e4) as i32);
        self.e.pl(self.c, f64::from(self.ax + self.dir * ox), f64::from(self.ay + oy), col);
    }

    /// An ellipse of cells, `f(i, j)` the colour of the cell `i, j` from its centre.
    fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, f: impl Fn(i32, i32) -> Rgb) {
        for j in -ry..=ry {
            for i in -rx..=rx {
                if (f64::from(i) / f64::from(rx)).powi(2) + (f64::from(j) / f64::from(ry)).powi(2) <= 1.02 {
                    self.put(f64::from(cx + i), f64::from(cy + j), f(i, j));
                }
            }
        }
    }

    /// A flipper of `l` steps from (bx, by) along angle `a`, swelling to 6 cells wide, with a light leading
    /// edge and a dark stripe every fourth step; `c` indexes its base shade.
    fn flipper(&mut self, bx: f64, by: f64, l: i32, a: f64, c: usize) {
        for i in 0..l {
            let w = 6.0 * (PI * ((f64::from(i) + 1.5) / (f64::from(l) + 2.0)).powf(0.6)).sin();
            let mut k = -w / 2.0;
            while k < w / 2.0 {
                let col = if k < -w / 2.0 + 1.0 {
                    TU[c + 1]
                } else if (f64::from(i) + round_half_up(k)).rem_euclid(4.0) == 0.0 {
                    TU[c - 1]
                } else {
                    TU[c]
                };
                let (si, co) = (a.sin(), a.cos());
                self.put(bx + co * f64::from(i) - si * k, by + si * f64::from(i) + co * k, hex(col));
                k += 1.0;
            }
        }
    }
}

/// Colour of the shell cell (i, j) from its centre: hexagon plates of 9 x 7 cells with dark seams, the
/// plate's upper left lit and its lower part shaded; below row 5 the rim.
fn shell(i: i32, j: i32) -> Rgb {
    if j > 5 {
        return hex(TU[3]);
    }
    let (mut d1, mut d2) = (99.0f64, 99.0f64);
    let (mut ci, mut cj) = (0.0f64, 0.0f64);
    for b in -2i32..2 {
        for a in -3i32..4 {
            let x = f64::from(a * 9) + if b & 1 != 0 { 4.5 } else { 0.0 };
            let y = f64::from(b * 7 + 3);
            let d = (f64::from(i) - x).hypot((f64::from(j) - y) * 1.15);
            if d < d1 {
                d2 = d1;
                d1 = d;
                ci = x;
                cj = y;
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    if d2 - d1 < 1.3 {
        return hex(TU[0]);
    }
    hex(TU[if f64::from(j) - cj < -1.0 && f64::from(i) - ci < 2.0 {
        3
    } else if f64::from(j) - cj > 2.0 {
        1
    } else {
        2
    }])
}

/// Draws the turtle whose centre is `pos` (mm), `t` seconds into its crossing.
pub(super) fn draw(c: &mut Canvas, e: &Env, pos: V2, t: f64, left_to_right: bool) {
    if !(pos.x.is_finite() && pos.y.is_finite() && t.is_finite()) || !e.sees(pos.x, 60.0) {
        return;
    }
    let ay = round_half_up((pos.y - e.f.oy) / e.f.ky).clamp(-1.0e6, 1.0e6) as i32;
    let mut p = Pen { c, e, ax: e.col_round(pos.x), ay, dir: if left_to_right { -1 } else { 1 } };
    let fl = (t * ROW).sin();
    p.flipper(-8.0, 2.0, 20, 0.95 - fl * 0.6, 1);
    p.flipper(17.0, 3.0, 11, 0.5 + fl * 0.25, 2);
    // Head, eye and neck.
    p.ellipse(-26, -1, 6, 4, |i, j| hex(if j < -2 { TU[4] } else if (i + j * 2).rem_euclid(4) == 0 { TU[1] } else { TU[3] }));
    p.put(-29.0, -2.0, EYE);
    p.put(-29.0, -3.0, hex(TU[4]));
    line(-21.0, 0.0, -16.0, 1.0, 5, |x, y, _| p.put(f64::from(x), f64::from(y), hex(TU[3])));
    // Pale underside, then the plated shell, then the rowing flipper in front of both.
    p.ellipse(0, 2, 18, 6, |_, _| hex(TU[4]));
    p.ellipse(0, -1, 19, 10, shell);
    p.flipper(-11.0, 5.0, 24, 1.25 + fl * 0.65, 2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::VisitorKind;

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;

    fn drawn(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != 0).collect()
    }

    fn lum(p: u32) -> u32 {
        (p >> 16 & 255) + (p >> 8 & 255) + (p & 255)
    }

    #[test]
    fn it_is_about_70_to_85_mm_long_and_has_plates_a_head_and_flippers() {
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 400.0, 300.0);
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), V2::new(200.0, 150.0), 1.0, false);
            let cells = drawn(&c);
            let (x0, x1) = (cells.iter().map(|p| p.0).min().unwrap(), cells.iter().map(|p| p.0).max().unwrap());
            let width = f64::from(x1 - x0 + 1) * rig.frame.kx;
            assert!((60.0..=90.0).contains(&width), "ppm {ppm}: {width} mm wide");
            let colours: std::collections::BTreeSet<u32> = cells.iter().map(|&(x, y)| c.get(x, y)).collect();
            assert!(colours.len() >= 6, "ppm {ppm}: {} colours", colours.len());
            assert!(cells.len() > 600, "{} cells", cells.len());
            // The dark seams of the shell: cells of the darkest shade, lit for their own row.
            let seam = |y: i32| crate::render::pixel::light::pack(rig.light.lit(crate::render::pixel::light::hex(TU[0]), rig.frame.t(rig.frame.row_y(y)), 0.0));
            let seams = cells.iter().filter(|&&(x, y)| c.get(x, y) == seam(y)).count();
            assert!(seams > 40, "ppm {ppm}: {seams} seam cells");
        }
    }

    /// The shell's hexagon plates, from the mockup's own function run in node: 0 seam, 1 shade, 2 plate, 3 lit
    /// edge or rim, '.' outside the shell.
    #[test]
    fn the_shell_is_the_mockups_staggered_plates() {
        const GOLD: [&str; 21] = [
            ".................22222.................",
            "...........22200222222200222...........",
            "........01110000001110000001110........",
            "......330000033330000033330000033......",
            "....3333220333333220333333220333333....",
            "...222222202222222202222222202222222...",
            "..22222222022222222022222222022222222..",
            ".0222222220222222220222222220222222220.",
            ".0222222220222222220222222220222222220.",
            "000011110000011110000011110000011110000",
            "333000000333000000333000000333000000333",
            "333220033333220033333220033333220033333",
            ".2222002222222002222222002222222002222.",
            ".2222002222222002222222002222222002222.",
            "..22200222222200222222200222222200222..",
            "...220022222220022222220022222220022...",
            "....3333333333333333333333333333333....",
            "......333333333333333333333333333......",
            "........33333333333333333333333........",
            "...........33333333333333333...........",
            ".................33333.................",
        ];
        for (r, want) in GOLD.iter().enumerate() {
            let j = r as i32 - 10;
            let got: String = (-19..=19)
                .map(|i| {
                    if (f64::from(i) / 19.0).powi(2) + (f64::from(j) / 10.0).powi(2) > 1.02 {
                        return '.';
                    }
                    let c = shell(i, j);
                    char::from(b'0' + TU.iter().position(|&t| hex(t) == c).unwrap() as u8)
                })
                .collect();
            assert_eq!(got, *want, "row {j}");
        }
    }

    #[test]
    fn it_faces_the_way_it_swims() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        for ltr in [true, false] {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), V2::new(200.0, 150.0), 0.7, ltr);
            let cells = drawn(&c);
            let eye = cells.iter().copied().min_by_key(|&(x, y)| lum(c.get(x, y))).unwrap();
            let mid = (cells.iter().map(|p| p.0).sum::<i32>() as f64 / cells.len() as f64) as i32;
            assert_eq!(eye.0 > mid, ltr, "ltr {ltr}: eye at {} of centre {mid}", eye.0);
        }
    }

    #[test]
    fn right_is_the_exact_mirror_of_left_about_the_anchor_cell() {
        for t in [0.0, 0.9, 2.2, 5.5] {
            let rig = Rig::new(EXT, 400.0, 300.0);
            let (mut a, mut b) = (rig.canvas(), rig.canvas());
            draw(&mut a, &rig.env(), V2::new(200.0, 150.0), t, true);
            draw(&mut b, &rig.env(), V2::new(200.0, 150.0), t, false);
            let ax = rig.env().col_round(200.0);
            let mut n = 0;
            for y in 0..a.h {
                for x in 0..a.w {
                    assert_eq!(a.get(x, y), b.get(2 * ax - x, y), "t {t} cell ({x},{y})");
                    n += usize::from(a.get(x, y) != 0);
                }
            }
            assert!(n > 600);
        }
    }

    #[test]
    fn the_front_flippers_row() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        let shot = |t: f64| {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), V2::new(200.0, 150.0), t, false);
            c
        };
        let (a, b) = (shot(0.0), shot(0.7));
        let differ = (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))).filter(|&(x, y)| a.get(x, y) != b.get(x, y)).count();
        assert!(differ > 40, "only {differ} cells moved");
        // The shell does not: its middle stays.
        assert_eq!(a.get(rig.env().col_round(200.0), a.h / 2 - 3), b.get(rig.env().col_round(200.0), a.h / 2 - 3));
    }

    #[test]
    fn it_is_in_front_of_rocks() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        let mut c = rig.canvas();
        for y in 0..c.h {
            for x in 0..c.w {
                c.put_near(x, y, crate::render::pixel::light::hex(0x334455));
            }
        }
        let before = c.clone();
        draw(&mut c, &rig.env(), V2::new(200.0, 150.0), 1.0, true);
        let n = (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != before.get(x, y)).count();
        assert!(n > 600, "{n} cells drawn over rock");
    }

    #[test]
    fn it_never_leaves_its_extent() {
        let ext = VisitorKind::Turtle.extent();
        let rig = Rig::new(EXT, 400.0, 400.0);
        let pos = V2::new(200.0, 200.0);
        for k in 0..60 {
            for ltr in [true, false] {
                let mut c = rig.canvas();
                draw(&mut c, &rig.env(), pos, f64::from(k) * 0.29, ltr);
                for (x, y) in drawn(&c) {
                    let (dx, dy) = (rig.frame.col_x(x) - pos.x, rig.frame.row_y(y) - pos.y);
                    assert!(dx.abs() <= ext.half_w && dy >= -ext.up && dy <= ext.down, "k {k} ltr {ltr}: ({dx:.1}, {dy:.1}) mm outside {ext:?}");
                }
            }
        }
    }

    #[test]
    fn off_the_canvas_or_not_a_number_draws_nothing_and_does_not_panic() {
        let rig = Rig::new(EXT, 400.0, 300.0);
        for pos in [V2::new(-9000.0, 100.0), V2::new(9000.0, 100.0), V2::new(f64::NAN, 100.0), V2::new(100.0, f64::INFINITY), V2::new(1.0e300, 1.0e300)] {
            let mut c = rig.canvas();
            draw(&mut c, &rig.env(), pos, 1.0, true);
            assert!(drawn(&c).is_empty(), "{pos:?}");
        }
    }
}
