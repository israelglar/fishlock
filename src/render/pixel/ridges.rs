//! Far ridges: hazy silhouettes that fade downwards. Non-deep water gets two layers that
//! run behind the whole tank (a deep zone shows them through its gap on the external
//! screens); deep zones get two more of their own. Shapes are the mockup's first two and
//! last two `ridge(...)` calls; heights count up from the floor, in mockup px (1.5 mm).

use super::frame::{Frame, PX};
use super::light::{mix, mul, Light};
use crate::noise::{bayer, f1, n1};
use crate::terrain::Terrain;

/// A floor this much shallower than the mockup's 315 mm gets proportionally smaller hills.
pub const FULL_DEPTH_MM: f64 = 315.0;
/// Where two non-deep floors meet the base blends over at least this width, mm.
const BLEND_MM: f64 = 120.0;

/// Darkening factor, fade distance (mm) of each layer.
const SPECS: [(f32, f64); 4] = [(0.86, 90.0 * PX), (0.72, 80.0 * PX), (0.78, 150.0 * PX), (0.60, 150.0 * PX)];

/// Height above the floor in mockup px: base offset (mockup floor minus ridge line) + relief.
fn height_px(layer: usize, xp: f64, lane: i32) -> f64 {
    match layer {
        0 => {
            let spike = if n1(xp / 13.0, 62 + lane) > 0.55 { n1(xp / 6.0, 63 + lane) } else { 0.0 };
            36.0 + 55.0 * f1(xp / 70.0, 61 + lane).powf(1.6) + 22.0 * spike
        }
        1 => 14.0 + 64.0 * f1(xp / 48.0, 71 + lane).powi(2) + 10.0 * n1(xp / 7.0, 72 + lane),
        2 => 28.0 + 75.0 * f1(xp / 34.0, 81 + lane).powf(1.5) + 12.0 * n1(xp / 6.0, 82 + lane),
        _ => 11.0 + 70.0 * f1(xp / 22.0, 91 + lane).powf(2.2) + 8.0 * n1(xp / 5.0, 92 + lane),
    }
}

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub struct Ridges {
    surface: f64,
    x_min: f64,
    xo: f64,
    lane: i32,
    /// (x0, x1, floor) of every non-deep zone, left to right.
    flat: Vec<(f64, f64, f64)>,
    /// (x0, x1, floor) of every deep zone.
    deep: Vec<(f64, f64, f64)>,
    /// (centre, half width, floor step) between consecutive non-deep zones.
    steps: Vec<(f64, f64, f64)>,
}

impl Ridges {
    pub fn new(terrain: &Terrain, f: &Frame) -> Ridges {
        let mut flat = Vec::new();
        let mut deep = Vec::new();
        for z in terrain.zones() {
            let e = (z.x0, z.x1, z.floor_y);
            if z.deep { deep.push(e) } else { flat.push(e) }
        }
        let steps = flat
            .windows(2)
            .map(|p| {
                let gap = p[1].0 - p[0].1;
                ((p[0].1 + p[1].0) / 2.0, (gap / 2.0).max(BLEND_MM / 2.0), p[1].2 - p[0].2)
            })
            .collect();
        Ridges { surface: terrain.surface, x_min: terrain.x_min, xo: f.xo, lane: f.lane, flat, deep, steps }
    }

    /// Floor the non-deep layers stand on: the first zone's floor, then each neighbour's
    /// floor blended in with a smoothstep.
    fn base(&self, x: f64) -> Option<f64> {
        let first = self.flat.first()?;
        Some(self.steps.iter().fold(first.2, |b, &(m, hw, d)| b + d * smooth((x - (m - hw)) / (2.0 * hw))))
    }

