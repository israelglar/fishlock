//! The scene's props drawn onto the static backdrop: set pieces (wreck, temple, arch, chest),
//! reef boulders, corals and starfish. Ports the mockup's one-line drawing functions in art
//! pixels around an anchor cell computed from the item's mm position; one mockup pixel is one
//! canvas cell. Every prop is `put_near`, so the whale and far fish pass behind it.
//!
//! Mockup randomness (`R()` / `rr()`) becomes `Rng::new(item.seed)`: an item looks the same on
//! every screen and every rebuild.

pub(in crate::render::pixel) mod arch;
mod boulder;
mod buried;
pub(in crate::render::pixel) mod chest;
mod corals;
pub(in crate::render::pixel) mod temple;
pub(in crate::render::pixel) mod wreck;

use super::canvas::{line, round_half_up as round, Canvas};
use super::frame::{Frame, PX};
use super::light::{hex, Light, Rgb};
use crate::noise::h2;
use crate::rng::{mix, Rng};
use crate::sim::{Bounds, Coral, Piece, PieceKind, Scene};
use crate::terrain::Terrain;

/// Wood tones, dark to light, shared by the wreck and the chest.
const WOOD: [u32; 6] = [0x2a1a18, 0x46291f, 0x633b28, 0x835236, 0xa66f48, 0xc79264];

/// Draws in local art pixels: x grows right, y grows down, (0, 0) is the anchor (the footprint
/// centre on the base row). `off` shifts x so a mockup drawing whose origin is not its centre
/// ends up centred. A flipped pen mirrors every pixel about local x = 0, so one drawing routine
/// serves both ways.
pub(super) struct Pen<'a> {
    canvas: &'a mut Canvas,
    f: &'a Frame,
    light: &'a Light,
    ax: i32,
    ay: i32,
    flip: bool,
    off: f64,
}

impl<'a> Pen<'a> {
    pub fn new(canvas: &'a mut Canvas, f: &'a Frame, light: &'a Light, ax: i32, ay: i32) -> Pen<'a> {
        Pen { canvas, f, light, ax, ay, flip: false, off: 0.0 }
    }

    pub fn flipped(mut self, flip: bool) -> Self {
        self.flip = flip;
        self
    }

    /// Whole-pixel put in local coordinates, lit by the cell's real depth.
    pub fn put_i(&mut self, x: i32, y: i32, c: Rgb) {
        self.put_lit(x, y, c, 0.0);
    }

    /// A sand pixel: the ground's sand is drawn a little clearer than everything else.
    pub fn put_sand(&mut self, x: i32, y: i32, c: u32) {
        self.put_lit(x, y, hex(c), -0.1);
    }

    fn put_lit(&mut self, x: i32, y: i32, c: Rgb, haze: f32) {
        let x = x.clamp(-100_000, 100_000);
        let y = y.clamp(-100_000, 100_000);
        let (cx, cy) = place(self.ax, self.ay, self.flip, (x, y));
        if cx < 0 || cy < 0 || cx >= self.canvas.w || cy >= self.canvas.h {
            return;
        }
        let t = self.f.t(self.f.row_y(cy));
        self.canvas.put_near(cx, cy, self.light.lit(c, t, haze));
    }

    /// The mockup's `pl`: truncation to a pixel (floor, all mockup coordinates being positive).
    pub fn pl(&mut self, x: f64, y: f64, c: Rgb) {
        self.put_i((x + self.off).floor() as i32, y.floor() as i32, c);
    }

    pub fn pl_hex(&mut self, x: f64, y: f64, c: u32) {
        self.pl(x, y, hex(c));
    }

    /// The mockup's `line`: `col(k)` picks the colour across the stroke width.
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64), w: i32, col: impl Fn(f64) -> Rgb) {
        let off = self.off;
        line(a.0 + off, a.1, b.0 + off, b.1, w, |x, y, k| self.put_i(x, y, col(k)));
    }
}

