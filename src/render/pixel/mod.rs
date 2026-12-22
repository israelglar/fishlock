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
mod visitors;
pub mod ridges;
mod turtle;
mod whale;
#[cfg(test)]
mod testrig;

use self::backdrop::{art_px, build, build_with, Paint};
use self::canvas::Canvas;
use self::light::Light;
use crate::geom::{RectPx, V2};
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::{fear, shark_at, Fish, State, DT};
use crate::world::World;

/// Above this share of the screen, push the whole frame instead of rects.
const FULL_FRAME_RATIO: f64 = 0.4;

/// How many steps ago a fish or vent bubble is drawn as it was: each moves on screen at 15 Hz, half the sim's rate, on its
/// own even or odd steps by `key`, so neighbours do not all change on the same frame.
fn lag(step: u64, key: u64) -> u64 {
    u64::from(step > 0 && step % 2 != key % 2)
}

/// `lag` of fish `i`; none for one that stands still (the cleaner's host in its hold).
fn fish_lag(step: u64, i: usize, f: &Fish) -> u64 {
    if f.vel == V2::ZERO { 0 } else { lag(step, i as u64) }
}

#[derive(Default)]
pub struct PixelRenderer {
    vp: Option<Viewport>,
    art: i32,
    backdrop: Option<Canvas>,
    /// The same without its light shafts, for the shade of a boat: built on the first frame one is out.
    unlit: Option<Canvas>,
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
        let shark = shark_at(&state.scene.visits, &state.terrain, state.local_step);
        let mut spots = Vec::new();
        for (i, f) in state.fish.iter().enumerate() {
            // Place and swim frame of the same step. The place is off for one step when `confine` or a drive changed `vel`.
            let lag = fish_lag(state.local_step, i, f);
            let (x, y) = vp.to_px(f.pos - f.vel * (lag as f64 * DT));
            fish::draw(c, f, fear(shark, f.pos), fish::beat_time(state, i, lag), x / art, y / art, env.light, &depth);
            glow::stalk(c, env, f, x / art, y / art);
            spots.extend(glow::lure(f, x / art, y / art, env.t));
        }
        spots
    }
}

impl Renderer for PixelRenderer {
    fn prepare(&mut self, world: &World, vp: &Viewport) {
        self.views = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect();
        self.art = art_px(vp);
        self.vp = Some(vp.clone());
        // The terrain lives in the State, which `prepare` does not see: `draw` builds the backdrop.
        self.backdrop = None;
        self.unlit = None;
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
            self.unlit = None;
            self.shoals = creatures::shoals(&state.terrain, state.scene_seed);
            self.specks = plankton::build(&self.views, &state.terrain, state.scene_seed);
            self.last_scene = Some((state.segment, state.scene_seed));
        }
        if self.unlit.is_none() && visitors::boat_out(state) {
            self.unlit = Some(build_with(&state.terrain, &state.scene, state.scene_seed, vp, art, light, Paint { shafts: false, ..Paint::ALL }));
        }
        let Some(backdrop) = self.backdrop.as_ref() else { return Vec::new() };
        let mut cur = self.cur.take().unwrap_or_else(|| Canvas::new(0, 0));
        cur.copy_from(backdrop);
        // Cell -> depth for the dynamic things: same mapping as the backdrop.
        if let Some(frame) = frame::Frame::new(&state.terrain, state.scene_seed, vp, art) {
            let env = plants::Env { f: &frame, light, terrain: &state.terrain, t: state.plant_time() };
            if let Some(unlit) = &self.unlit {
                visitors::under_boat(&mut cur, &env, state, unlit);
            }
            visitors::behind_rocks(&mut cur, &env, state);
            creatures::far_fish(&mut cur, &env, &self.shoals);
            elevens::details(&mut cur, &env, state);
            residents::after_details(&mut cur, &env, state);
            visitors::after_details(&mut cur, &env, state);
            jelly::jellies(&mut cur, &env, &state.jellies);
            plants::broad_leaves(&mut cur, &env, &state.plants);
            plants::kelps(&mut cur, &env, &state.plants);
            residents::after_kelps(&mut cur, &env, state);
            events::advent(&mut cur, &env, state);
            creatures::eels(&mut cur, &env, &state.eels);
            residents::after_eels(&mut cur, &env, state);
            plants::anemones(&mut cur, &env, &state.scene.anemones);
            visitors::behind_fish(&mut cur, &env, state);
            let lures = self.fish(&mut cur, state, vp, &env);
            residents::after_fish(&mut cur, &env, state);
            if let Some(crab) = &state.crab {
                creatures::crab(&mut cur, &env, crab, &state.scene, state.time(), state.scene.events.hat);
            }
            residents::after_crab(&mut cur, &env, state);
            visitors::after_crab(&mut cur, &env, state);
            plants::tufts(&mut cur, &env, &state.plants);
            creatures::bubbles(&mut cur, &env, &state.bubbles, state.local_step);
            residents::after_bubbles(&mut cur, &env, state);
            visitors::after_bubbles(&mut cur, &env, state);
            plankton::draw(&mut cur, &env, &self.specks);
            spawning::eggs(&mut cur, &env, state);
            fireworks::fireworks(&mut cur, &env, state);
            glow::glows(&mut cur, &env, &state.scene, &lures);
            events::advent_glows(&mut cur, &env, state);
            elevens::halos(&mut cur, &env, state);
            visitors::halos(&mut cur, &env, state);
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
    use crate::sim::{anchor_window, boat_at, lid_window, Anchor, BoatAt, Detail, Sim, Species, Visit, VisitorKind, SEGMENT_STEPS};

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
        let sim = Sim::new(world.clone(), seed, 0);
        let (mut v, _) = crate::sim::forced_visit(world, &sim.state.terrain, &sim.state.scene, kind, 0.0, 0).unwrap();
        v.left_to_right = left_to_right;
        let mut sim = with_only(sim, v);
        sim.advance_to(step);
        sim
    }

