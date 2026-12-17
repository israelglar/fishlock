pub mod calibrate;
pub mod damage;
pub mod framebuffer;
pub mod pixel;
pub mod viewport;

pub use framebuffer::Framebuffer;
pub use viewport::Viewport;

use crate::geom::RectPx;
use crate::sim::State;
use crate::world::World;

pub trait Renderer {
    /// Build the static backdrop for this screen; the next draw is a full frame.
    fn prepare(&mut self, world: &World, vp: &Viewport);
    /// Force the next draw to be a full frame (after wake / scene reset).
    fn invalidate(&mut self);
    /// Draw `state` lit for local `hour` (0..24) into `fb`; returns the rects that changed.
    fn draw(&mut self, state: &State, hour: f64, fb: &mut Framebuffer) -> Vec<RectPx>;
}
pub fn make(name: &str) -> Box<dyn Renderer> {
    match name {
        "pixel" => Box::new(pixel::PixelRenderer::default()),
        "calibrate" => Box::new(calibrate::CalibrateRenderer::default()),
        other => {
            eprintln!("fishlock: renderer '{other}' not available, using pixel");
            Box::new(pixel::PixelRenderer::default())
        }
    }
}
