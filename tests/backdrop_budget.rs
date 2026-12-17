use fishlock::fixtures;
use fishlock::render::pixel::backdrop::{art_px, build};
use fishlock::render::pixel::light::Light;
use fishlock::render::Viewport;
use fishlock::sim::new_scene;
use fishlock::world::World;
use std::time::Instant;

/// Rebuilding the backdrop (on a segment change or a light step) happens while the lock screen
/// is up, so it must not stall a frame: 100 ms on every screen of every fixture, in release.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn backdrop_builds_in_under_100ms_on_every_screen() {
    let light = Light::at(12.0);
    let mut worst = 0.0f64;
    for name in fixtures::ALL {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let state = new_scene(&world, 7, 0);
        for (i, s) in world.screens.iter().enumerate() {
            let vp = Viewport::new(s, s.px.w, s.px.h);
            let t = Instant::now();
            let canvas = build(&state.terrain, &state.scene, state.scene_seed, &vp, art_px(&vp), &light);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            println!("{name}[{i}] {}x{} px, canvas {}x{}: {ms:.1} ms", s.px.w, s.px.h, canvas.w, canvas.h);
            worst = worst.max(ms);
            assert!(ms <= 100.0, "{name}[{i}] took {ms:.1} ms");
        }
    }
    println!("worst: {worst:.1} ms");
}
