use crate::geom::{RectPx, V2};
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::State;
use crate::world::World;

/// Static grid every 50 mm (bold every 250 mm) in tank coordinates, floor(x) in red.
/// Straight lines that continue across bezels mean the layout is right.
#[derive(Default)]
pub struct CalibrateRenderer {
    frame: Option<Framebuffer>,
    drawn: bool,
}

impl Renderer for CalibrateRenderer {
    fn prepare(&mut self, world: &World, vp: &Viewport) {
        let mut fb = Framebuffer::new(vp.w, vp.h);
        fb.fill_rect(fb.bounds(), 0x101418);
        let cell = |mm: f64| (mm / 50.0).floor() as i64;
        for x in 1..vp.w {
            let (a, b) = (cell(vp.to_mm(x as f64 - 1.0, 0.0).x), cell(vp.to_mm(x as f64, 0.0).x));
            if a != b {
                let bold = b.rem_euclid(5) == 0;
                fb.fill_rect(RectPx::new(x, 0, if bold { 3 } else { 1 }, vp.h), if bold { 0xffffff } else { 0x707070 });
            }
        }
        for y in 1..vp.h {
            let (a, b) = (cell(vp.to_mm(0.0, y as f64 - 1.0).y), cell(vp.to_mm(0.0, y as f64).y));
            if a != b {
                let bold = b.rem_euclid(5) == 0;
                fb.fill_rect(RectPx::new(0, y, vp.w, if bold { 3 } else { 1 }), if bold { 0xffffff } else { 0x707070 });
            }
        }
        for x in 0..vp.w {
            let mm = vp.to_mm(x as f64 + 0.5, 0.0).x;
            let (_, y) = vp.to_px(V2::new(mm, world.floor(mm)));
            fb.fill_rect(RectPx::new(x, y.round() as i32 - 1, 1, 3), 0xff3030);
        }
        self.frame = Some(fb);
        self.drawn = false;
    }

    fn invalidate(&mut self) {
        self.drawn = false;
    }

    fn draw(&mut self, _state: &State, _hour: f64, fb: &mut Framebuffer) -> Vec<RectPx> {
        let Some(frame) = self.frame.as_ref() else { return Vec::new() };
        if self.drawn {
            return Vec::new();
        }
        fb.copy_rect_from(frame, fb.bounds());
        self.drawn = true;
        vec![fb.bounds()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::Sim;

    #[test]
    fn draws_once_until_invalidated() {
        let (m, c) = fixtures::by_name("tiny").unwrap();
        let world = World::build(&m, &c);
        let s = &world.screens[0];
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = CalibrateRenderer::default();
        r.prepare(&world, &vp);
        let sim = Sim::new(world.clone(), 1, 0);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb).len(), 1);
        assert!(r.draw(&sim.state, 12.0, &mut fb).is_empty());
        r.invalidate();
        assert_eq!(r.draw(&sim.state, 12.0, &mut fb).len(), 1);
    }
}
