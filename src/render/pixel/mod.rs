pub mod backdrop;
pub mod canvas;
pub mod creatures;
mod elevens;
mod events;
mod fireworks;
mod spawning;
pub mod fish;
pub mod frame;
pub mod glow;
pub mod ground;
pub mod jelly;
pub mod light;
pub mod plankton;
pub mod plants;
pub mod props;
mod residents;
pub mod ridges;
mod turtle;
mod whale;
#[cfg(test)]
mod testrig;

use self::backdrop::{art_px, build};
use self::canvas::Canvas;
use self::light::Light;
use crate::geom::RectPx;
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::{visitor_at, State, VisitorKind, DT};
use crate::world::World;

/// Above this share of the screen, push the whole frame instead of rects.
const FULL_FRAME_RATIO: f64 = 0.4;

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
    /// (hour bits, moon bits) the current `light` was made for, and the light itself.
    key: Option<(u64, u64)>,
    light: Option<Light>,
    /// The far fish of the scene `backdrop` was built for.
    shoals: Vec<creatures::Shoal>,
    /// The plankton of that scene, and the rects the world's screens show (what it is spread over).
    specks: Vec<plankton::Speck>,
    views: Vec<crate::geom::RectMm>,
    full: bool,
}

impl PixelRenderer {
    /// Draws the fish (and the anglers' stalks); returns where each fish was drawn, in cells.
    fn fish(&self, c: &mut Canvas, state: &State, vp: &Viewport, env: &plants::Env) -> Vec<(i32, i32)> {
        let art = f64::from(self.art);
        let depth = |cy: i32| env.f.t(env.f.row_y(cy));
        let mut spots = Vec::new();
        for (i, f) in state.fish.iter().enumerate() {
            let (x, y) = vp.to_px(f.pos);
            fish::draw(c, f, fish::beat_time(state, i), x / art, y / art, env.light, &depth);
            glow::stalk(c, env, f, x / art, y / art);
            spots.extend(glow::lure(f, x / art, y / art, env.t));
        }
        spots
    }
}

/// Draws the visitors of `kind` that are crossing the tank at this step, on the 30 Hz clock.
fn visit(c: &mut Canvas, env: &plants::Env, state: &State, kind: VisitorKind) {
    for v in state.scene.visits.iter().filter(|v| v.kind == kind) {
        if let Some(pos) = visitor_at(v, &state.terrain, state.local_step) {
            let t = (state.local_step - v.start_step) as f64 * DT;
            match kind {
                VisitorKind::Whale => whale::draw(c, env, pos, t, v.left_to_right),
                VisitorKind::Turtle => turtle::draw(c, env, pos, t, v.left_to_right),
            }
        }
    }
}

