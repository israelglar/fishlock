//! Static per-screen background at art resolution: the dithered water gradient, light
//! shafts, wavy waterline, far ridges, far kelp and the terrain. Ports the mockup's `build()`.
//! Pattern positions come from mm (see `Frame`); only the Bayer dither uses canvas cells.

use super::canvas::Canvas;
use super::frame::{Frame, PX};
use super::ground;
use super::light::{mix, mul, Light, Rgb};
use super::ridges::{self, Ridges, FULL_DEPTH_MM};
use super::sprites::ART_MM;
use crate::noise::{bayer, hash2, n1};
use crate::render::Viewport;
use crate::rng::{mix as mix_seed, Rng};
use crate::terrain::Terrain;

/// Device pixels per art pixel on this screen (whole number → square, uniform art pixels).
pub fn art_px(vp: &Viewport) -> i32 {
    (ART_MM * vp.ppm_x).round().max(1.0) as i32
}

/// Dither levels of the water gradient.
const LEVELS: usize = 26;
/// Shaft count follows the tank width: one per this many mm (mockup: 15 over 1222 mm).
const SHAFT_EVERY_MM: f64 = 81.5;
/// One far kelp strand per this many mm of tank width (mockup: 34).
const KELP_EVERY_MM: f64 = 36.0;
const MAX_STRANDS: usize = 4000;

/// First canvas row of the solid ground in column `cx`: the row every highlight line and every
/// plant root is counted from. May be off canvas.
pub fn first_solid_row(terrain: &Terrain, vp: &Viewport, art: i32, cx: i32) -> i32 {
    match Frame::new(terrain, 0, vp, art) {
        Some(f) => f.first_row(terrain.ground(f.col_x(cx))),
        None => 0,
    }
}

/// Undithered depth of mm `y`: the same on every screen showing that mm.
pub fn depth_t(terrain: &Terrain, y_mm: f64) -> f64 {
    (y_mm - terrain.surface) / terrain.depth_span.max(1.0)
}

/// Canvas of `ceil(vp.w / art) x ceil(vp.h / art)` cells.
pub fn build(terrain: &Terrain, scene_seed: u64, vp: &Viewport, art: i32, light: &Light) -> Canvas {
    let Some(f) = Frame::new(terrain, scene_seed, vp, art) else {
        return Canvas::new(if art > 0 { (vp.w + art - 1) / art } else { 0 }, if art > 0 { (vp.h + art - 1) / art } else { 0 });
    };
    let mut canvas = Canvas::new(f.w, f.h);
    let row_water: Vec<Rgb> = (0..f.h).map(|cy| light.water(f.t(f.row_y(cy)))).collect();
    water(&mut canvas, &f, light, scene_seed);
    ridges::paint(&mut canvas, &f, light, &Ridges::new(terrain, &f), &row_water);
    kelp(&mut canvas, &f, terrain, scene_seed, &row_water);
    ground::paint(&mut canvas, &f, light, terrain);
    canvas
}

/// One light shaft: x of its left edge at the surface, width at the surface, strength, length; mm.
struct Shaft {
    x0: f64,
    w: f64,
    k: f32,
    len: f64,
}

fn shafts(terrain_w: f64, scene_seed: u64) -> Vec<Shaft> {
    let mut rng = Rng::new(mix_seed(scene_seed, 0x5AF7_0001));
    let n = ((terrain_w / SHAFT_EVERY_MM).round() as usize).clamp(3, 60);
    (0..n)
        .map(|_| Shaft {
            x0: rng.range(-60.0 * PX, terrain_w + 20.0 * PX),
            w: rng.range(6.0 * PX, 30.0 * PX),
            k: rng.range(0.5, 1.0) as f32,
            len: rng.range(150.0 * PX, 330.0 * PX),
        })
        .collect()
}

