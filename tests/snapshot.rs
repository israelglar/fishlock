use fishlock::fixtures;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::Sim;
use fishlock::world::World;
use std::fmt::Write;

/// One hash per screen of `fixture` at `hour`, with a header line.
fn section(out: &mut String, fixture: &str, hour: f64) {
    let (m, c) = fixtures::by_name(fixture).unwrap();
    let world = World::build(&m, &c);
    let sim = Sim::new(world.clone(), 7, 900);
    writeln!(out, "# {fixture} hour {hour}").unwrap();
    for s in &world.screens {
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, hour, &mut fb);
        writeln!(out, "{:016x}", fb.hash()).unwrap();
    }
}

#[test]
fn pixel_snapshots() {
    let mut got = String::new();
    section(&mut got, "docked", 12.0);
    section(&mut got, "docked", 23.0);
    section(&mut got, "wide-right", 12.0);
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots");
    let path = format!("{dir}/pixel.txt");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(&path, &got).unwrap();
        let _ = std::fs::remove_file(format!("{dir}/pixel_docked.txt"));
        return;
    }
    let want = std::fs::read_to_string(&path).expect(
        "no snapshot: inspect `render-png --fixture docked --seed 7 --secs 30 --hour 12`, then UPDATE_SNAPSHOTS=1 cargo test --test snapshot",
    );
    assert_eq!(got, want, "pixel output changed; re-inspect PNGs and re-bless if intended");
}