impl Renderer for PixelRenderer {
    fn prepare(&mut self, world: &World, vp: &Viewport) {
        self.views = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect();
        self.art = art_px(vp);
        self.vp = Some(vp.clone());
        // The terrain lives in the State, which `prepare` does not see: `draw` builds the backdrop.
        self.backdrop = None;
        self.cur = None;
        self.prev = None;
        self.last_scene = None;
        self.key = None;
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
        let moon = state.scene.events.moon;
        let key = (hour.to_bits(), moon.to_bits());
        if self.key != Some(key) || self.light.is_none() {
            let l = Light::at_moon(hour, moon);
            if self.light.as_ref() != Some(&l) {
                self.light = Some(l);
                rebuild = true;
            }
            self.key = Some(key);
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
            self.shoals = creatures::shoals(&state.terrain, state.scene_seed);
            self.specks = plankton::build(&self.views, &state.terrain, state.scene_seed);
            self.last_scene = Some((state.segment, state.scene_seed));
        }
        let Some(backdrop) = self.backdrop.as_ref() else { return Vec::new() };
        let mut cur = self.cur.take().unwrap_or_else(|| Canvas::new(0, 0));
        cur.copy_from(backdrop);
        // Cell -> depth for the dynamic things: same mapping as the backdrop.
        if let Some(frame) = frame::Frame::new(&state.terrain, state.scene_seed, vp, art) {
            let env = plants::Env { f: &frame, light, terrain: &state.terrain, t: state.plant_time() };
            visit(&mut cur, &env, state, VisitorKind::Whale);
            creatures::far_fish(&mut cur, &env, &self.shoals);
            elevens::details(&mut cur, &env, state);
            residents::after_details(&mut cur, &env, state);
            jelly::jellies(&mut cur, &env, &state.jellies);
            plants::broad_leaves(&mut cur, &env, &state.plants);
            plants::kelps(&mut cur, &env, &state.plants);
            residents::after_kelps(&mut cur, &env, state);
            events::advent(&mut cur, &env, state);
            creatures::eels(&mut cur, &env, &state.eels);
            residents::after_eels(&mut cur, &env, state);
            plants::anemones(&mut cur, &env, &state.scene.anemones);
            visit(&mut cur, &env, state, VisitorKind::Turtle);
            let lures = self.fish(&mut cur, state, vp, &env);
            residents::after_fish(&mut cur, &env, state);
            if let Some(crab) = &state.crab {
                creatures::crab(&mut cur, &env, crab, &state.scene, state.time(), state.scene.events.hat);
            }
            residents::after_crab(&mut cur, &env, state);
            plants::tufts(&mut cur, &env, &state.plants);
            creatures::bubbles(&mut cur, &env, &state.bubbles, state.time());
            residents::after_bubbles(&mut cur, &env, state);
            plankton::draw(&mut cur, &env, &self.specks);
            spawning::eggs(&mut cur, &env, state);
            fireworks::fireworks(&mut cur, &env, state);
            glow::glows(&mut cur, &env, &state.scene, &lures);
            events::advent_glows(&mut cur, &env, state);
            elevens::halos(&mut cur, &env, state);
            residents::after_halos(&mut cur, &env, state);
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
    use crate::geom::V2;
    use crate::sim::{Fish, Sim, Species, SEGMENT_STEPS};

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

    /// 300 consecutive steps, every screen of three worlds: what the incremental renderer leaves on
    /// screen equals a fresh renderer's full draw (checked every 10 steps and on tick edges).
    fn incremental_equals_full(names: &[&str], hour: f64) {
        for name in names {
            let world = world_of(name);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let mut inc = PixelRenderer::default();
                inc.prepare(&world, &vp);
                let mut fb = Framebuffer::new(vp.w, vp.h);
                let mut sim = Sim::new(world.clone(), 3, 0);
                for step in 0..300u64 {
                    sim.advance_to(step);
                    inc.draw(&sim.state, hour, &mut fb);
                    if step % 10 == 0 || step % 3 == 0 && step > 280 {
                        assert!(fb == fresh(&world, &vp, &sim.state, hour), "{name} screen {i} step {step} hour {hour}: incremental != full");
                    }
                }
            }
        }
    }

    /// 300 consecutive steps, every screen of three worlds: what the incremental renderer leaves on
    /// screen equals a fresh renderer's full draw (checked every 10 steps and on tick edges).
    #[test]
    fn incremental_frames_equal_full_redraws() {
        incremental_equals_full(&["tiny", "docked", "wide-right"], 12.0);
    }

    /// The same at night, where lights and plankton come in. The 10 seconds cover the chest's glint
    /// (it shows at the start and again 2.3 s on) and a coral's breathing change.
    #[test]
    fn incremental_frames_equal_full_redraws_at_night() {
        incremental_equals_full(&["docked", "tiny"], 23.0);
    }

    /// `sim` with one visitor crossing from its start step 0, on the depth rule's line.
    fn with_visit(world: &World, seed: u64, step: u64, kind: crate::sim::VisitorKind, left_to_right: bool) -> Sim {
        let mut sim = Sim::new(world.clone(), seed, 0);
        let (mut v, _) = crate::sim::forced_visit(world, &sim.state.terrain, kind, 0.0, 0);
        v.left_to_right = left_to_right;
        let mut scene = (*sim.state.scene).clone();
        scene.visits = vec![v];
        sim.state.scene = std::sync::Arc::new(scene);
        sim.advance_to(step);
        sim
    }

    /// While a whale or a turtle crosses, the incremental renderer still equals a fresh full draw.
    #[test]
    fn incremental_frames_equal_full_redraws_during_a_visit() {
        use crate::sim::VisitorKind::{Turtle, Whale};
        for (kind, ltr, hour) in [(Whale, true, 12.0), (Whale, false, 23.0), (Turtle, true, 12.0), (Turtle, false, 23.0)] {
            let world = world_of("docked");
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let mut inc = PixelRenderer::default();
                inc.prepare(&world, &vp);
                let mut fb = Framebuffer::new(vp.w, vp.h);
                let mut sim = with_visit(&world, 3, 0, kind, ltr);
                for step in 600..900u64 {
                    sim.advance_to(step);
                    inc.draw(&sim.state, hour, &mut fb);
                    if step % 10 == 0 || step % 3 == 0 && step > 880 {
                        assert!(fb == fresh(&world, &vp, &sim.state, hour), "{kind:?} ltr {ltr} screen {i} step {step} hour {hour}: incremental != full");
                    }
                }
            }
        }
    }