/// Gradient, shafts and waterline.
fn water(canvas: &mut Canvas, f: &Frame, light: &Light, scene_seed: u64) {
    let levels: Vec<Rgb> = (0..=LEVELS).map(|k| light.water(k as f64 / LEVELS as f64)).collect();
    let tank_w = (f.x_max_mm() - f.x_min).max(0.0);
    let rays = shafts(tank_w, scene_seed);
    let shaft_col = [255.0, 250.0, 225.0].iter().enumerate().map(|(i, v)| v * (1.0 + (f64::from(light.tint[i]) - 1.0) * 0.7) as f32).collect::<Vec<f32>>();
    let shaft_col: Rgb = [shaft_col[0], shaft_col[1], shaft_col[2]];
    let foam = mix(light.top, [255.0, 255.0, 245.0], 0.75);
    let mut accum = vec![0.0f32; f.w as usize];
    for cy in 0..f.h {
        let y = f.row_y(cy);
        let t = f.t(y);
        let ry = y - f.surface;
        // Shafts of this row.
        accum.fill(0.0);
        for r in &rays {
            let w = r.w * (1.0 + ry / (220.0 * PX));
            let lead = r.x0 + ry * 0.42 + f.x_min; // left edge of the shaft in mm
            let (c0, c1) = (f.u(lead) - 1.0, f.u(lead + w) + 1.0);
            let fade = (1.0 - ry / r.len).clamp(0.0, 1.0);
            if fade <= 0.0 || c1 < 0.0 || c0 >= f64::from(f.w) {
                continue;
            }
            for cx in (c0.floor().max(0.0) as i32)..=(c1.ceil().min(f64::from(f.w - 1)) as i32) {
                let sx = f.col_x(cx) - lead;
                if sx > 0.0 && sx < w {
                    let e = (sx.min(w - sx) / (w * 0.3)).min(1.0);
                    accum[cx as usize] += (e * f64::from(r.k) * fade) as f32;
                }
            }
        }
        let ym = ry / PX;
        for cx in 0..f.w {
            let k = ((t * LEVELS as f64 + bayer(cx, cy)).floor().clamp(0.0, LEVELS as f64)) as usize;
            let mut c = levels[k];
            let l = accum[cx as usize];
            if l > 0.0 {
                let q = (f64::from(l.min(1.4)) * 5.0 + bayer(cx + 3, cy + 1)).floor() / 5.0 * f64::from(light.shaft) * 0.24;
                if q > 0.0 {
                    c = mix(c, shaft_col, q);
                }
            }
            if ym < 20.0 {
                let xm = f.mx(f.col_x(cx));
                let s = 8.0 + 3.5 * (xm / 19.0).sin() + 2.5 * (xm / 7.3 + 1.0).sin() + 2.0 * n1(xm / 4.0, 2 + f.lane);
                if ym < s {
                    let k = if ym > s - 1.6 {
                        0.75
                    } else if ym < s - 5.0 && hash2((xm / 5.0) as i32, ym as i32) > 0.55 {
                        0.5
                    } else {
                        0.28
                    };
                    c = mix(c, foam, k * (0.45 + 0.55 * f64::from(light.shaft)));
                }
            }
            canvas.put(cx, cy, c);
        }
    }
}

