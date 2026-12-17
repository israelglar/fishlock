//! Jellyfish, ported from the mockup's `drawJel`: a translucent bell that pulses, a hem of dots,
//! frilly tentacles and a bright rim, with a dithered halo of its own colour at night. Drawn behind
//! pieces and rocks (the near mask), in front of far fish. Position and pulse both come from the
//! 10 Hz plant tick (`Env::t`), so a jelly changes on one frame, not two.
//!
//! The animal is in mm, the sprite in art pixels around that anchor. Costs are kept down by drawing
//! nothing for a jelly that is nearly invisible, by snapping the halo's centre to a 2 cell grid and
//! by quantising the wrap fade to a few levels, so the halo's dither does not move every tick.

use super::canvas::{round_half_up, Canvas};
use super::light::{hex, Rgb};
use super::plants::Env;
use crate::sim::Jelly;

/// Colour sets: body, shade, rim.
const JC: [[u32; 3]; 3] = [[0xff9ad0, 0xc860c0, 0xffe0f4], [0x7ae8ff, 0x4a8af0, 0xe0fbff], [0xc8a0ff, 0x7a5ae0, 0xf0e4ff]];
/// Halo radius in cells, and the night amount above which it is drawn.
const GLOW_R: i32 = 26;
const GLOW_NIGHT: f32 = 0.2;
/// The halo's centre snaps to multiples of this many cells.
const GLOW_SNAP: i32 = 2;
/// The wrap fade is drawn in this many steps.
const FADE_LEVELS: f64 = 6.0;
/// Below this opacity a jelly (or a tentacle cell) is not drawn at all.
const MIN_ALPHA: f64 = 0.03;
/// Shallow jellies come up with the dark: none below this night amount, all of them at `FULL`.
const NIGHT_FROM: f64 = 0.1;
const NIGHT_FULL: f64 = 0.6;
/// Furthest the animal reaches sideways of its anchor, mm.
const REACH: f64 = 20.0;

