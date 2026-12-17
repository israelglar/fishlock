//! Plankton, ported from the mockup's `plank`: specks of the water that twinkle cyan by night and are
//! barely-there pale motes by day. Positions are in mm from the scene seed and their own lane, over
//! the rects some screen shows, so a speck near a bezel is the same one on every saver and screen.
//! Built with the backdrop (`build`), never per frame. Drawn in front of everything but the glows.
//!
//! Costs are kept down by moving on the 10 Hz plant clock and drawing the twinkle in four levels, so
//! a speck changes pixels only when its level or its cell does. Between day and night the two looks
//! cross-fade by the night amount: the night one grows from nothing at `NIGHT_FROM`, the day one fades out.

use super::plants::Env;
use super::canvas::Canvas;
use crate::geom::RectMm;
use crate::noise::smoothstep;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;

const LANE: u64 = 0x91A7_C70F;
/// One speck per this many mm^2 of shown water (the mockup: 150 in 817 x 502 art px).
const AREA_PER_SPECK: f64 = 6000.0;
/// Most specks in a tank, so a giant one stays bounded.
const MAX_SPECKS: usize = 600;
/// Specks keep this far below the surface, mm (the mockup: 16 art px).
const TOP_MARGIN: f64 = 24.0;
/// How far a speck drifts either side of its anchor, mm (the mockup: 6 and 5 art px).
pub const DRIFT: (f64, f64) = (9.0, 7.5);
/// Night amount where the twinkle starts, and where it is complete.
const NIGHT_FROM: f64 = 0.3;
const NIGHT_FULL: f64 = 0.6;
/// Twinkle brightness steps.
const LEVELS: f64 = 4.0;
const CYAN: [f32; 3] = [130.0, 255.0, 225.0];
const BLUE: [f32; 3] = [90.0, 220.0, 255.0];
const MOTE: [f32; 3] = [255.0, 255.0, 240.0];
const MOTE_ALPHA: f64 = 0.2;
/// Share of specks that show by day (`p[3] > .7`).
const DAY_MIN: f64 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speck {
    pub x: f64,
    pub y: f64,
    pub phase: f64,
    /// Twinkle speed share, 0.3..1.
    pub rate: f64,
}

/// Is any part of this speck's drift box in rock or sand?
fn buried(t: &Terrain, x: f64, y: f64) -> bool {
    [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0)].iter().any(|&(a, b)| t.solid(x + a * DRIFT.0, y + b * DRIFT.1))
}

/// The specks of a scene over `views`, from its seed alone. At most `MAX_SPECKS`.
pub fn build(views: &[RectMm], terrain: &Terrain, scene_seed: u64) -> Vec<Speck> {
    let good = |r: &&RectMm| [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()) && r.w > 0.0 && r.h > 0.0;
    let views: Vec<&RectMm> = views.iter().filter(good).collect();
    let total: f64 = views.iter().map(|r| r.w * r.h / AREA_PER_SPECK).sum();
    if total <= 0.0 || !total.is_finite() {
        return Vec::new();
    }
    let share = (MAX_SPECKS as f64 / total).min(1.0);
    let mut rng = Rng::new(mix(scene_seed, LANE));
    let mut out = Vec::new();
    for r in views {
        let n = (r.w * r.h / AREA_PER_SPECK * share).round() as usize;
        let top = (terrain.surface + TOP_MARGIN).max(r.y);
        for _ in 0..n {
            // Draw everything first so a rejected speck never shifts the ones after it.
            let (x, y) = (rng.range(r.x, r.x + r.w), rng.range(top, (r.y + r.h).max(top)));
            let (phase, rate) = (rng.range(0.0, 6.0), rng.range(0.3, 1.0));
            if !buried(terrain, x, y) && out.len() < MAX_SPECKS {
                out.push(Speck { x, y, phase, rate });
            }
        }
    }
    out
}

/// Where a speck is at plant time `t`, mm.
pub fn at(s: &Speck, t: f64) -> (f64, f64) {
    (s.x + (t * 0.2 + s.phase).sin() * DRIFT.0, s.y + (t * 0.15 + s.phase * 2.0).sin() * DRIFT.1)
}

