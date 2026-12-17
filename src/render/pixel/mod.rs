pub mod backdrop;
pub mod canvas;
pub mod frame;
pub mod ground;
pub mod light;
pub mod props;
pub mod ridges;
pub mod sprites;

use self::backdrop::{art_px, build, first_solid_row};
use self::canvas::Canvas;
use self::light::{hex, Light};
use self::sprites::SPRITES;
use crate::geom::{RectPx, V2};
use crate::render::damage::FULL_FRAME_RATIO;
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::State;
use crate::world::World;

pub const PLANT_A: u32 = 0x2f9e44;
pub const PLANT_B: u32 = 0x268a3a;
pub const PLANT_LEAF: u32 = 0x5cc46a;
pub const BUBBLE: u32 = 0x9fd8f0;
pub const BUBBLE_HI: u32 = 0xffffff;

#[derive(Default)]
pub struct PixelRenderer {
    vp: Option<Viewport>,
    art: i32,
    backdrop: Option<Canvas>,
    /// Frame being composed, and the one on screen; swapped after every draw.
    cur: Option<Canvas>,
    prev: Option<Canvas>,
    /// (segment, scene_seed) the backdrop was built for.
    last_scene: Option<(u64, u64)>,
    /// Hour the current `light` was made for, and the light itself.
    hour: Option<f64>,
    light: Option<Light>,
    full: bool,
}

impl PixelRenderer {
    /// Canvas cell of device coordinate `v`.
    fn cell(v: f64, art: i32) -> i32 {
        (v / f64::from(art)).floor().clamp(-1.0e6, 1.0e6) as i32
    }

    fn plants(&self, c: &mut Canvas, state: &State, vp: &Viewport, light: &Light, frame: &frame::Frame) {
        let art = self.art;
        for p in &state.plants {
            let n = ((p.height * vp.ppm_y) / f64::from(art)).round().max(1.0).min(2000.0) as i32;
            let sway = state.plant_sway(p);
            let (bx, _) = vp.to_px(V2::new(p.x, p.base_y));
            let root = Self::cell(bx, art);
            // The stem starts on the column's first solid row, so it is planted in the sand.
            let base = first_solid_row(&state.terrain, vp, art, root);
            for i in 0..n {
                let fr = f64::from(i) / f64::from(n);
                let x = Self::cell(bx + sway * p.height * fr * fr * vp.ppm_x, art);
                let y = base - i;
                let col = if (i / 3) % 2 == 0 { PLANT_A } else { PLANT_B };
                let t = frame.t(frame.row_y(y));
                // Only the root cell overwrites the sand; the rest stays behind the terrain.
                let put = |c: &mut Canvas, x: i32, col: u32| {
                    let rgb = light.lit(hex(col), t, 0.0);
                    if i == 0 { c.put(x, y, rgb) } else { c.put_far(x, y, rgb) }
                };
                put(c, x, col);
                if i % 4 == 2 && i < n - 1 {
                    let side = if (i / 4) % 2 == 0 { -1 } else { 1 };
                    put(c, x + side, PLANT_LEAF);
                }
            }
        }
    }

    fn fish(&self, c: &mut Canvas, state: &State, vp: &Viewport, light: &Light, frame: &frame::Frame) {
        let art = self.art;
        for (i, f) in state.fish.iter().enumerate() {
            let sp = &SPRITES[(f.species as usize).min(SPRITES.len() - 1)];
            let (x, y) = vp.to_px(f.pos);
            let (w, h) = (sp.w as i32, sp.h as i32);
            let (x0, y0) = (Self::cell(x - f64::from(w * art) / 2.0, art), Self::cell(y - f64::from(h * art) / 2.0, art));
            let frame_no = ((state.local_step / 6 + i as u64) % 2) as usize;
            let mirror = f.vel.x < 0.0;
            for sy in 0..sp.h {
                for sx in 0..sp.w {
                    let src_x = if mirror { sp.w - 1 - sx } else { sx };
                    if let Some(col) = sp.pixel(src_x, sy, frame_no) {
                        let (cx, cy) = (x0 + sx as i32, y0 + sy as i32);
                        c.put_far(cx, cy, light.lit(hex(col), frame.t(frame.row_y(cy)), 0.0));
                    }
                }
            }
        }
    }