    /// The whale is on screen on both docked externals, and so is a turtle, at some point of a crossing;
    /// and a crossing only changes what is drawn while it is on a screen.
    #[test]
    fn visitors_appear_on_both_docked_externals() {
        use crate::sim::VisitorKind::{Turtle, Whale};
        let world = world_of("docked");
        for kind in [Whale, Turtle] {
            for i in [0usize, 1] {
                let vp = vp_of(&world, i);
                let mut most = 0usize;
                for k in 0..=40 {
                    let mut sim = Sim::new(world.clone(), 3, 0);
                    let (v, step) = crate::sim::forced_visit(&world, &sim.state.terrain, kind, f64::from(k) / 40.0, 0);
                    let mut empty = (*sim.state.scene).clone();
                    empty.visits.clear();
                    let mut with = empty.clone();
                    with.visits = vec![v];
                    sim.advance_to(step);
                    let (mut a, mut b) = (sim.state.clone(), sim.state.clone());
                    a.scene = std::sync::Arc::new(empty);
                    b.scene = std::sync::Arc::new(with);
                    let (fa, fb) = (fresh(&world, &vp, &a, 12.0), fresh(&world, &vp, &b, 12.0));
                    let differ = (0..fa.h).flat_map(|y| (0..fa.w).map(move |x| (x, y))).filter(|&(x, y)| fa.get(x, y) != fb.get(x, y)).count();
                    most = most.max(differ);
                }
                // A whole whale is about 190 000 device pixels on an external, a turtle about 20 000.
                let need = if kind == Whale { 150_000 } else { 12_000 };
                assert!(most > need, "{kind:?} on external {i}: at most {most} device pixels differ");
            }
        }
    }

    /// The whale is the furthest thing there is: a jelly at the same place is seen in front of it.
    #[test]
    fn a_jelly_is_drawn_over_the_whale() {
        use crate::sim::VisitorKind::Whale;
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut sim = Sim::new(world.clone(), 3, 0);
        let (v, step) = crate::sim::forced_visit(&world, &sim.state.terrain, Whale, 0.3, 0);
        sim.advance_to(step);
        let mut st = sim.state.clone();
        let mut scene = (*st.scene).clone();
        scene.visits = vec![v.clone()];
        st.scene = std::sync::Arc::new(scene);
        let p = crate::sim::visitor_at(&v, &st.terrain, step).expect("crossing");
        let mut j = st.jellies[0].clone();
        (j.pos, j.top, j.bottom, j.deep) = (p, p.y - 200.0, p.y + 200.0, true);
        st.fish.clear();
        st.plants.clear();
        st.jellies.clear();
        let whale = fresh(&world, &vp, &st, 12.0);
        st.jellies = vec![j];
        let both = fresh(&world, &vp, &st, 12.0);
        let differ = (0..both.h).flat_map(|y| (0..both.w).map(move |x| (x, y))).filter(|&(x, y)| whale.get(x, y) != both.get(x, y)).count();
        assert!(differ > 5_000, "the whale hides the jelly: {differ} device pixels differ");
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
        let covered: i64 = d.iter().map(RectPx::area).sum();
        assert!(covered < fb.bounds().area(), "second draw is not partial: {covered} of {}", fb.bounds().area());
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

    /// `state` with the segment's moonlight set to `moon`.
    fn with_moon(state: &State, moon: f64) -> State {
        let mut lit = state.clone();
        let mut scene = (*lit.scene).clone();
        scene.events.moon = moon;
        lit.scene = std::sync::Arc::new(scene);
        lit
    }

    fn brightness(fb: &Framebuffer) -> f64 {
        let sum: u64 = fb.px.iter().map(|&p| u64::from(p >> 16 & 255) + u64::from(p >> 8 & 255) + u64::from(p & 255)).sum();
        sum as f64 / fb.px.len().max(1) as f64
    }

    #[test]
    fn moonlight_brightens_only_full_moon_nights() {
        let world = world_of("docked");
        let plain = Sim::new(world.clone(), 3, 900).state;
        let lit = with_moon(&plain, 1.0);
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            assert!(fresh(&world, &vp, &plain, 12.0) == fresh(&world, &vp, &lit, 12.0), "screen {i}: noon must not change");
            let (a, b) = (fresh(&world, &vp, &plain, 23.0), fresh(&world, &vp, &lit, 23.0));
            let differ = a.px.iter().zip(&b.px).filter(|(x, y)| x != y).count();
            assert!(differ * 10 > a.px.len() * 3, "screen {i}: {differ} of {} differ", a.px.len());
            assert!(brightness(&b) > brightness(&a), "screen {i}: not brighter");
        }
    }

