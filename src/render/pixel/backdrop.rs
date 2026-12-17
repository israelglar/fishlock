use super::sprites::ART_MM;
use crate::geom::RectPx;
use crate::render::{Framebuffer, Viewport};
use crate::terrain::Terrain;
use crate::world::World;

pub const WATER: [u32; 8] = [0x2b8cae, 0x2581a3, 0x1f7697, 0x1a6a8a, 0x155e7c, 0x11526d, 0x0d465e, 0x0a3a4f];
pub const SAND_LIGHT: u32 = 0xe8d39a;
pub const SAND: u32 = 0xd2b77a;
pub const SAND_DARK: u32 = 0xb89b62;
pub const ROCK: u32 = 0x7d7466;
pub const PLANT_A: u32 = 0x2f9e44;
pub const PLANT_B: u32 = 0x268a3a;
pub const PLANT_LEAF: u32 = 0x5cc46a;
pub const BUBBLE: u32 = 0x9fd8f0;
pub const BUBBLE_HI: u32 = 0xffffff;

/// Device pixels per art pixel on this screen (whole number → square, uniform art pixels).
pub fn art_px(vp: &Viewport) -> i32 {
    (ART_MM * vp.ppm_x).round().max(1.0) as i32
}

fn ground_color(depth_mm: f64, gx: i32, gy: i32) -> u32 {
    if depth_mm < 3.0 {
        return SAND_LIGHT;
    }
    let h = (gx as u32).wrapping_mul(73_856_093) ^ (gy as u32).wrapping_mul(19_349_663);
    match h % 7 {
        0 => ROCK,
        1 => SAND_DARK,
        _ => SAND,
    }
}

/// Static per-screen background: banded water gradient + every solid pixel of the terrain
/// (ground below `ground(x)`, rock for cliff walls).
pub fn backdrop(world: &World, terrain: &Terrain, vp: &Viewport, art: i32) -> Framebuffer {
    let mut fb = Framebuffer::new(vp.w, vp.h);
    let deepest = world.screens.iter().map(|s| s.visible.bottom()).fold(world.surface, f64::max);
    let half = art as f64 / 2.0;
    let mut by = 0;
    while by < vp.h {
        let mut bx = 0;
        while bx < vp.w {
            let c = vp.to_mm(bx as f64 + half, by as f64 + half);
            let color = if terrain.wall(c.x, c.y).is_some() {
                ROCK
            } else if terrain.solid(c.x, c.y) {
                ground_color(c.y - terrain.ground(c.x), bx / art, by / art)
            } else {
                let t = ((c.y - world.surface) / (deepest - world.surface)).clamp(0.0, 0.999);
                WATER[(t * WATER.len() as f64) as usize]
            };
            fb.fill_rect(RectPx::new(bx, by, art, art), color);
            bx += art;
        }
        by += art;
    }
    fb
}
