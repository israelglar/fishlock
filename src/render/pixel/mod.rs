pub mod backdrop;
pub mod sprites;

use self::backdrop::{art_px, backdrop, BUBBLE, BUBBLE_HI, PLANT_A, PLANT_B, PLANT_LEAF};
use self::sprites::SPRITES;
use crate::geom::{RectPx, V2};
use crate::render::damage::finalize;
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::{Plant, State};
use crate::world::World;

enum Kind {
    Plant(Vec<(i32, i32, u32)>),
    Bubble { big: bool },
    Fish { species: usize, frame: usize, mirror: bool },
}

struct Item {
    bbox: RectPx,
    dynamic: bool,
    kind: Kind,
}

fn snap(v: f64, art: i32) -> i32 {
    (v / art as f64).floor() as i32 * art
}

#[derive(Default)]
pub struct PixelRenderer {
    vp: Option<Viewport>,
    art: i32,
    backdrop: Option<Framebuffer>,
    prev_dynamic: Vec<RectPx>,
    prev_plants: Vec<RectPx>,
    last_plant_tick: Option<u64>,
    full: bool,
}

impl PixelRenderer {
    fn plant_blocks(&self, state: &State, p: &Plant) -> Vec<(i32, i32, u32)> {
        let vp = self.vp.as_ref().unwrap();
        let art = self.art;
        let n = ((p.height * vp.ppm_y) / art as f64).round().max(1.0) as i32;
        let sway = state.plant_sway(p);
        let (bx, by) = vp.to_px(V2::new(p.x, p.base_y));
        let base_y = snap(by, art);
        let mut out = Vec::new();
        for i in 0..n {
            let f = i as f64 / n as f64;
            let x = snap(bx + sway * p.height * f * f * vp.ppm_x, art);
            let y = base_y - (i + 1) * art;
            out.push((x, y, if (i / 3) % 2 == 0 { PLANT_A } else { PLANT_B }));
            if i % 4 == 2 && i < n - 1 {
                let side = if (i / 4) % 2 == 0 { -art } else { art };
                out.push((x + side, y, PLANT_LEAF));
            }
        }
        out
    }

    fn items(&self, state: &State) -> Vec<Item> {
        let vp = self.vp.as_ref().unwrap();
        let art = self.art;
        let bounds = RectPx::new(0, 0, vp.w, vp.h);
        let mut out = Vec::new();
        for p in &state.plants {
            let blocks = self.plant_blocks(state, p);
            let Some(bbox) = blocks.iter().map(|&(x, y, _)| RectPx::new(x, y, art, art)).reduce(|a, b| a.union(&b)) else {
                continue;
            };
            out.push(Item { bbox, dynamic: false, kind: Kind::Plant(blocks) });
        }
        for b in &state.bubbles {
            let (x, y) = vp.to_px(b.pos);
            let big = b.r >= 1.8;
            let s = if big { 2 * art } else { art };
            let bbox = RectPx::new(snap(x - s as f64 / 2.0, art), snap(y - s as f64 / 2.0, art), s, s);
            out.push(Item { bbox, dynamic: true, kind: Kind::Bubble { big } });
        }
        for (i, f) in state.fish.iter().enumerate() {
            let sp = &SPRITES[f.species as usize];
            let (x, y) = vp.to_px(f.pos);
            let (w, h) = (sp.w as i32 * art, sp.h as i32 * art);
            let bbox = RectPx::new(snap(x - w as f64 / 2.0, art), snap(y - h as f64 / 2.0, art), w, h);
            let frame = ((state.local_step / 6 + i as u64) % 2) as usize;
            out.push(Item {
                bbox,
                dynamic: true,
                kind: Kind::Fish { species: f.species as usize, frame, mirror: f.vel.x < 0.0 },
            });
        }
        out.retain(|it| it.bbox.intersect(&bounds).is_some());
        out
    }