    fn bubbles(&self, c: &mut Canvas, state: &State, vp: &Viewport, light: &Light, frame: &frame::Frame) {
        let art = self.art;
        for b in &state.bubbles {
            let (x, y) = vp.to_px(b.pos);
            let big = b.r >= 1.8;
            let n = if big { 2 } else { 1 };
            let half = f64::from(n * art) / 2.0;
            let (x0, y0) = (Self::cell(x - half, art), Self::cell(y - half, art));
            for dy in 0..n {
                for dx in 0..n {
                    let (cx, cy) = (x0 + dx, y0 + dy);
                    let col = if big && dx == 0 && dy == 0 { BUBBLE_HI } else { BUBBLE };
                    c.put_far(cx, cy, light.lit(hex(col), frame.t(frame.row_y(cy)), 0.0));
                }
            }
        }
    }
}

impl Renderer for PixelRenderer {
    fn prepare(&mut self, _world: &World, vp: &Viewport) {
        self.art = art_px(vp);
        self.vp = Some(vp.clone());
        // The terrain lives in the State, which `prepare` does not see: `draw` builds the backdrop.
        self.backdrop = None;
        self.cur = None;
        self.prev = None;
        self.last_scene = None;
        self.hour = None;
        self.light = None;
        self.full = true;
    }

    fn invalidate(&mut self) {
        self.full = true;
    }

    fn draw(&mut self, state: &State, hour: f64, fb: &mut Framebuffer) -> Vec<RectPx> {
        // Borrow-free: take the viewport and light out of `self` for this frame and put them back.
        let Some(vp) = self.vp.take() else { return Vec::new() };
        let out = self.draw_frame(&vp, state, hour, fb);
        self.vp = Some(vp);
        out
    }
}

impl PixelRenderer {
    fn draw_frame(&mut self, vp: &Viewport, state: &State, hour: f64, fb: &mut Framebuffer) -> Vec<RectPx> {
        // Light: only a different Light rebuilds, so a steady day or night never does.
        let mut rebuild = self.backdrop.is_none() || self.last_scene != Some((state.segment, state.scene_seed));
        if self.hour.map(f64::to_bits) != Some(hour.to_bits()) || self.light.is_none() {
            let l = Light::at(hour);
            if self.light.as_ref() != Some(&l) {
                self.light = Some(l);
                rebuild = true;
            }
            self.hour = Some(hour);
        }
        let Some(light) = self.light.take() else { return Vec::new() };
        let out = self.compose(vp, &light, rebuild, state, fb);
        self.light = Some(light);
        out
    }