    /// `sim` with `visit` as its scene's only one.
    fn with_only(mut sim: Sim, visit: Visit) -> Sim {
        let mut scene = (*sim.state.scene).clone();
        scene.visits = vec![visit];
        sim.state.scene = std::sync::Arc::new(scene);
        sim
    }

    /// On every docked screen, the incremental renderer equals a fresh full draw through `steps` of a visit of
    /// `kind` that starts at step 0: checked every `stride` steps and at each of the steps `close` to `near`.
    fn incremental_during_visit(kind: crate::sim::VisitorKind, left_to_right: bool, hour: f64, steps: std::ops::Range<u64>, stride: u64, near: u64, close: u64) {
        let world = world_of("docked");
        // Seed 3 has no free floor for a bottle.
        let seed = if kind == crate::sim::VisitorKind::Bottle { 11 } else { 3 };
        let visit = with_visit(&world, seed, 0, kind, left_to_right).state.scene.visits[0].clone();
        incremental_with(&world, seed, &visit, hour, steps, stride, near, close);
    }

    /// `incremental_during_visit` for a visit made by hand.
    #[allow(clippy::too_many_arguments)]
    fn incremental_with(world: &World, seed: u64, visit: &Visit, hour: f64, steps: std::ops::Range<u64>, stride: u64, near: u64, close: u64) {
        let (kind, left_to_right) = (visit.kind, visit.left_to_right);
        for i in 0..world.screens.len() {
            let vp = vp_of(world, i);
            let mut inc = PixelRenderer::default();
            inc.prepare(world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = with_only(Sim::new(world.clone(), seed, 0), visit.clone());
            for step in steps.clone() {
                sim.advance_to(step);
                inc.draw(&sim.state, hour, &mut fb);
                if step % stride == 0 || step.abs_diff(near) <= close {
                    assert!(fb == fresh(world, &vp, &sim.state, hour), "{kind:?} ltr {left_to_right} screen {i} step {step} hour {hour}: incremental != full");
                }
            }
        }
    }

    /// While a whale or a turtle crosses, the incremental renderer still equals a fresh full draw.
    #[test]
    fn incremental_frames_equal_full_redraws_during_a_visit() {
        use crate::sim::VisitorKind::{Turtle, Whale};
        for (kind, ltr, hour) in [(Whale, true, 12.0), (Whale, false, 23.0), (Turtle, true, 12.0), (Turtle, false, 23.0)] {
            incremental_during_visit(kind, ltr, hour, 600..900, 10, 890, 9);
        }
    }

    #[test]
    fn incremental_frames_equal_full_redraws_during_a_manta_left_to_right() {
        for hour in [12.0, 23.0] {
            incremental_during_visit(crate::sim::VisitorKind::Manta, true, hour, 600..900, 10, 890, 9);
        }
    }

    #[test]
    fn incremental_frames_equal_full_redraws_during_a_manta_right_to_left() {
        for hour in [12.0, 23.0] {
            incremental_during_visit(crate::sim::VisitorKind::Manta, false, hour, 600..900, 10, 890, 9);
        }
    }

    /// The whole crossing and the line of bubbles until it has faded, 72 steps.
    #[test]
    fn incremental_frames_equal_full_redraws_during_a_swordfish() {
        for (ltr, hour) in [(true, 12.0), (false, 23.0)] {
            incremental_during_visit(crate::sim::VisitorKind::Swordfish, ltr, hour, 0..80, 3, 72, 2);
        }
    }

    #[test]
    fn incremental_frames_equal_full_redraws_as_the_bottle_lands() {
        use crate::sim::VisitorKind::Bottle;
        let world = world_of("docked");
        let sim = with_visit(&world, 11, 0, Bottle, true);
        let lands = sim.state.scene.visits[0].moving_steps(&sim.state.terrain);
        for hour in [12.0, 23.0] {
            incremental_during_visit(Bottle, true, hour, lands - 60..lands + 61, 10, lands, 3);
        }
    }

    /// As the shark crosses from one external to the other.
    #[test]
    fn incremental_frames_equal_full_redraws_as_the_shark_crosses() {
        let world = world_of("docked");
        for (ltr, hour) in [(true, 12.0), (false, 23.0)] {
            let sim = with_visit(&world, 3, 0, VisitorKind::Shark, ltr);
            let visit = sim.state.scene.visits[0].clone();
            let past = |x: f64| if ltr { x >= middle_of(&world, 0) } else { x <= middle_of(&world, 1) };
            let from = (0..visit.steps(&sim.state.terrain))
                .find(|&k| shark_at(std::slice::from_ref(&visit), &sim.state.terrain, k).is_some_and(|p| past(p.x)))
                .expect("the shark passes");
            incremental_with(&world, 3, &visit, hour, from..from + 300, 10, from, 2);
        }
    }

    /// The diver's lid going up, with its first glints, and coming down again.
    #[test]
    fn incremental_frames_equal_full_redraws_as_the_divers_lid_opens_and_closes() {
        let world = world_of("docked");
        // A diver cannot be mirrored: each way is a seed that schedules one.
        for (seed, ltr) in [(24, true), (60, false)] {
            let sim = Sim::new(world.clone(), seed, 0);
            let mut visit = sim.state.scene.visits.iter().find(|v| v.kind == VisitorKind::Diver).expect("a diver").clone();
            assert_eq!(visit.left_to_right, ltr, "seed {seed}");
            visit.start_step = 0;
            let (opens, shuts) = lid_window(&visit, &sim.state.terrain).expect("he opens the chest");
            for hour in [12.0, 23.0] {
                for near in [opens, shuts] {
                    incremental_with(&world, seed, &visit, hour, near - 30..near + 30, 10, near, 18);
                }
            }
        }
    }

    #[test]
    fn the_shark_shows_on_both_docked_externals_and_never_on_the_laptop() {
        let world = world_of("docked");
        for ltr in [true, false] {
            let mut sim = with_visit(&world, 3, 0, VisitorKind::Shark, ltr);
            let visit = sim.state.scene.visits[0].clone();
            let mut most = [0usize; 2];
            for step in (0..visit.steps(&sim.state.terrain)).step_by(20) {
                sim.advance_to(step);
                // Its body alone: a pufferfish swelling near it would count too.
                let mut st = sim.state.clone();
                st.fish.clear();
                for (i, most) in most.iter_mut().enumerate() {
                    *most = (*most).max(changed_by(&world, &vp_of(&world, i), &st, &visit, 0).len());
                }
                assert!(changed_by(&world, &vp_of(&world, 2), &st, &visit, 0).is_empty(), "ltr {ltr}: something on the laptop at step {step}");
            }
            assert!(most.iter().all(|&m| m > 50_000), "ltr {ltr}: at most {most:?} device pixels on the externals");
        }
    }

    /// The middle of docked's screen `i`, mm.
    fn middle_of(world: &World, i: usize) -> f64 {
        let v = world.screens[i].visible;
        v.x + v.w / 2.0
    }

    /// A boat that starts at step 0 on docked, seed 3: it passes, or anchors with its anchor over column `anchor`.
    fn boat_visit(world: &World, left_to_right: bool, anchor: Option<f64>) -> Visit {
        let mut v = with_visit(world, 3, 0, VisitorKind::Boat, left_to_right).state.scene.visits[0].clone();
        v.detail = Detail::Boat { anchor: anchor.map(|x| Anchor { x, stay: 900 }) };
        v
    }

    /// The first step of a boat's visit at which `what` holds.
    fn boat_step(world: &World, visit: &Visit, what: impl Fn(&BoatAt) -> bool) -> u64 {
        let terrain = Sim::new(world.clone(), 3, 0).state.terrain;
        (0..SEGMENT_STEPS).find(|&k| boat_at(visit, &terrain, k).is_some_and(|b| what(&b))).expect("the boat does it")
    }

    /// From over the right external, across the bezel, onto the left one.
    #[test]
    fn incremental_frames_equal_full_redraws_as_a_boat_passes_right_to_left() {
        let world = world_of("docked");
        let visit = boat_visit(&world, false, None);
        let from = boat_step(&world, &visit, |b| b.x < middle_of(&world, 1) - 90.0);
        incremental_with(&world, 3, &visit, 12.0, from..from + 300, 10, from, 2);
    }

    #[test]
    fn incremental_frames_equal_full_redraws_as_the_anchor_lands() {
        let world = world_of("docked");
        for (ltr, hour) in [(true, 12.0), (false, 23.0)] {
            let visit = boat_visit(&world, ltr, Some(middle_of(&world, 2)));
            let lands = boat_step(&world, &visit, |b| b.landed.is_some());
            incremental_with(&world, 3, &visit, hour, lands - 90..lands + 60, 10, lands, 3);
        }
    }

    /// The anchor comes home and the boat gets under way.
    #[test]
    fn incremental_frames_equal_full_redraws_as_the_boat_pulls_away() {
        let world = world_of("docked");
        for (ltr, hour) in [(true, 12.0), (false, 23.0)] {
            let visit = boat_visit(&world, ltr, Some(middle_of(&world, 2)));
            let terrain = Sim::new(world.clone(), 3, 0).state.terrain;
            let (_, home) = anchor_window(&visit, &terrain).expect("it anchors");
            incremental_with(&world, 3, &visit, hour, home - 30..home + 120, 10, home, 3);
        }
    }

    /// All three dolphins' first dive, until its last bubbles are gone or the second dive is under way.
    #[test]
    fn incremental_frames_equal_full_redraws_during_the_first_dive() {
        let world = world_of("docked");
        for (ltr, hour) in [(true, 12.0), (false, 23.0)] {
            let mut visit = with_visit(&world, 3, 0, VisitorKind::Dolphins, ltr).state.scene.visits[0].clone();
            let Detail::Dolphins { mut cx } = visit.detail else { panic!("not a pod") };
            if !ltr {
                cx.reverse();
                visit.detail = Detail::Dolphins { cx };
            }
            incremental_with(&world, 3, &visit, hour, 0..260, 7, 0, 2);
        }
    }

    /// The boat's shade dims the water by less than this, summed over the three channels; its hull and foam differ
    /// from the water by far more.
    const FAR_APART: u32 = 80;

    /// The device pixels of `vp` that `visit` changes at noon by more than `by` (summed over the channels).
    fn changed_by(world: &World, vp: &Viewport, state: &State, visit: &Visit, by: u32) -> Vec<(i32, i32)> {
        let (mut none, mut with) = (state.clone(), state.clone());
        let mut scene = (*state.scene).clone();
        scene.visits.clear();
        none.scene = std::sync::Arc::new(scene.clone());
        scene.visits = vec![visit.clone()];
        with.scene = std::sync::Arc::new(scene);
        let (a, b) = (fresh(world, vp, &none, 12.0), fresh(world, vp, &with, 12.0));
        let apart = |p: u32, q: u32| [16, 8, 0].iter().map(|s| (p >> s & 255).abs_diff(q >> s & 255)).sum::<u32>();
        (0..a.h).flat_map(|y| (0..a.w).map(move |x| (x, y))).filter(|&(x, y)| apart(a.get(x, y), b.get(x, y)) > by).collect()
    }

    #[test]
    fn the_boats_hull_shows_on_both_docked_externals_and_never_on_the_laptop() {
        let world = world_of("docked");
        let visit = boat_visit(&world, true, None);
        for i in 0..2 {
            let step = boat_step(&world, &visit, |b| b.x >= middle_of(&world, i));
            let sim = Sim::new(world.clone(), 3, step);
            let hull = changed_by(&world, &vp_of(&world, i), &sim.state, &visit, FAR_APART).len();
            assert!(hull > 40_000, "external {i}: {hull} device pixels of hull");
            assert!(changed_by(&world, &vp_of(&world, 2), &sim.state, &visit, 0).is_empty(), "something on the laptop at step {step}");
        }
    }

    #[test]
    fn the_anchor_lies_on_the_laptops_floor_under_its_chain_on_the_external_above() {
        let world = world_of("docked");
        let column = middle_of(&world, 2);
        let visit = boat_visit(&world, true, Some(column));
        // While the sand is up.
        let step = boat_step(&world, &visit, |b| b.landed.is_some()) + 10;
        let mut sim = Sim::new(world.clone(), 3, step);
        sim.state.fish.clear();
        sim.state.plants.clear();
        sim.state.jellies.clear();
        let laptop = changed_by(&world, &vp_of(&world, 2), &sim.state, &visit, 0).len();
        // 11 x 13 cells are over 8 000 device pixels on the laptop, and the chain above it as many again.
        assert!(laptop > 8_000, "the anchor on the laptop: {laptop} device pixels");
        let vp = vp_of(&world, 1);
        // Under the boat's shade, which ends 300 mm down, only the chain is left: two cells wide, unbroken, no sand.
        let deep = vp.to_px(V2::new(column, 293.0)).1.ceil() as i32;
        assert!(deep < vp.h - 60, "the external ends at its row {}", vp.h);
        let chain: Vec<(i32, i32)> = changed_by(&world, &vp, &sim.state, &visit, 0).into_iter().filter(|p| p.1 >= deep).collect();
        let x = vp.to_px(V2::new(column, 0.0)).0;
        let cell = f64::from(art_px(&vp));
        for y in deep..vp.h {
            assert!(chain.iter().any(|p| p.1 == y), "no chain in row {y}");
        }
        assert!(chain.iter().all(|p| (f64::from(p.0) - x).abs() <= 2.0 * cell), "something beside the chain");
    }

    #[test]
    fn the_pod_shows_on_both_docked_externals_and_never_on_the_laptop() {
        let world = world_of("docked");
        let mut sim = with_visit(&world, 3, 0, VisitorKind::Dolphins, true);
        let visit = sim.state.scene.visits[0].clone();
        let mut most = [0usize; 2];
        for step in (0..visit.steps(&sim.state.terrain)).step_by(20) {
            sim.advance_to(step);
            for (i, most) in most.iter_mut().enumerate() {
                *most = (*most).max(changed_by(&world, &vp_of(&world, i), &sim.state, &visit, 0).len());
            }
            assert!(changed_by(&world, &vp_of(&world, 2), &sim.state, &visit, 0).is_empty(), "something on the laptop at step {step}");
        }
        // A dolphin is over 10 000 device pixels on an external; bubbles and splashes alone are far fewer.
        assert!(most.iter().all(|&m| m > 20_000), "at most {most:?} device pixels on the externals");
    }

    /// A boat with its shade in the middle of docked's first external, and a renderer of that screen.
    fn boat_over_the_first_external(left_to_right: bool) -> (World, Viewport, Sim, PixelRenderer) {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut sim = with_visit(&world, 3, 0, crate::sim::VisitorKind::Boat, left_to_right);
        let mut scene = (*sim.state.scene).clone();
        // One that passes, so that it moves in every frame.
        scene.visits[0].detail = crate::sim::Detail::Boat { anchor: None };
        let mid = vp.screen.visible.x + vp.screen.visible.w / 2.0;
        let x_at = |k: u64| crate::sim::boat_at(&scene.visits[0], &sim.state.terrain, k).map(|b| b.x);
        let step = (0..SEGMENT_STEPS).find(|&k| x_at(k).is_some_and(|x| (x - mid).abs() < 2.0)).expect("the boat passes");
        sim.state.scene = std::sync::Arc::new(scene);
        sim.advance_to(step);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        (world, vp, sim, r)
    }

    #[test]
    fn the_shade_backdrop_is_built_once_per_light_and_only_for_a_boat() {
        let (world, vp, mut sim, mut r) = boat_over_the_first_external(true);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut none = sim.state.clone();
        none.scene = std::sync::Arc::new(crate::sim::Scene { visits: Vec::new(), ..(*none.scene).clone() });
        r.draw(&none, 17.0, &mut fb);
        assert!(r.unlit.is_none(), "built without a boat");
        r.draw(&sim.state, 17.0, &mut fb);
        // A mark in a corner lasts exactly as long as this backdrop does.
        const MARK: u32 = 0x123456;
        let unlit = r.unlit.as_mut().expect("not built under a boat");
        let corner = (unlit.w - 1, unlit.h - 1);
        assert_ne!(unlit.get(corner.0, corner.1), MARK);
        unlit.put(corner.0, corner.1, light::hex(MARK));
        let marked = |r: &PixelRenderer| r.unlit.as_ref().map(|c| c.get(corner.0, corner.1) == MARK);
        sim.advance_to(sim.state.local_step + 1);
        r.draw(&sim.state, 17.0, &mut fb);
        assert_eq!(marked(&r), Some(true), "built again for the next frame");
        r.draw(&sim.state, 17.05, &mut fb);
        assert_eq!(marked(&r), Some(false), "kept across a light change");
        r.draw(&none, 17.1, &mut fb);
        assert!(r.unlit.is_none(), "kept across a light change after the boat");
        r.draw(&sim.state, 17.1, &mut fb);
        r.prepare(&world, &vp);
        assert!(r.unlit.is_none(), "kept by prepare");
    }

    #[test]
    fn the_shade_drawn_incrementally_equals_a_fresh_draw_across_a_light_change() {
        for ltr in [true, false] {
            let (world, vp, mut sim, mut inc) = boat_over_the_first_external(ltr);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let from = sim.state.local_step;
            for k in 0..40u64 {
                sim.advance_to(from + k);
                let hour = if k < 20 { 17.0 } else { 17.05 };
                inc.draw(&sim.state, hour, &mut fb);
                if k % 5 == 0 || k.abs_diff(20) <= 1 || k == 39 {
                    assert!(fb == fresh(&world, &vp, &sim.state, hour), "ltr {ltr} frame {k}: incremental != full");
                }
            }
        }
    }

    /// How many device pixels of `vp` differ between `state` with no visit and with `visit` alone.
    fn visit_pixels(world: &World, vp: &Viewport, state: &State, visit: &crate::sim::Visit) -> usize {
        let (mut a, mut b) = (state.clone(), state.clone());
        let mut scene = (*state.scene).clone();
        scene.visits.clear();
        a.scene = std::sync::Arc::new(scene.clone());
        scene.visits = vec![visit.clone()];
        b.scene = std::sync::Arc::new(scene);
        let (fa, fb) = (fresh(world, vp, &a, 12.0), fresh(world, vp, &b, 12.0));
        (0..fa.h).flat_map(|y| (0..fa.w).map(move |x| (x, y))).filter(|&(x, y)| fa.get(x, y) != fb.get(x, y)).count()
    }

    /// Every kind that crosses is seen whole on both docked externals at some point of its crossing.
    #[test]
    fn visitors_appear_on_both_docked_externals() {
        use crate::sim::VisitorKind::{Manta, Swordfish, Turtle, Whale};
        let world = world_of("docked");
        for kind in [Whale, Turtle, Manta, Swordfish] {
            for i in [0usize, 1] {
                let vp = vp_of(&world, i);
                let mut most = 0usize;
                for k in 0..=40 {
                    let mut sim = Sim::new(world.clone(), 3, 0);
                    let (v, step) = crate::sim::forced_visit(&world, &sim.state.terrain, &sim.state.scene, kind, f64::from(k) / 40.0, 0).unwrap();
                    sim.advance_to(step);
                    let differ = visit_pixels(&world, &vp, &sim.state, &v);
                    most = most.max(differ);
                }
                // A whole whale is about 210 000 device pixels on an external, a turtle 30 000, a manta 28 000, a
                // swordfish 22 000.
                let need = match kind {
                    Whale => 150_000,
                    Turtle => 12_000,
                    Manta => 21_000,
                    _ => 16_000,
                };
                assert!(most > need, "{kind:?} on external {i}: at most {most} device pixels differ");
            }
        }
    }

    /// A bottle over the middle of each docked screen is seen, once it lies, on the screen its floor is on and on
    /// no other: the external above the laptop shares its columns.
    #[test]
    fn a_lying_bottle_is_seen_on_the_screen_of_its_floor_only() {
        use crate::sim::{bottle_at, VisitorKind::Bottle};
        let world = world_of("docked");
        let mut sim = Sim::new(world.clone(), 11, 0);
        let (mut visit, _) = crate::sim::forced_visit(&world, &sim.state.terrain, &sim.state.scene, Bottle, 0.0, 0).unwrap();
        sim.advance_to(3000);
        let mut shared = false;
        for s in &world.screens {
            let x = s.visible.x + s.visible.w / 2.0;
            visit.detail = Detail::Bottle { x };
            let at = bottle_at(&visit, &sim.state.terrain, sim.state.local_step).unwrap();
            assert!(at.lying, "still sinking at column {x}");
            shared |= world.screens.iter().filter(|o| (o.visible.x..o.visible.right()).contains(&x)).count() > 1;
            for (i, o) in world.screens.iter().enumerate() {
                let own = o.visible.contains(V2::new(x, at.pos.y - 1.0));
                let differ = visit_pixels(&world, &vp_of(&world, i), &sim.state, &visit);
                if own {
                    // 16 x 6 cells are over 3 000 device pixels on an external; tufts may stand in front of some.
                    assert!(differ > 1_500, "column {x}: the bottle is not seen on screen {i}: {differ}");
                } else {
                    assert_eq!(differ, 0, "column {x}: the bottle shows on screen {i}");
                }
            }
        }
        assert!(shared, "no column is shared by two screens");
    }

    /// The puffer swells 234 and 182 mm from the shark, and only for a shark.
    #[test]
    fn a_pufferfish_puffs_up_by_its_distance_from_the_shark() {
        use super::events::tests::{canvas, differing};
        let world = world_of("docked");
        let mut st = Sim::new(world.clone(), 3, 0).state;
        let (visit, step) = crate::sim::forced_visit(&world, &st.terrain, &st.scene, VisitorKind::Shark, 0.3, 0).unwrap();
        st.local_step = step;
        st.plants.clear();
        st.jellies.clear();
        st.bubbles.clear();
        let shark = shark_at(std::slice::from_ref(&visit), &st.terrain, step).expect("crossing");
        // Rows of a puffer `d` mm beside the shark, on whichever side is further from the screen's edge.
        let view = world.screens[0].visible;
        assert!(view.contains(shark), "the shark at {shark:?} is not on the first external");
        let side = if shark.x < middle_of(&world, 0) { 1.0 } else { -1.0 };
        let rows = |d: f64, kind: Option<VisitorKind>| {
            let mut st = st.clone();
            let mut scene = (*st.scene).clone();
            scene.visits = kind.map(|kind| Visit { kind, ..visit.clone() }).into_iter().collect();
            st.scene = std::sync::Arc::new(scene);
            st.fish.clear();
            let without = canvas(&world, 0, &st, 12.0);
            st.fish = vec![Fish::new(Species::Puffer, shark + V2::new(side * d, 0.0), V2::new(1.0, 0.0))];
            let ys: Vec<i32> = differing(&canvas(&world, 0, &st, 12.0), &without).iter().map(|c| c.1).collect();
            ys.iter().max().expect("a puffer") - ys.iter().min().expect("a puffer") + 1
        };
        let sizes = [235.0, 233.0, 183.0, 181.0].map(|d| rows(d, Some(VisitorKind::Shark)));
        // The round one is 21 rows and a spine above and below.
        assert_eq!(sizes, [13, 17, 17, 23]);
        assert_eq!([rows(181.0, None), rows(181.0, Some(VisitorKind::Whale))], [13, 13], "puffed without a shark");
    }

    /// The whale is the furthest thing there is: a jelly at the same place is seen in front of it.
    #[test]
    fn a_jelly_is_drawn_over_the_whale() {
        use crate::sim::VisitorKind::Whale;
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut sim = Sim::new(world.clone(), 3, 0);
        let (v, step) = crate::sim::forced_visit(&world, &sim.state.terrain, &sim.state.scene, Whale, 0.3, 0).unwrap();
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

    /// A tank whose only fish are tetras swimming right in open water, the `n`th 40 mm under the one before.
    fn tetras(world: &World, vp: &Viewport, n: usize) -> Sim {
        let mut sim = Sim::new(world.clone(), 3, 0);
        let v = vp.screen.visible;
        sim.state.fish = (0..n).map(|i| Fish::new(Species::Tetra, V2::new(v.x + 150.0, v.y + 60.0 + 40.0 * i as f64), V2::new(30.0, 0.0))).collect();
        sim
    }

    /// Only the fish of `state`, as the renderer draws them.
    fn fish_canvas(world: &World, vp: &Viewport, state: &State) -> Canvas {
        let mut r = PixelRenderer::default();
        r.prepare(world, vp);
        plants::tests::with_env(state, vp, |c, e| {
            r.fish(c, state, vp, e);
            c.clone()
        })
    }

    /// `f` alone, drawn at its `pos` with its tail at `time`.
    fn fish_at_pos(vp: &Viewport, state: &State, f: &Fish, time: f64) -> Canvas {
        let art = f64::from(art_px(vp));
        let (x, y) = vp.to_px(f.pos);
        plants::tests::with_env(state, vp, |c, e| {
            fish::draw(c, f, 0.0, time, x / art, y / art, e.light, &|cy| e.f.t(e.f.row_y(cy)));
            c.clone()
        })
    }

    /// Moved by the sim, a fish is drawn where it is on its own steps and where it was on the others.
    #[test]
    fn a_fish_moves_every_other_step() {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut sim = tetras(&world, &vp, 1);
        let mut want = fish_at_pos(&vp, &sim.state, &sim.state.fish[0], 0.0);
        let mut moves = 0;
        for step in 1..=60 {
            sim.advance_to(step);
            let f = &sim.state.fish[0];
            assert_eq!(f.facing, 1.0, "step {step}: it turned");
            if step % 2 == 0 {
                let now = fish_at_pos(&vp, &sim.state, f, sim.state.time());
                moves += usize::from(!now.diff(&want).is_empty());
                want = now;
            }
            assert!(fish_canvas(&world, &vp, &sim.state).diff(&want).is_empty(), "step {step}");
        }
        assert!(moves >= 20, "{moves} moves in 60 steps");
    }

    #[test]
    fn neighbouring_fish_never_change_on_the_same_step() {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut sim = tetras(&world, &vp, 2);
        let mut before = fish_canvas(&world, &vp, &sim.state);
        let mut moves = [0; 2];
        for step in 1..=60 {
            sim.advance_to(step);
            let row = |i: usize| vp.to_px(sim.state.fish[i].pos).1 / f64::from(art_px(&vp));
            let middle = (row(0) + row(1)) / 2.0;
            let now = fish_canvas(&world, &vp, &sim.state);
            let rects = now.diff(&before);
            let upper = rects.iter().any(|r| f64::from(r.y) < middle);
            let lower = rects.iter().any(|r| f64::from(r.y + r.h) > middle);
            assert!(!(upper && lower), "step {step}: both changed");
            moves[0] += usize::from(upper);
            moves[1] += usize::from(lower);
            before = now;
        }
        assert!(moves.iter().all(|&n| n >= 20), "{moves:?} moves in 60 steps");
    }

    #[test]
    fn a_standing_fish_is_drawn_at_its_place_on_every_step() {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut sim = tetras(&world, &vp, 1);
        sim.state.fish[0].vel = V2::ZERO;
        for step in [0, 1, 900, 901] {
            sim.state.local_step = step;
            let want = fish_at_pos(&vp, &sim.state, &sim.state.fish[0], sim.state.time());
            assert!(fish_canvas(&world, &vp, &sim.state).diff(&want).is_empty(), "step {step}");
        }
    }

    #[test]
    fn the_first_two_steps_of_a_scene_draw() {
        let world = world_of("docked");
        for i in 0..world.screens.len() {
            let vp = vp_of(&world, i);
            for step in [0, 1] {
                fresh(&world, &vp, &Sim::new(world.clone(), 7, step).state, 12.0);
            }
        }
    }

    /// From a heart's gather through its hold to the scatter, no fish's swim clock runs backwards: the beat is slower
    /// in the hold, so a whole step taken off it every other step would.
    #[test]
    fn the_swim_clock_never_goes_backwards_through_a_heart() {
        use crate::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
        use crate::sim::HEART_GATHER_STEPS;
        let world = world_of("docked");
        let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        let (mut sim, w) = (1..20u64)
            .find_map(|s| {
                let w = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart?;
                let sim = Sim::with_clock(world.clone(), s, w.start_step, clock.clone());
                sim.state.heart.is_some().then_some((sim, w))
            })
            .expect("a heart in seeds 1..20");
        let fish: Vec<usize> = sim.state.heart.iter().flat_map(|h| h.spots.iter().map(|s| s.0)).collect();
        assert!(fish.iter().any(|i| i % 2 == 0) && fish.iter().any(|i| i % 2 == 1), "one parity only: {fish:?}");
        let mut before = vec![0.0; fish.len()];
        for step in w.start_step + HEART_GATHER_STEPS - 5..w.end_step + 5 {
            sim.advance_to(step);
            for (&i, before) in fish.iter().zip(&mut before) {
                let now = fish::beat_time(&sim.state, i, fish_lag(step, i, &sim.state.fish[i]));
                assert!(now >= *before, "step {step}, fish {i}: {before} then {now}");
                *before = now;
            }
        }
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
