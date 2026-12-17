//! The scene's props drawn onto the static backdrop: set pieces (wreck, temple, arch, chest),
//! reef boulders, corals and starfish. Ports the mockup's one-line drawing functions in art
//! pixels around an anchor cell computed from the item's mm position; one mockup pixel is one
//! canvas cell. Every prop is `put_near`, so fish and bubbles pass behind it.
//!
//! Mockup randomness (`R()` / `rr()`) becomes `Rng::new(item.seed)`: an item looks the same on
//! every screen and every rebuild.

mod arch;
mod boulder;
mod buried;
mod chest;
mod corals;
mod temple;
mod wreck;

use super::canvas::{line, Canvas};
use super::frame::{Frame, PX};
use super::light::{hex, Light, Rgb};
use crate::noise::hash2;
use crate::rng::{mix, Rng};
use crate::sim::{Piece, PieceKind, Scene};
use crate::terrain::Terrain;

/// Mockup `h2` with JS `|0` truncation of its arguments.
pub(super) fn h2(x: f64, y: f64) -> f64 {
    hash2(x as i32, y as i32)
}

/// JS `Math.round`: halves go up.
pub(super) fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}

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
        let cx = if self.flip { self.ax - 1 - x } else { self.ax + x };
        let cy = self.ay + y;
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

/// Paints the pieces, boulders and corals of `scene` that lie on this screen, after the terrain.
pub fn paint(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain, scene: &Scene) {
    for p in &scene.pieces {
        let (w, _) = p.kind.footprint();
        if p.x.is_finite() && on_screen(f, p.x - w / 2.0, p.x + w / 2.0) {
            piece(canvas, f, light, terrain, p);
        }
    }
    for b in &scene.boulders {
        if b.x.is_finite() && b.rx.is_finite() && on_screen(f, b.x - b.rx, b.x + b.rx) {
            let by = f.first_row(b.base_y(terrain));
            let mut pen = Pen::new(canvas, f, light, f.u(b.x).floor() as i32, by);
            boulder::draw(&mut pen, b);
        }
    }
    for c in &scene.corals {
        let (hw, _) = c.extent();
        if c.x.is_finite() && c.base_y.is_finite() && on_screen(f, c.x - hw, c.x + hw) {
            let mut pen = Pen::new(canvas, f, light, f.u(c.x).floor() as i32, f.first_row(c.base_y));
            corals::draw(&mut pen, c);
        }
    }
}

/// Starfish on the sand, after everything else.
pub fn paint_stars(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain, scene: &Scene, scene_seed: u64) {
    for (x, rows, i) in starfish(scene, terrain, f, scene_seed) {
        let ay = f.first_row(terrain.ground(x)) + rows;
        let mut pen = Pen::new(canvas, f, light, f.u(x).floor() as i32, ay);
        corals::starfish(&mut pen, i);
    }
}

/// One set piece, centred on its footprint and standing in the flattened ground.
fn piece(canvas: &mut Canvas, f: &Frame, light: &Light, terrain: &Terrain, p: &Piece) {
    let ground = f.first_row(terrain.ground(p.x));
    let ax = f.u(p.x).round() as i32;
    let mut pen = Pen::new(canvas, f, light, ax, ground + SINK).flipped(p.flip);
    match p.kind {
        PieceKind::Wreck => wreck::draw(&mut pen),
        PieceKind::Temple => temple::draw(&mut pen),
        PieceKind::Arch => arch::draw(&mut pen, p.seed),
        PieceKind::Chest => chest::draw(&mut pen),
    }
}

/// Starfish: one per about 300 mm of tank, on shown sand, clear of pieces, boulders and anemones,
/// the whole star inside one screen. (x, art rows below the ground line, colour index.)
const STAR_EVERY_MM: f64 = 300.0;
const STAR_HALF_MM: f64 = 12.0;
const MAX_STARS: usize = 200;

fn starfish(scene: &Scene, terrain: &Terrain, f: &Frame, scene_seed: u64) -> Vec<(f64, i32, usize)> {
    let width = terrain.x_max - terrain.x_min;
    if !(width > 0.0) {
        return Vec::new();
    }
    let mut rng = Rng::new(mix(scene_seed, 0x57A2_0001));
    let n = ((width / STAR_EVERY_MM).round() as usize).min(MAX_STARS);
    let mut out = Vec::new();
    for i in 0..n {
        for _ in 0..40 {
            let x = rng.range(terrain.x_min, terrain.x_max);
            let rows = 3 + (rng.next_u64() % 6) as i32;
            if star_ok(scene, terrain, x) && x - STAR_HALF_MM >= f.ox && x + STAR_HALF_MM <= f.ox + f64::from(f.w) * f.kx {
                out.push((x, rows, i % 4));
                break;
            }
        }
    }
    out
}

fn star_ok(scene: &Scene, terrain: &Terrain, x: f64) -> bool {
    let (a, b) = (x - STAR_HALF_MM, x + STAR_HALF_MM);
    let clear = |lo: f64, hi: f64| hi < a || lo > b;
    if !samples(a, b).iter().all(|&s| terrain.shown(s)) {
        return false;
    }
    let y = terrain.ground_range(a, b).map_or(f64::INFINITY, |(_, low)| low) + 8.0 * PX;
    scene.pieces.iter().all(|p| clear(p.x - p.kind.footprint().0 / 2.0 - 4.0, p.x + p.kind.footprint().0 / 2.0 + 4.0))
        && scene.clusters.iter().all(|&(lo, hi)| clear(lo, hi))
        && scene.anemones.iter().all(|&e| clear(e - 14.0, e + 14.0))
        && samples(a, b).iter().all(|&s| !terrain.rocky(s, y))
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