/// Colour palettes of the corals, mockup `CS` order: pink, orange, violet, red, teal, gold.
pub(super) fn coral_palette(i: u8) -> [Rgb; 4] {
    const CS: [[u32; 4]; 6] = [
        [0x9c2f62, 0xd9528a, 0xf58bb0, 0xffd0de],
        [0xa8431f, 0xe0702e, 0xf9a24e, 0xffdf9e],
        [0x4f2f8a, 0x7d4fc0, 0xab82e6, 0xdcc6ff],
        [0x7d1a2e, 0xbf2f3e, 0xe85c54, 0xffb3a0],
        [0x12606a, 0x1f9a96, 0x58cfba, 0xc0f7e2],
        [0x92671c, 0xcf9c2c, 0xf0c850, 0xfff0a8],
    ];
    CS[usize::from(i) % 6].map(hex)
}

/// Does any part of [x0, x1] mm fall on this screen's canvas (with a little margin)?
fn on_screen(f: &Frame, x0: f64, x1: f64) -> bool {
    x1 >= f.ox - 4.0 * PX && x0 <= f.ox + f64::from(f.w) * f.kx + 4.0 * PX
}

/// Rows the mockup sinks things below the first ground row (`g()` adds 2).
const SINK: i32 = 2;
pub(in crate::render::pixel) use boulder::top_run;

/// Paints the pieces, boulders and corals of `scene` that lie on this screen, after the terrain.
pub fn paint(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain, scene: &Scene) {
    for p in &scene.pieces {
        let (x0, x1) = p.span();
        if p.x.is_finite() && on_screen(f, x0, x1) {
            piece(canvas, f, light, terrain, p);
        }
    }
    for rock in [false, true] {
        for b in &scene.boulders {
            if b.x.is_finite() && b.rx.is_finite() && on_screen(f, b.x - b.rx, b.x + b.rx) {
                let (ax, ay) = boulder::anchor(f, terrain, b);
                let ground = |x: i32| f.first_row(terrain.ground(f.col_x(ax + x))) - ay;
                let mut pen = Pen::new(canvas, f, light, ax, ay);
                if rock {
                    boulder::draw(&mut pen, b, &ground);
                } else {
                    boulder::draw_sand(&mut pen, b, &ground);
                }
            }
        }
    }
    // Where corals overlap, the tall stand behind the small.
    let mut corals: Vec<(&Coral, Bounds)> = scene.corals.iter().map(|c| (c, c.bounds())).collect();
    corals.sort_by(|a, b| b.1.up.total_cmp(&a.1.up));
    for (c, b) in corals {
        if c.x.is_finite() && c.base_y.is_finite() && on_screen(f, c.x - b.left, c.x + b.right) {
            let (ax, ay) = (f.u(c.x).floor() as i32, f.first_row(c.base_y));
            let ground = |x: i32| f.first_row(terrain.ground(f.col_x(ax + x))) - ay;
            corals::draw(&mut Pen::new(canvas, f, light, ax, ay), c, &ground);
        }
    }
}

/// The four glint spots of every chest on this screen, in canvas cells, where `chest::draw` puts its gold.
pub(super) fn glint_spots(f: &Frame, terrain: &Terrain, scene: &Scene) -> Vec<[(i32, i32); 4]> {
    let mut out = Vec::new();
    for p in scene.pieces.iter().filter(|p| p.kind == PieceKind::Chest) {
        let (x0, x1) = p.span();
        if p.x.is_finite() && on_screen(f, x0, x1) {
            let (ax, ay) = anchor(f, terrain, p);
            out.push(chest::glint_spots().map(|c| place(ax, ay, p.flip, c)));
        }
    }
    out
}

/// Starfish on the sand, after everything else.
pub fn paint_stars(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain, scene: &Scene, scene_seed: u64) {
    for (x, rows, i) in starfish(scene, terrain, f, scene_seed) {
        let ay = f.first_row(terrain.ground(x)) + rows;
        let mut pen = Pen::new(canvas, f, light, f.u(x).floor() as i32, ay);
        corals::starfish(&mut pen, i);
    }
}

/// The anchor cell of a set piece on this screen: the footprint centre, on the base row.
pub(in crate::render::pixel) fn anchor(f: &Frame, terrain: &Terrain, p: &Piece) -> (i32, i32) {
    (f.u(p.x).round() as i32, f.first_row(terrain.ground(p.x)) + SINK)
}

/// A piece's local cell (x right of the anchor, y down from it) as a canvas cell, as the pen puts it.
pub(in crate::render::pixel) fn place(ax: i32, ay: i32, flip: bool, (x, y): (i32, i32)) -> (i32, i32) {
    (if flip { ax - 1 - x } else { ax + x }, ay + y)
}