/// Dark strands standing on the ground, in front of the ridges and behind the terrain.
fn kelp(canvas: &mut Canvas, f: &Frame, terrain: &Terrain, scene_seed: u64, row_water: &[Rgb]) {
    let tank_w = f.x_max_mm() - f.x_min;
    if !(tank_w > 0.0) {
        return;
    }
    let mut rng = Rng::new(mix_seed(scene_seed, 0x4B31_0001));
    let n = ((tank_w / KELP_EVERY_MM).round() as usize).min(MAX_STRANDS);
    for i in 0..n {
        let x0 = f.x_min + rng.range(0.0, tank_w);
        let h_px = rng.range(40.0, 105.0);
        let Some(zone) = terrain.zone_at(x0) else { continue };
        let h = h_px * PX * ((zone.depth / FULL_DEPTH_MM).clamp(0.0, 1.0));
        let root = terrain.ground(x0) + 2.0;
        for cy in f.first_row(root - h).max(0)..=f.first_row(root).min(f.h - 1) {
            let j_mm = root - f.row_y(cy);
            if j_mm < 0.0 || j_mm >= h {
                continue;
            }
            let j = j_mm / PX;
            let sway = ((j / 17.0 + i as f64).sin() * 4.0 * (j_mm / h)) * PX;
            let u = f.u(x0 + sway);
            let (c1, c0) = (u.round() as i32, u.round() as i32 - 1);
            let col = mul(row_water[cy as usize], 0.74);
            canvas.put(c0, cy, col);
            canvas.put(c1, cy, col);
            if (j.floor() as i32).rem_euclid(6) < 3 {
                let left = (j.floor() as i32).rem_euclid(12) < 6;
                let (a, b) = if left { (c0 - 2, c0 - 1) } else { (c1 + 2, c1 + 1) };
                canvas.put(a, cy, col);
                canvas.put(b, cy, col);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::geom::{RectMm, RectPx};
    use crate::layout::Source;
    use crate::world::{Screen, World};

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    /// A tank of one screen showing `visible` mm.
    fn one_screen(visible: RectMm, px_w: i32, px_h: i32) -> (World, Screen) {
        let s = Screen { px: RectPx::new(0, 0, px_w, px_h), visible, outer: visible.grow(8.0, 8.0, 8.0, 8.0), mirror: false };
        let w = World { screens: vec![s.clone()], surface: -8.0, x_min: visible.x - 8.0, x_max: visible.right() + 8.0, source: Source::Auto };
        (w, s)
    }

    #[test]
    fn terrain_cells_are_near_and_water_cells_are_not() {
        for name in ["docked", "row3", "mobile"] {
            let world = world_of(name);
            let terrain = Terrain::new(&world, 3);
            let light = Light::at(12.0);
            for s in &world.screens {
                let vp = Viewport::new(s, s.px.w, s.px.h);
                let art = art_px(&vp);
                let c = build(&terrain, 3, &vp, art, &light);
                let f = Frame::new(&terrain, 3, &vp, art).unwrap();
                assert_eq!((c.w, c.h), ((vp.w + art - 1) / art, (vp.h + art - 1) / art));
                for cy in 0..c.h {
                    for cx in 0..c.w {
                        let solid = terrain.solid(f.col_x(cx), f.row_y(cy));
                        assert_eq!(c.is_near(cx, cy), solid, "{name} cell ({cx},{cy})");
                    }
                }
                // No water below the sand: from a column's ground row down, every cell is solid.
                for cx in 0..c.w {
                    let from = first_solid_row(&terrain, &vp, art, cx).max(0);
                    assert!((from..c.h).all(|cy| c.is_near(cx, cy)), "{name}: water below the ground in column {cx}");
                }
            }
        }
    }

    #[test]
    fn wall_feet_have_no_water_between_rock_and_sand() {
        let mut feet = 0;
        for name in ["docked", "tiny", "mobile"] {
            let world = world_of(name);
            for seed in [1u64, 2, 3, 7] {
                let terrain = Terrain::new(&world, seed);
                for s in &world.screens {
                    let vp = Viewport::new(s, s.px.w, s.px.h);
                    let art = art_px(&vp);
                    let c = build(&terrain, seed, &vp, art, &Light::at(12.0));
                    let f = Frame::new(&terrain, seed, &vp, art).unwrap();
                    for cx in 0..c.w {
                        let x = f.col_x(cx);
                        // Only where the wall is at its foot: at or below its cliff line. Overhangs higher up are fine.
                        let foot_y = terrain
                            .cliffs()
                            .iter()
                            .filter(|k| (x - k.x) * k.low_side >= 0.0 && terrain.wall(x, k.bottom_y + 0.5).is_some())
                            .map(|k| k.bottom_y)
                            .fold(f64::INFINITY, f64::min);
                        if !foot_y.is_finite() {
                            continue;
                        }
                        let ground_row = first_solid_row(&terrain, &vp, art, cx);
                        for cy in f.first_row(foot_y).max(0)..ground_row.min(c.h) {
                            feet += 1;
                            assert!(c.is_near(cx, cy), "{name} seed {seed}: water cell ({cx},{cy}) between the wall foot and the sand");
                        }
                    }
                }
            }
        }
        assert!(feet > 100, "{feet}");
    }

    #[test]
    fn empty_terrain_and_a_one_pixel_viewport_do_not_panic() {
        let empty = World { screens: vec![], surface: 0.0, x_min: 0.0, x_max: 0.0, source: Source::Auto };
        let t = Terrain::new(&empty, 1);
        let (_, s) = one_screen(RectMm { x: 0.0, y: 0.0, w: 300.0, h: 200.0 }, 100, 60);
        let vp = Viewport::new(&s, 100, 60);
        let c = build(&t, 1, &vp, art_px(&vp), &Light::at(12.0));
        assert!(c.w > 0);
        let world = world_of("docked");
        let t = Terrain::new(&world, 2);
        for s in &world.screens {
            let vp = Viewport::new(s, 1, 1);
            let c = build(&t, 2, &vp, art_px(&vp), &Light::at(3.0));
            assert_eq!((c.w, c.h), (1, 1));
        }
        // Zero-sized and nonsense viewports give an empty canvas.
        let vp0 = Viewport::new(&world.screens[0], 0, 0);
        assert_eq!(build(&t, 2, &vp0, 1, &Light::at(3.0)).w, 0);
        let _ = build(&t, 2, &vp, 0, &Light::at(3.0));
    }

    /// The same visible rect through two viewports with different art pixels.
    #[test]
    fn two_screens_showing_the_same_mm_agree_on_ridges_ground_and_depth() {
        let vis = RectMm { x: 40.0, y: 0.0, w: 600.0, h: 336.0 };
        let (world, sa) = one_screen(vis, 2560, 1440); // art 6
        let (_, sb) = one_screen(vis, 4380, 2453); // art 11
        let terrain = Terrain::new(&world, 9);
        let light = Light::at(12.0);
        let (va, vb) = (Viewport::new(&sa, sa.px.w, sa.px.h), Viewport::new(&sb, sb.px.w, sb.px.h));
        let (aa, ab) = (art_px(&va), art_px(&vb));
        assert_eq!((aa, ab), (6, 11));
        let (fa, fb) = (Frame::new(&terrain, 9, &va, aa).unwrap(), Frame::new(&terrain, 9, &vb, ab).unwrap());
        let (ca, cb) = (build(&terrain, 9, &va, aa, &light), build(&terrain, 9, &vb, ab, &light));
        let tol = fa.ky.max(fb.ky);
        let ridges = Ridges::new(&terrain, &fa);
        let mut x = 60.0;
        while x < 620.0 {
            // Ground line: first near row of the column holding x, as mm.
            let ground_mm = |c: &Canvas, f: &Frame| {
                let cx = f.u(x).floor() as i32;
                let row = (0..c.h).find(|&cy| c.is_near(cx, cy)).expect("ground on screen");
                f.oy + (f64::from(row) + 0.5) * f.ky
            };
            let (ga, gb) = (ground_mm(&ca, &fa), ground_mm(&cb, &fb));
            assert!((ga - gb).abs() <= tol + 0.5, "ground at {x}: {ga} vs {gb} (tol {tol})");
            // Ridge crest rows, converted back to mm, sit within one cell of the same top.
            for layer in 0..2 {
                let top = ridges.top(layer, x).unwrap();
                for f in [&fa, &fb] {
                    let y = f.row_y(f.first_row(top));
                    assert!(y >= top && y - top < f.ky + 1e-9, "crest row of layer {layer} at {x}");
                }
            }
            x += 7.3;
        }
        // Undithered water: same mm, same depth, same colour.
        for y in [10.0, 90.0, 180.0, 300.0] {
            assert_eq!(depth_t(&terrain, y), (fa.t(y)), "depth at {y}");
            assert_eq!(light.water(fa.t(y)), light.water(fb.t(y)));
        }
    }

    #[test]
    fn rock_cells_are_stable_and_sized_in_mm() {
        // Mortar is a minority, cells are 16.5 x 12 mm: a strip of 100 cells has about 100/16.5*... edges.
        let (mut mortar, mut n) = (0, 0);
        for i in 0..200 {
            for j in 0..100 {
                let v = ground::rock_c(i as f64 * 0.7, j as f64 * 0.7, 0, 0.5);
                assert!(v <= 5);
                mortar += usize::from(v == 0);
                n += 1;
            }
        }
        assert!(mortar * 100 / n > 3 && mortar * 100 / n < 30, "mortar share {}%", mortar * 100 / n);
        assert_eq!(ground::rock_c(33.3, 12.1, 4, 0.2), ground::rock_c(33.3, 12.1, 4, 0.2));
    }

    #[test]
    fn same_inputs_same_canvas_and_light_changes_colours() {
        let world = world_of("tiny");
        let t = Terrain::new(&world, 5);
        let s = &world.screens[0];
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let a = build(&t, 5, &vp, art_px(&vp), &Light::at(12.0));
        let b = build(&t, 5, &vp, art_px(&vp), &Light::at(12.0));
        let n = build(&t, 5, &vp, art_px(&vp), &Light::at(23.0));
        assert_eq!(a.diff(&b), vec![]);
        assert!(!a.diff(&n).is_empty());
    }
}
