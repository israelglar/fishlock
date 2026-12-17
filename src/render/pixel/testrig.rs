//! A drawing environment for the visitor tests: one screen of any size and pixel density.

use super::canvas::Canvas;
use super::frame::Frame;
use super::light::Light;
use super::plants::Env;
use crate::render::Viewport;
use crate::sim::testkit::sized_world;
use crate::terrain::Terrain;

/// A tank `w` x `h` mm seen at `ppm` device pixels per mm (an external is 4.29, the laptop 7.44).
pub(super) struct Rig {
    pub terrain: Terrain,
    pub frame: Frame,
    pub light: Light,
}

impl Rig {
    pub fn new(ppm: f64, w: f64, h: f64) -> Rig {
        let world = sized_world(w, h, 1000);
        let terrain = Terrain::new(&world, 3);
        let vp = Viewport::new(&world.screens[0], (w * ppm).round() as i32, (h * ppm).round() as i32);
        let art = crate::render::pixel::backdrop::art_px(&vp);
        let frame = Frame::new(&terrain, 3, &vp, art).expect("frame");
        Rig { terrain, frame, light: Light::at(12.0) }
    }

    pub fn env(&self) -> Env<'_> {
        Env { f: &self.frame, light: &self.light, terrain: &self.terrain, t: 0.0 }
    }

    pub fn canvas(&self) -> Canvas {
        Canvas::new(self.frame.w, self.frame.h)
    }
}