    fn draw_item(&self, fb: &mut Framebuffer, it: &Item, clip: RectPx) {
        let art = self.art;
        let mut put = |r: RectPx, c: u32| {
            if let Some(r) = r.intersect(&clip) {
                fb.fill_rect(r, c);
            }
        };
        match &it.kind {
            Kind::Plant(blocks) => {
                for &(x, y, c) in blocks {
                    put(RectPx::new(x, y, art, art), c);
                }
            }
            Kind::Bubble { big } => {
                put(it.bbox, BUBBLE);
                if *big {
                    put(RectPx::new(it.bbox.x, it.bbox.y, art, art), BUBBLE_HI);
                }
            }
            Kind::Fish { species, frame, mirror } => {
                let sp = &SPRITES[*species];
                for sy in 0..sp.h {
                    for sx in 0..sp.w {
                        let src_x = if *mirror { sp.w - 1 - sx } else { sx };
                        if let Some(c) = sp.pixel(src_x, sy, *frame) {
                            put(RectPx::new(it.bbox.x + sx as i32 * art, it.bbox.y + sy as i32 * art, art, art), c);
                        }
                    }
                }
            }
        }
    }
}

impl Renderer for PixelRenderer {
    fn prepare(&mut self, world: &World, vp: &Viewport) {
        self.art = art_px(vp);
        self.backdrop = Some(backdrop(world, vp, self.art));
        self.vp = Some(vp.clone());
        self.prev_dynamic.clear();
        self.prev_plants.clear();
        self.last_plant_tick = None;
        self.full = true;
    }

    fn invalidate(&mut self) {
        self.full = true;
    }

    fn draw(&mut self, state: &State, fb: &mut Framebuffer) -> Vec<RectPx> {
        let bounds = fb.bounds();
        let items = self.items(state);
        let tick = state.plant_tick();
        let plants_changed = self.last_plant_tick != Some(tick);
        let dyn_boxes: Vec<RectPx> = items.iter().filter(|i| i.dynamic).map(|i| i.bbox).collect();
        let plant_boxes: Vec<RectPx> = items.iter().filter(|i| !i.dynamic).map(|i| i.bbox).collect();
        let mut dirty = Vec::new();
        if self.full {
            dirty.push(bounds);
        } else {
            dirty.extend_from_slice(&self.prev_dynamic);
            dirty.extend_from_slice(&dyn_boxes);
            if plants_changed {
                dirty.extend_from_slice(&self.prev_plants);
                dirty.extend_from_slice(&plant_boxes);
            }
        }
        let dirty = finalize(dirty, bounds);
        let backdrop = self.backdrop.as_ref().expect("prepare() first");
        for r in &dirty {
            fb.copy_rect_from(backdrop, *r);
            for it in &items {
                if let Some(c) = it.bbox.intersect(r) {
                    self.draw_item(fb, it, c);
                }
            }
        }
        self.prev_dynamic = dyn_boxes;
        self.prev_plants = plant_boxes;
        self.last_plant_tick = Some(tick);
        self.full = false;
        dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::render::{Framebuffer, Renderer, Viewport};
    use crate::sim::Sim;
    use crate::world::World;

    fn tiny() -> World {
        let (m, c) = fixtures::by_name("tiny").unwrap();
        World::build(&m, &c)
    }

    #[test]
    fn incremental_frames_equal_full_redraws() {
        let world = tiny();
        for s in &world.screens {
            let vp = Viewport::new(s, s.px.w, s.px.h);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = Sim::new(world.clone(), 3, 0);
            for step in 0..240u64 {
                sim.advance_to(step);
                inc.draw(&sim.state, &mut fb);
                if step % 20 == 0 {
                    let mut full = PixelRenderer::default();
                    full.prepare(&world, &vp);
                    let mut ffb = Framebuffer::new(vp.w, vp.h);
                    full.draw(&sim.state, &mut ffb);
                    assert!(fb == ffb, "screen {:?} step {step}: incremental != full", s.px);
                }
            }
        }
    }

    #[test]
    fn first_draw_is_full_then_partial() {
        let world = tiny();
        let s = &world.screens[0];
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut sim = Sim::new(world.clone(), 3, 0);
        assert_eq!(r.draw(&sim.state, &mut fb), vec![fb.bounds()]);
        sim.advance_to(1);
        let d = r.draw(&sim.state, &mut fb);
        assert!(d.iter().all(|x| x.intersect(&fb.bounds()) == Some(*x)));
        r.invalidate();
        assert_eq!(r.draw(&sim.state, &mut fb), vec![fb.bounds()]);
    }
}