/// One set piece, centred on its footprint and standing in the flattened ground.
fn piece(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain, p: &Piece) {
    let (ax, ay) = anchor(f, terrain, p);
    let mut pen = Pen::new(canvas, f, light, ax, ay).flipped(p.flip);
    match p.kind {
        PieceKind::Wreck => wreck::draw(&mut pen),
        PieceKind::Temple => temple::draw(&mut pen),
        PieceKind::Arch => arch::draw(&mut pen, p.seed),
        PieceKind::Chest => chest::draw(&mut pen),
    }
}

/// Starfish: one per about 300 mm of screen, on shown sand, clear of pieces, clusters and
/// anemones, the whole star inside one screen. Never closer than `STAR_GAP_MM` to another, and
/// never a third within `STAR_EVERY_MM`.
const STAR_EVERY_MM: f64 = 300.0;
const STAR_GAP_MM: f64 = 40.0;
const STAR_HALF_MM: f64 = 12.0;
const MAX_STARS: usize = 50;
/// How far below the ground line a star may lie, art rows.
const STAR_ROWS: (i32, i32) = (4, 13);

/// The starfish of this screen: (x, art rows below the ground line, colour index).
fn starfish(scene: &Scene, terrain: &Terrain, f: &Frame, scene_seed: u64) -> Vec<(f64, i32, usize)> {
    let (x0, x1) = (f.ox + STAR_HALF_MM, f.ox + f64::from(f.w) * f.kx - STAR_HALF_MM);
    let mut out: Vec<(f64, i32, usize)> = Vec::new();
    if !(x1 > x0) {
        return out;
    }
    let mut rng = Rng::new(mix(mix(scene_seed, 0x57A2_0001), f.ox.to_bits()));
    let n = (((x1 - x0) / STAR_EVERY_MM).round().max(1.0) as usize).min(MAX_STARS);
    let colour = rng.next_u64() as usize % 4;
    for i in 0..n {
        for _ in 0..40 {
            let x = rng.range(x0, x1);
            let rows = STAR_ROWS.0 + (rng.next_u64() % (STAR_ROWS.1 - STAR_ROWS.0 + 1) as u64) as i32;
            if star_ok(scene, terrain, f, x, rows) && spaced(&out, x) {
                out.push((x, rows, (colour + i) % 4));
                break;
            }
        }
    }
    out
}

/// Would a star at `x` keep its distance from the others and leave no 300 mm with three?
fn spaced(stars: &[(f64, i32, usize)], x: f64) -> bool {
    let mut xs: Vec<f64> = stars.iter().map(|s| s.0).chain([x]).collect();
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.windows(2).all(|p| p[1] - p[0] >= STAR_GAP_MM) && xs.windows(3).all(|p| p[2] - p[0] > STAR_EVERY_MM)
}

fn star_ok(scene: &Scene, terrain: &Terrain, f: &Frame, x: f64, rows: i32) -> bool {
    let (a, b) = (x - STAR_HALF_MM, x + STAR_HALF_MM);
    let clear = |lo: f64, hi: f64| hi < a || lo > b;
    let on = samples(a, b);
    if !on.iter().all(|&s| terrain.shown(s)) || f.first_row(terrain.ground(x)) + rows + 5 >= f.h {
        return false;
    }
    let y = terrain.ground(x) + f64::from(rows) * PX;
    scene.pieces.iter().all(|p| clear(p.span().0 - 4.0, p.span().1 + 4.0))
        && scene.clusters.iter().all(|&(lo, hi)| clear(lo, hi))
        && scene.anemones.iter().all(|&e| clear(e - 14.0, e + 14.0))
        && on.iter().all(|&s| [-4.0, 0.0, 4.0].iter().all(|dy| !terrain.rocky(s, y + dy * PX)))
}

/// Sample points 4 mm apart from `a` to `b`, both ends included.
fn samples(a: f64, b: f64) -> Vec<f64> {
    let mut v = Vec::new();
    let mut x = a;
    while x < b {
        v.push(x);
        x += 4.0;
    }
    v.push(b);
    v
}

#[cfg(test)]
mod tests;