    /// y (mm) of the top of ridge `layer` (0, 1: non-deep, anywhere; 2, 3: deep, only inside a
    /// deep zone) at `x_mm`. Heights shrink on shallow floors.
    pub fn top(&self, layer: usize, x_mm: f64) -> Option<f64> {
        let floor = if layer < 2 {
            self.base(x_mm)?
        } else {
            self.deep.iter().find(|d| x_mm >= d.0 && x_mm < d.1)?.2
        };
        let scale = ((floor - self.surface) / FULL_DEPTH_MM).clamp(0.0, 1.0);
        let xp = (x_mm - self.x_min) / PX + self.xo;
        Some(floor - scale * height_px(layer.min(3), xp, self.lane) * PX)
    }
}

/// Paints all four layers. `row_water[cy]` is the water colour of row `cy`.
pub fn paint(canvas: &mut super::canvas::Canvas, f: &Frame, light: &Light, ridges: &Ridges, row_water: &[[f32; 3]], dither: bool) {
    let span = f.depth_span;
    for (layer, &(k, fade)) in SPECS.iter().enumerate() {
        for cx in 0..f.w {
            let Some(top) = ridges.top(layer, f.col_x(cx)) else { continue };
            let crest = f.first_row(top);
            let mut cy = crest.max(0);
            while cy < f.h {
                let y = f.row_y(cy);
                let a = 1.0 - ((y - top) / fade).clamp(0.0, 1.0);
                if a <= 0.0 {
                    break;
                }
                if a >= if dither { bayer(cx, cy) } else { 0.5 } * 0.98 {
                    let t = f.t(y);
                    let mut c = mix(mul(row_water[cy as usize], k), light.water(t - 90.0 / span), 0.12);
                    if cy == crest {
                        c = mix(c, light.water(t - 180.0 / span), 0.3);
                    }
                    canvas.put(cx, cy, c);
                }
                cy += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::world::World;

    fn setup(name: &str) -> (Terrain, Frame) {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let t = Terrain::new(&world, 3);
        let s = &world.screens[0];
        let vp = crate::render::Viewport::new(s, s.px.w, s.px.h);
        let f = Frame::new(&t, 3, &vp, 6).unwrap();
        (t, f)
    }

    #[test]
    fn non_deep_ridges_run_across_the_deep_gap_and_deep_ones_stay_inside() {
        let (t, f) = setup("docked");
        let r = Ridges::new(&t, &f);
        let deep = t.zones().iter().find(|z| z.deep).expect("docked has a trench");
        let mid = (deep.x0 + deep.x1) / 2.0;
        assert!(r.top(0, mid).is_some() && r.top(1, mid).is_some());
        assert!(r.top(2, mid).is_some() && r.top(3, mid).is_some());
        assert!(r.top(2, deep.x0 - 10.0).is_none() && r.top(3, deep.x1 + 10.0).is_none());
        // Standing on a floor: tops are above it, and not absurdly far.
        let flat = t.zones().iter().find(|z| !z.deep).unwrap();
        let x = flat.x0 + 20.0;
        let top = r.top(0, x).unwrap();
        assert!(top < flat.floor_y && top > flat.floor_y - 250.0, "top {top} floor {}", flat.floor_y);
    }

    #[test]
    fn shallow_water_shrinks_hills() {
        let (t, f) = setup("mobile");
        let r = Ridges::new(&t, &f);
        let z = &t.zones()[0];
        let x = (z.x0 + z.x1) / 2.0;
        let up = z.floor_y - r.top(0, x).unwrap();
        // The mockup's tallest layer-0 hill is 36 + 55 + 22 px = 175 mm; a 215 mm tank must be well under.
        assert!(up < 0.8 * 113.0 * PX * (z.depth / FULL_DEPTH_MM).min(1.0) * 1.6, "up {up}");
        assert!(up > 0.0);
    }

    #[test]
    fn base_blends_smoothly_between_floors() {
        let (t, f) = setup("docked");
        let r = Ridges::new(&t, &f);
        let mut prev = r.base(t.x_min).unwrap();
        let mut x = t.x_min;
        while x < t.x_max {
            let b = r.base(x).unwrap();
            assert!((b - prev).abs() < 3.0, "base jumps {prev} -> {b} at {x}");
            prev = b;
            x += 1.0;
        }
    }
}