pub(super) fn draw(c: &mut Canvas, e: &Env, specks: &[Speck]) {
    let night = f64::from(e.light.night);
    let wn = smoothstep((night - NIGHT_FROM) / (NIGHT_FULL - NIGHT_FROM));
    let t = e.t;
    for s in specks.iter().filter(|s| e.sees(s.x, DRIFT.0 + 1.0)) {
        let (x, y) = at(s, t);
        let (cx, cy) = (e.f.u(x).floor().clamp(-1.0e6, 1.0e6) as i32, ((y - e.f.oy) / e.f.ky).floor().clamp(-1.0e6, 1.0e6) as i32);
        if wn > 0.0 {
            let tw = (t * 1.4 * s.rate + s.phase * 3.0).sin();
            if tw > 0.1 {
                let q = (tw * wn * 0.9 * LEVELS).round() / LEVELS;
                c.blend(cx, cy, CYAN, q as f32);
                if tw > 0.75 {
                    let a = ((0.3 * wn * LEVELS).round() / LEVELS) as f32;
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        c.blend(cx + dx, cy + dy, BLUE, a);
                    }
                }
            }
        }
        if wn < 1.0 && s.rate > DAY_MIN {
            c.blend(cx, cy, MOTE, (MOTE_ALPHA * (1.0 - wn)) as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::pixel::backdrop::art_px;
    use crate::render::pixel::frame::Frame;
    use crate::render::pixel::light::{pack, Light};
    use crate::render::pixel::plants::tests::{vp_of, world_of};
    use crate::render::pixel::testrig::Rig;
    use crate::render::{Renderer, Viewport};
    use crate::sim::Sim;

    fn views_of(name: &str) -> Vec<RectMm> {
        world_of(name).screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect()
    }

    fn state(name: &str, seed: u64) -> crate::sim::State {
        Sim::new(world_of(name), seed, 0).state
    }

    #[test]
    fn the_same_scene_gives_the_same_specks_and_another_seed_others() {
        let (st, st2) = (state("docked", 1), state("docked", 2));
        let v = views_of("docked");
        let a = build(&v, &st.terrain, st.scene_seed);
        assert_eq!(a, build(&v, &st.terrain, st.scene_seed));
        assert_ne!(a, build(&v, &st2.terrain, st2.scene_seed));
        assert!(a.len() > 50);
    }

    #[test]
    fn about_one_speck_per_6000_mm2_and_never_more_than_the_cap() {
        let st = state("docked", 1);
        let v = views_of("docked");
        let n = build(&v, &st.terrain, st.scene_seed).len() as f64;
        let want: f64 = v.iter().map(|r| r.w * r.h / AREA_PER_SPECK).sum();
        assert!(n > want * 0.6 && n <= want, "{n} specks for {want} of water");
        // A giant tank is capped.
        let giant = vec![RectMm { x: st.terrain.x_min, y: st.terrain.surface, w: 50_000.0, h: 100.0 }; 3];
        let n = build(&giant, &st.terrain, st.scene_seed).len();
        assert!(n <= MAX_SPECKS, "{n}");
        assert!(n > MAX_SPECKS / 2, "a giant tank still has plankton: {n}");
    }

    #[test]
    fn no_speck_is_ever_in_rock_or_sand_over_its_whole_drift() {
        for (name, seed) in [("docked", 1), ("docked", 4), ("wide-right", 3), ("mobile", 2)] {
            let st = state(name, seed);
            let specks = build(&views_of(name), &st.terrain, st.scene_seed);
            assert!(!specks.is_empty());
            for s in &specks {
                for k in 0..400 {
                    let (x, y) = at(s, f64::from(k) * 1.7);
                    assert!(!st.terrain.solid(x, y), "{name} seed {seed}: speck at ({x:.1}, {y:.1}) in the ground");
                }
            }
        }
    }

    #[test]
    fn two_viewports_of_one_world_share_their_specks() {
        let world = world_of("docked");
        let st = Sim::new(world.clone(), 1, 0).state;
        let specks = |vp: &Viewport| {
            let mut r = crate::render::pixel::PixelRenderer::default();
            r.prepare(&world, vp);
            r.draw(&st, 12.0, &mut crate::render::Framebuffer::new(vp.w, vp.h));
            r.specks.clone()
        };
        let (a, b) = (specks(&vp_of(&world, 0)), specks(&vp_of(&world, 2)));
        assert_eq!(a, b);
        assert!(!a.is_empty());
    }

    /// Cells of screen 0 of `docked` changed by the plankton alone at `hour`.
    fn changed_by_plankton(hour: f64) -> usize {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let st = Sim::new(world.clone(), 1, 0).state;
        let art = art_px(&vp);
        let f = Frame::new(&st.terrain, st.scene_seed, &vp, art).expect("frame");
        let light = Light::at(hour);
        let env = Env { f: &f, light: &light, terrain: &st.terrain, t: 7.0 };
        let specks = build(&views_of("docked"), &st.terrain, st.scene_seed);
        let mut c = Canvas::new(f.w, f.h);
        let base = c.clone();
        draw(&mut c, &env, &specks);
        (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != base.get(x, y)).count()
    }

    #[test]
    fn by_night_they_twinkle_and_by_day_only_a_few_faint_motes_show() {
        let (day, night) = (changed_by_plankton(12.0), changed_by_plankton(23.0));
        assert!(night > 5, "no twinkle at night: {night}");
        assert!(day > 0, "no motes at noon");
        // A mote is one cell; the night sparks add crosses, and only some are lit at once.
        let world = world_of("docked");
        let st = Sim::new(world.clone(), 1, 0).state;
        let all = build(&views_of("docked"), &st.terrain, st.scene_seed);
        assert!(day <= all.iter().filter(|s| s.rate > DAY_MIN).count(), "noon motes are the 30% brightest only: {day}");
    }

    /// One speck drawn at the peak of its twinkle at `hour`: its cell, the cell beside it, and plain water.
    fn peak(hour: f64) -> [[i32; 3]; 3] {
        let mut rig = Rig::new(4.29, 300.0, 200.0);
        rig.light = Light::at(hour);
        let s = Speck { x: 150.0, y: 100.0, phase: std::f64::consts::FRAC_PI_6, rate: 1.0 };
        let e = rig.env();
        let water = rig.light.water(0.5);
        let mut c = rig.canvas();
        let (w, h) = (c.w, c.h);
        for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
            c.put(x, y, water);
        }
        draw(&mut c, &e, &[s]);
        let (x, y) = at(&s, e.t);
        let (cx, cy) = (e.f.u(x).floor() as i32, ((y - e.f.oy) / e.f.ky).floor() as i32);
        let rgb = |v: u32| [(v >> 16 & 255) as i32, (v >> 8 & 255) as i32, (v & 255) as i32];
        [rgb(c.get(cx, cy)), rgb(c.get(cx + 1, cy)), rgb(pack(water))]
    }

    #[test]
    fn a_mote_is_faint_and_a_twinkle_is_a_cyan_cross() {
        let [spark, arm, water] = peak(23.0);
        assert!(spark[1] > water[1] + 100 && spark[1] > spark[0] + 60, "spark {spark:?} on {water:?}");
        assert!(arm[1] > water[1] + 15 && arm[2] > arm[0] + 60, "arm {arm:?} on {water:?}");
        let [mote, beside, water] = peak(12.0);
        assert_ne!(mote, water);
        assert!((0..3).all(|i| (mote[i] - water[i]).abs() < 60), "{mote:?} on {water:?}");
        assert_eq!(beside, water, "a mote is one cell");
    }

    #[test]
    fn the_twinkle_has_four_levels_and_the_looks_cross_fade_through_dusk() {
        let st = state("docked", 1);
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let art = art_px(&vp);
        let f = Frame::new(&st.terrain, st.scene_seed, &vp, art).expect("frame");
        let specks = build(&views_of("docked"), &st.terrain, st.scene_seed);
        // Each cell a night speck lights, over time, takes one of a few colours only.
        let light = Light::at(23.0);
        let mut seen = std::collections::BTreeSet::new();
        for k in 0..60 {
            let env = Env { f: &f, light: &light, terrain: &st.terrain, t: f64::from(k) * 0.1 };
            let mut c = Canvas::new(f.w, f.h);
            for s in specks.iter().take(1) {
                let (x, y) = at(s, env.t);
                let (cx, cy) = (f.u(x).floor() as i32, ((y - f.oy) / f.ky).floor() as i32);
                draw(&mut c, &env, std::slice::from_ref(s));
                seen.insert(c.get(cx, cy));
            }
        }
        assert!(seen.len() <= 6, "{} colours for one speck", seen.len());
        assert!(seen.len() > 1, "the speck never lights up: {seen:?}");
        // No harsh pop: just above the threshold the sparks are weaker than at full night.
        let strength = |night: f32| {
            let mut l = Light::at(23.0);
            l.night = night;
            let env = Env { f: &f, light: &l, terrain: &st.terrain, t: 7.0 };
            let mut c = Canvas::new(f.w, f.h);
            let base = c.clone();
            draw(&mut c, &env, &specks);
            (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).map(|(x, y)| (c.get(x, y) >> 8 & 255) as i64 - (base.get(x, y) >> 8 & 255) as i64).sum::<i64>()
        };
        let (a, b, d) = (strength(0.31), strength(0.45), strength(1.0));
        assert!(a < b && b < d, "{a} {b} {d}");
    }
}