    fn compose(&mut self, vp: &Viewport, light: &Light, rebuild: bool, state: &State, fb: &mut Framebuffer) -> Vec<RectPx> {
        let art = self.art.max(1);
        if rebuild {
            self.backdrop = Some(build(&state.terrain, &state.scene, state.scene_seed, vp, art, light));
            self.last_scene = Some((state.segment, state.scene_seed));
        }
        let Some(backdrop) = self.backdrop.as_ref() else { return Vec::new() };
        let mut cur = self.cur.take().unwrap_or_else(|| Canvas::new(0, 0));
        cur.copy_from(backdrop);
        // Cell -> depth for the dynamic things: same mapping as the backdrop.
        if let Some(frame) = frame::Frame::new(&state.terrain, state.scene_seed, vp, art) {
            self.plants(&mut cur, state, vp, light, &frame);
            self.fish(&mut cur, state, vp, light, &frame);
            self.bubbles(&mut cur, state, vp, light, &frame);
        }
        let bounds = fb.bounds();
        let mut out = Vec::new();
        let mut upscale_all = true;
        if let (false, false, Some(prev)) = (self.full, rebuild, self.prev.as_ref()) {
            upscale_all = false;
            let rects = cur.diff(prev);
            let area: i64 = rects.iter().map(|r| r.area() * i64::from(art) * i64::from(art)).sum();
            if area as f64 > FULL_FRAME_RATIO * bounds.area() as f64 {
                upscale_all = true;
            } else {
                for r in rects {
                    cur.upscale(r, art, fb);
                    let dev = RectPx::new(r.x * art, r.y * art, r.w * art, r.h * art);
                    out.extend(dev.intersect(&bounds));
                }
            }
        }
        if upscale_all {
            cur.upscale(RectPx::new(0, 0, cur.w, cur.h), art, fb);
            out = vec![bounds];
        }
        self.cur = self.prev.take();
        self.prev = Some(cur);
        self.full = false;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{Fish, Sim, SEGMENT_STEPS};

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    fn vp_of(world: &World, i: usize) -> Viewport {
        let s = &world.screens[i];
        Viewport::new(s, s.px.w, s.px.h)
    }

    fn fresh(world: &World, vp: &Viewport, state: &State, hour: f64) -> Framebuffer {
        let mut r = PixelRenderer::default();
        r.prepare(world, vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        r.draw(state, hour, &mut fb);
        fb
    }

    #[test]
    fn incremental_frames_equal_full_redraws() {
        let world = world_of("tiny");
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = Sim::new(world.clone(), 3, 0);
            for step in 0..240u64 {
                sim.advance_to(step);
                inc.draw(&sim.state, 12.0, &mut fb);
                if step % 20 == 0 {
                    assert!(fb == fresh(&world, &vp, &sim.state, 12.0), "screen {i} step {step}: incremental != full");
                }
            }
        }
    }

    #[test]
    fn first_draw_is_full_then_partial_and_invalidate_is_full() {
        let world = world_of("tiny");
        let vp = vp_of(&world, 0);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut sim = Sim::new(world.clone(), 3, 0);
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb), vec![fb.bounds()]);
        sim.advance_to(1);
        let d = r.draw(&sim.state, 12.0, &mut fb);
        assert!(d.iter().all(|x| x.intersect(&fb.bounds()) == Some(*x)));
        r.invalidate();
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb), vec![fb.bounds()]);
    }

    #[test]
    fn unchanged_state_gives_empty_damage_and_invalidate_gives_full() {
        let world = world_of("tiny");
        let vp = vp_of(&world, 0);
        let sim = Sim::new(world.clone(), 3, 0);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb), vec![fb.bounds()]);
        assert!(r.draw(&sim.state, 12.0, &mut fb).is_empty(), "same state twice");
        r.invalidate();
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb), vec![fb.bounds()]);
        assert!(r.draw(&sim.state, 12.0, &mut fb).is_empty());
    }

    #[test]
    fn steady_light_never_rebuilds_but_a_moving_one_does() {
        let world = world_of("tiny");
        let vp = vp_of(&world, 0);
        let sim = Sim::new(world.clone(), 3, 0);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        r.draw(&sim.state, 12.0, &mut fb);
        assert!(r.draw(&sim.state, 12.05, &mut fb).is_empty(), "noon to 12:03 is the same light");
        assert!(r.draw(&sim.state, 14.0, &mut fb).is_empty());
        let mut n = PixelRenderer::default();
        n.prepare(&world, &vp);
        n.draw(&sim.state, 23.0, &mut fb);
        assert!(n.draw(&sim.state, 2.0, &mut fb).is_empty(), "steady night");
        let mut d = PixelRenderer::default();
        d.prepare(&world, &vp);
        d.draw(&sim.state, 17.0, &mut fb);
        assert_eq!(d.draw(&sim.state, 17.05, &mut fb), vec![fb.bounds()], "dusk moves every step");
    }

    #[test]
    fn light_step_in_an_incremental_run_equals_a_fresh_renderer() {
        let world = world_of("tiny");
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = Sim::new(world.clone(), 3, 0);
            for step in 0..120u64 {
                sim.advance_to(step);
                let hour = if step < 60 { 17.0 } else { 17.05 };
                inc.draw(&sim.state, hour, &mut fb);
                if step == 59 || step == 60 || step == 119 {
                    assert!(fb == fresh(&world, &vp, &sim.state, hour), "screen {i} step {step}");
                }
            }
        }
    }

    #[test]
    fn segment_change_forces_full_frame() {
        let world = world_of("tiny");
        let vp = vp_of(&world, 0);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut sim = Sim::new(world.clone(), 3, 0);
        r.draw(&sim.state, 12.0, &mut fb);
        sim.advance_to(SEGMENT_STEPS);
        assert_eq!(sim.state.segment, 1);
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb), vec![fb.bounds()]);
        assert!(fb == fresh(&world, &vp, &sim.state, 12.0));
    }

    #[test]
    fn draw_before_prepare_is_empty() {
        let world = world_of("tiny");
        let sim = Sim::new(world, 3, 0);
        let mut fb = Framebuffer::new(10, 10);
        assert!(PixelRenderer::default().draw(&sim.state, 12.0, &mut fb).is_empty());
    }

    #[test]
    fn plants_are_rooted_in_the_sand() {
        for name in ["docked", "mobile", "tiny"] {
            let world = world_of(name);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let mut r = PixelRenderer::default();
                r.prepare(&world, &vp);
                let sim = Sim::new(world.clone(), 3, 0);
                r.draw(&sim.state, 12.0, &mut Framebuffer::new(vp.w, vp.h));
                let bd = r.backdrop.as_ref().unwrap();
                let mut seen = 0;
                for p in &sim.state.plants {
                    let (bx, _) = vp.to_px(V2::new(p.x, p.base_y));
                    let root = PixelRenderer::cell(bx, r.art);
                    if root < 0 || root >= bd.w {
                        continue;
                    }
                    let base = first_solid_row(&sim.state.terrain, &vp, r.art, root);
                    if base < 0 || base >= bd.h {
                        continue;
                    }
                    assert!(bd.is_near(root, base), "{name}[{i}]: plant at column {root} floats (row {base})");
                    seen += 1;
                }
                assert!(seen > 0 || name == "docked", "{name}[{i}]: no plant on screen to check");
            }
        }
    }

    #[test]
    fn fish_pass_behind_rock_and_sand() {
        let world = world_of("mobile");
        let vp = vp_of(&world, 0);
        let mut sim = Sim::new(world.clone(), 3, 0);
        sim.state.fish.clear();
        sim.state.plants.clear();
        sim.state.bubbles.clear();
        // No props: a wreck in the middle would hide the control fish.
        sim.state.scene = std::sync::Arc::new(crate::sim::Scene::default());
        let x = vp.screen.visible.x + vp.screen.visible.w / 2.0;
        let g = sim.state.terrain.ground(x);
        let fish_at = |y: f64| Fish { pos: V2::new(x, y), vel: V2::new(30.0, 0.0), species: 2, school: 2, len: 33.0 };
        let draw = |sim: &Sim| {
            let mut r = PixelRenderer::default();
            r.prepare(&world, &vp);
            r.draw(&sim.state, 12.0, &mut Framebuffer::new(vp.w, vp.h));
            (r.backdrop.clone().unwrap(), r.prev.clone().unwrap())
        };
        // Control: in open water the fish is drawn.
        sim.state.fish.push(fish_at(g - 40.0));
        let (bd, cur) = draw(&sim);
        let drawn = (0..bd.h).flat_map(|y| (0..bd.w).map(move |x| (x, y))).filter(|&(x, y)| cur.get(x, y) != bd.get(x, y)).count();
        assert!(drawn > 20, "control fish not drawn: {drawn}");
        // Sunk into the sand: every near cell keeps the backdrop colour.
        sim.state.fish[0] = fish_at(g + 10.0);
        let (bd, cur) = draw(&sim);
        let mut near = 0;
        for y in 0..bd.h {
            for x in 0..bd.w {
                if bd.is_near(x, y) {
                    near += 1;
                    assert_eq!(cur.get(x, y), bd.get(x, y), "near cell ({x},{y}) was painted over");
                }
            }
        }
        assert!(near > 100);
        let hidden = (0..bd.h).flat_map(|y| (0..bd.w).map(move |x| (x, y))).filter(|&(x, y)| cur.get(x, y) != bd.get(x, y)).count();
        assert!(hidden < drawn, "fish in the sand should be mostly hidden: {hidden} vs {drawn}");
    }

    #[test]
    fn art_px_values() {
        let world = world_of("docked");
        let art = |i: usize| art_px(&vp_of(&world, i));
        assert_eq!((art(0), art(1), art(2)), (6, 6, 11));
    }

    #[test]
    fn the_scene_scales_footprints_by_the_art_pixel_the_renderer_draws_with() {
        for name in fixtures::scene_worlds() {
            let world = world_of(name);
            for (i, s) in world.screens.iter().enumerate() {
                let vp = vp_of(&world, i);
                let drawn = f64::from(art_px(&vp)) / vp.ppm_x / crate::world::ART_MM;
                assert!((s.art_scale() - drawn.max(1.0)).abs() < 1e-9, "{name}[{i}]: {} vs {drawn}", s.art_scale());
            }
        }
    }

    fn assert_damage_covers(name: &str, idx: usize, stride: u64) {
        let world = world_of(name);
        let vp = vp_of(&world, idx);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut sim = Sim::new(world.clone(), 5, 0);
        let mut prev = fb.clone();
        for i in 0..300u64 {
            sim.advance_to(i * stride);
            let d = r.draw(&sim.state, 12.0, &mut fb);
            for y in 0..fb.h {
                for x in 0..fb.w {
                    if fb.get(x, y) != prev.get(x, y) {
                        let p = RectPx::new(x, y, 1, 1);
                        assert!(d.iter().any(|q| q.intersect(&p).is_some()), "{name}[{idx}] stride {stride} frame {i}: ({x},{y}) changed outside damage");
                    }
                }
            }
            prev = fb.clone();
        }
    }

    #[test]
    fn damage_covers_every_changed_pixel() {
        for stride in [1, 4] {
            assert_damage_covers("docked", 2, stride);
            assert_damage_covers("mobile", 0, stride);
        }
    }
}