    #[test]
    fn a_moon_change_alone_rebuilds_the_light() {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let plain = Sim::new(world.clone(), 3, 900).state;
        let lit = with_moon(&plain, 1.0);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        r.draw(&plain, 23.0, &mut fb);
        r.draw(&lit, 23.0, &mut fb);
        assert!(fb == fresh(&world, &vp, &lit, 23.0), "the light stayed the plain one");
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

    /// After the scene changes, an incremental renderer must draw what a fresh one does for the
    /// new scene over the following steps too: not only its first full frame (a renderer that
    /// kept the old scene's far-fish shoals would pass that one).
    #[test]
    fn steps_after_a_segment_change_equal_a_fresh_renderer() {
        for name in ["docked", "wide-right"] {
            let world = world_of(name);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let mut inc = PixelRenderer::default();
                inc.prepare(&world, &vp);
                let mut fb = Framebuffer::new(vp.w, vp.h);
                let mut sim = Sim::new(world.clone(), 3, SEGMENT_STEPS - 6);
                for step in (SEGMENT_STEPS - 6)..(SEGMENT_STEPS + 40) {
                    sim.advance_to(step);
                    inc.draw(&sim.state, 12.0, &mut fb);
                    if step >= SEGMENT_STEPS - 1 {
                        assert!(fb == fresh(&world, &vp, &sim.state, 12.0), "{name}[{i}] step {step} (segment {})", sim.state.segment);
                    }
                }
            }
        }
    }

    #[test]
    fn draw_before_prepare_is_empty() {
        let world = world_of("tiny");
        let sim = Sim::new(world, 3, 0);
        let mut fb = Framebuffer::new(10, 10);
        assert!(PixelRenderer::default().draw(&sim.state, 12.0, &mut fb).is_empty());
    }

    #[test]
    fn fish_swim_in_front_of_rock_and_sand() {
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
        let fish_at = |y: f64| Fish { school: 2, ..Fish::new(Species::Idol, V2::new(x, y), V2::new(30.0, 0.0)) };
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
        // Sunk into the sand it is still drawn: fish swim in front of the terrain now.
        sim.state.fish[0] = fish_at(g + 10.0);
        let (bd, cur) = draw(&sim);
        let over_near = (0..bd.h).flat_map(|y| (0..bd.w).map(move |x| (x, y))).filter(|&(x, y)| bd.is_near(x, y) && cur.get(x, y) != bd.get(x, y)).count();
        assert!(over_near > 20, "fish in the sand should be drawn over it: {over_near}");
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

    /// Through the end of a heart's gather and into its hold, the incremental renderer equals a full redraw on the
    /// screen showing the heart.
    #[test]
    fn incremental_frames_equal_full_redraws_through_a_heart() {
        use crate::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
        use crate::sim::HEART_GATHER_STEPS;
        let world = world_of("docked");
        let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        let (seed, w, centre) = (1..20u64)
            .find_map(|s| {
                let w = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart?;
                let h = Sim::with_clock(world.clone(), s, w.start_step, clock.clone()).state.heart?;
                Some((s, w, h.centre))
            })
            .expect("a heart in seeds 1..20");
        let i = world.screens.iter().position(|s| !s.mirror && s.visible.contains(centre)).expect("the heart's screen");
        let vp = vp_of(&world, i);
        let mut inc = PixelRenderer::default();
        inc.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let from = w.start_step + HEART_GATHER_STEPS - 30;
        let mut sim = Sim::with_clock(world.clone(), seed, from, clock.clone());
        for step in from..from + 90 {
            sim.advance_to(step);
            inc.draw(&sim.state, 12.0, &mut fb);
            if step % 10 == 0 {
                assert!(fb == fresh(&world, &vp, &sim.state, 12.0), "step {step}: incremental != full");
            }
        }
        // Through the hold's end, the beat switching back and the scatter.
        let from = w.end_step - 30;
        let mut sim = Sim::with_clock(world.clone(), seed, from, clock.clone());
        let mut inc = PixelRenderer::default();
        inc.prepare(&world, &vp);
        for step in from..w.end_step + 30 {
            sim.advance_to(step);
            inc.draw(&sim.state, 12.0, &mut fb);
            if step % 10 == 0 {
                assert!(fb == fresh(&world, &vp, &sim.state, 12.0), "step {step}: incremental != full (hold end / scatter)");
            }
        }
    }
}