/// Share of a jelly's opacity at this night amount: 1 for deep ones, a smooth ramp for the rest.
fn night_vis(j: &Jelly, night: f64) -> f64 {
    if j.deep {
        return 1.0;
    }
    let f = ((night - NIGHT_FROM) / (NIGHT_FULL - NIGHT_FROM)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

/// Overall opacity multiplier of `j`: wrap fade in a few levels times the darkness ramp.
fn visibility(j: &Jelly, night: f64) -> f64 {
    (j.fade() * FADE_LEVELS).round() / FADE_LEVELS * night_vis(j, night)
}

pub(super) fn jellies(c: &mut Canvas, e: &Env, js: &[Jelly]) {
    let night = f64::from(e.light.night);
    for j in js.iter().filter(|j| e.sees(j.pos.x, REACH)) {
        let m = visibility(j, night);
        if m >= MIN_ALPHA {
            draw(c, e, j, m, night);
        }
    }
}

fn draw(c: &mut Canvas, e: &Env, j: &Jelly, m: f64, night: f64) {
    let t = e.t;
    let col: [Rgb; 3] = JC[usize::from(j.palette) % 3].map(hex);
    let x = e.col_round(j.pos.x);
    let y = round_half_up((j.pos.y - e.f.oy) / e.f.ky).clamp(-1.0e6, 1.0e6) as i32;
    let pu = (t * 2.0 + j.phase).sin();
    let (r, h) = (8.0 - pu * 1.3, 7.0 + pu * 1.2);
    let o = (0.42 + 0.4 * night) * m;
    if night > f64::from(GLOW_NIGHT) {
        let snap = |v: i32| v.div_euclid(GLOW_SNAP) * GLOW_SNAP;
        c.glow(snap(x), snap(y), GLOW_R, col[0], 0.5 * night * m);
    }
    // Tentacles: seven strands of fading length, swaying more towards their tips.
    for k in -3i32..=3 {
        let c_k = col[usize::from(k & 1 == 0)];
        for i in 0..(20 - k.abs() * 2) {
            if (i + k).rem_euclid(5) == 0 {
                continue;
            }
            let a = o * (1.0 - f64::from(i) / 24.0);
            if a < MIN_ALPHA {
                continue;
            }
            let sway = (t * 2.2 + j.phase - f64::from(i) * 0.32 + f64::from(k)).sin() * 1.2 * (f64::from(i) / 7.0);
            let px = (f64::from(x + k * 2) + sway).floor() as i32;
            c.blend_far(px, y + 1 + i, c_k, a as f32);
        }
    }
    // Bell: a half ellipse, rim row bright, a darker core in the lower middle.
    let rc = r.ceil() as i32;
    for a in -rc..=r.floor() as i32 {
        let t_a = h * (1.0 - (f64::from(a) / r).powi(2)).max(0.0).sqrt();
        for i in 0..=t_a.floor() as i32 {
            let rim = f64::from(i) > t_a - 1.2;
            let core = f64::from(a.abs()) < r * 0.45 && f64::from(i) < h * 0.5;
            let (cc, alpha) = if rim { (col[2], 0.9 * m) } else { (col[usize::from(!core)], (o + 0.1 * m).min(1.0)) };
            c.blend_far(x + a, y - i, cc, alpha as f32);
        }
    }
    // Hem dots.
    let mut a = -(r.floor() as i32);
    while f64::from(a) <= r {
        c.blend_far(x + a, y + 1, col[2], (0.7 * m) as f32);
        a += 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::V2;
    use crate::render::pixel::plants::tests::{vp_of, world_of};
    use crate::render::pixel::PixelRenderer;
    use crate::render::{Framebuffer, Renderer};
    use crate::sim::Sim;

    fn jelly(deep: bool) -> Jelly {
        Jelly { pos: V2::new(0.0, 0.0), phase: 0.0, palette: 0, deep, xc: 0.0, top: -100.0, bottom: 100.0 }
    }

    #[test]
    fn shallow_ones_come_with_the_dark_and_deep_ones_stay() {
        let (s, d) = (jelly(false), jelly(true));
        assert_eq!(visibility(&s, 0.0), 0.0);
        assert!(visibility(&s, 0.05) == 0.0);
        assert!(visibility(&s, 0.3) > 0.0 && visibility(&s, 0.3) < 1.0);
        assert_eq!(visibility(&s, 0.6), 1.0);
        assert_eq!(visibility(&s, 1.0), 1.0);
        assert_eq!(visibility(&d, 0.0), 1.0);
    }

    #[test]
    fn the_wrap_fade_moves_in_a_few_steps() {
        let mut j = jelly(true);
        let mut levels = std::collections::BTreeSet::new();
        for k in 0..=2000 {
            j.pos.y = -100.0 + 0.1 * f64::from(k);
            levels.insert((visibility(&j, 1.0) * 6.0).round() as i32);
        }
        assert_eq!(levels.len(), 7);
    }

    /// Screen `i` of `docked` at `hour`, with the jellies `keep` lets stay, each in mid-range (full fade).
    fn shot(i: usize, hour: f64, keep: impl Fn(&Jelly) -> bool) -> Framebuffer {
        let world = world_of("docked");
        let vp = vp_of(&world, i);
        let mut st = Sim::new(world.clone(), 1, 0).state;
        st.jellies.retain(|j| keep(j));
        for j in &mut st.jellies {
            j.pos.y = (j.top + j.bottom) / 2.0;
        }
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        r.draw(&st, hour, &mut fb);
        fb
    }

    #[test]
    fn at_noon_only_deep_jellies_show_and_at_night_all_do() {
        let n = world_of("docked").screens.len();
        let (mut deep_shows, mut shallow_noon, mut shallow_night) = (0, 0, 0);
        for i in 0..n {
            let (all, deep, none) = (shot(i, 12.0, |_| true), shot(i, 12.0, |j| j.deep), shot(i, 12.0, |_| false));
            shallow_noon += usize::from(all != deep);
            deep_shows += usize::from(deep != none);
            let (all, deep) = (shot(i, 23.0, |_| true), shot(i, 23.0, |j| j.deep));
            shallow_night += usize::from(all != deep);
        }
        assert_eq!(shallow_noon, 0, "a shallow jelly changed a pixel at noon");
        assert!(deep_shows >= 1, "no deep jelly shows at noon");
        assert!(shallow_night >= 1, "no shallow jelly shows at night");
    }
}
