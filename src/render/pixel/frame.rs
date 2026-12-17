//! Maps canvas cells to tank mm and mockup units. Every backdrop pattern is computed from the
//! mm centre of its art pixel, so screens whose art pixels differ (1.39..1.48 mm) still draw
//! the same ridge, the same rock cell and the same ripple at the same place. Only the Bayer
//! dither uses canvas coordinates.

use crate::render::Viewport;
use crate::terrain::Terrain;

/// Millimetres per mockup art pixel.
pub use crate::world::ART_MM as PX;

#[derive(Clone, Debug)]
pub struct Frame {
    pub w: i32,
    pub h: i32,
    /// Left / top of the visible area, mm.
    pub ox: f64,
    pub oy: f64,
    /// Millimetres per canvas cell.
    pub kx: f64,
    pub ky: f64,
    pub x_min: f64,
    pub x_max: f64,
    pub surface: f64,
    pub depth_span: f64,
    /// Seed-derived shift of every noise input, mockup units.
    pub xo: f64,
    pub yo: f64,
    pub lane: i32,
}

impl Frame {
    /// Canvas size is `ceil(vp / art)`. A degenerate viewport (no pixels, no area, `art < 1`) gives `None`.
    pub fn new(terrain: &Terrain, scene_seed: u64, vp: &Viewport, art: i32) -> Option<Frame> {
        let good = |v: f64| v.is_finite() && v > 0.0;
        if art < 1 || vp.w < 1 || vp.h < 1 || !good(vp.ppm_x) || !good(vp.ppm_y) {
            return None;
        }
        let (ox, oy) = (vp.screen.visible.x, vp.screen.visible.y);
        if !ox.is_finite() || !oy.is_finite() || !terrain.surface.is_finite() {
            return None;
        }
        let shift = |c: u64| (crate::rng::mix(scene_seed, c) % 10_000) as f64;
        Some(Frame {
            w: (vp.w + art - 1) / art,
            h: (vp.h + art - 1) / art,
            ox,
            oy,
            kx: f64::from(art) / vp.ppm_x,
            ky: f64::from(art) / vp.ppm_y,
            x_min: terrain.x_min,
            x_max: terrain.x_max,
            surface: terrain.surface,
            depth_span: terrain.depth_span.max(1.0),
            xo: shift(0xB4C0_0001),
            yo: shift(0xB4C0_0002),
            lane: (crate::rng::mix(scene_seed, 0xB4C0_0003) % 64) as i32,
        })
    }

    pub fn x_max_mm(&self) -> f64 {
        self.x_max
    }

    /// mm x of the centre of canvas column `cx`.
    pub fn col_x(&self, cx: i32) -> f64 {
        self.ox + (f64::from(cx) + 0.5) * self.kx
    }

    /// mm y of the centre of canvas row `cy`.
    pub fn row_y(&self, cy: i32) -> f64 {
        self.oy + (f64::from(cy) + 0.5) * self.ky
    }

    /// Canvas column (fractional) of mm x.
    pub fn u(&self, x_mm: f64) -> f64 {
        (x_mm - self.ox) / self.kx
    }

    /// Mockup x for noise: from the tank's left edge, plus the seed shift.
    pub fn mx(&self, x_mm: f64) -> f64 {
        (x_mm - self.x_min) / PX + self.xo
    }

    /// Mockup y for noise: from the surface, plus the seed shift.
    pub fn my(&self, y_mm: f64) -> f64 {
        (y_mm - self.surface) / PX + self.yo
    }

    /// Depth 0 at the surface .. 1 at `depth_span`.
    pub fn t(&self, y_mm: f64) -> f64 {
        (y_mm - self.surface) / self.depth_span
    }

    /// First canvas row whose centre is at or below `y_mm`; may be off canvas either way.
    pub fn first_row(&self, y_mm: f64) -> i32 {
        let r = ((y_mm - self.oy) / self.ky - 0.5).ceil();
        r.clamp(-1.0e6, 1.0e6) as i32
    }
}
