use crate::geom::V2;
use crate::world::Screen;

/// One screen's mapping between tank mm and its window pixels.
#[derive(Clone, Debug)]
pub struct Viewport {
    pub screen: Screen,
    pub w: i32,
    pub h: i32,
    pub ppm_x: f64,
    pub ppm_y: f64,
}

impl Viewport {
    pub fn new(screen: &Screen, w: i32, h: i32) -> Viewport {
        Viewport { screen: screen.clone(), w, h, ppm_x: w as f64 / screen.visible.w, ppm_y: h as f64 / screen.visible.h }
    }
    pub fn to_px(&self, p: V2) -> (f64, f64) {
        ((p.x - self.screen.visible.x) * self.ppm_x, (p.y - self.screen.visible.y) * self.ppm_y)
    }
    pub fn to_mm(&self, x: f64, y: f64) -> V2 {
        V2::new(self.screen.visible.x + x / self.ppm_x, self.screen.visible.y + y / self.ppm_y)
    }
}
