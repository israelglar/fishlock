use fishlock::calendar::LocalClock;
use fishlock::fixtures;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::{Mode, Picks, Sim};
use fishlock::world::World;
use std::fmt::Write;

/// One hash per screen of `fixture` at `hour`, with a header line.
fn section(out: &mut String, fixture: &str, hour: f64) {
    let (m, c) = fixtures::by_name(fixture).unwrap();
    let world = World::build(&m, &c);
    writeln!(out, "# {fixture} hour {hour}").unwrap();
    for h in hashes(&world, &Sim::new(world.clone(), 7, 900), hour) {
        writeln!(out, "{h:016x}").unwrap();
    }
}

/// Every screen's framebuffer hash of `sim` at `hour`, drawn by a fresh renderer.
fn hashes(world: &World, sim: &Sim, hour: f64) -> Vec<u64> {
    world
        .screens
        .iter()
        .map(|s| {
            let vp = Viewport::new(s, s.px.w, s.px.h);
            let mut r = PixelRenderer::default();
            r.prepare(world, &vp);
            let mut fb = Framebuffer::new(s.px.w, s.px.h);
            r.draw(&sim.state, hour, &mut fb);
            fb.hash()
        })
        .collect()
}

/// With `Mode::Off` the saver draws exactly the tank of before the residents: these are `tests/snapshots/pixel.txt`
/// at HEAD 39cba27 (phase 04 of the calendar plan), seed 7, step 900.
#[test]
fn mode_off_is_the_old_tank() {
    let off = Picks { mode: Mode::Off, force: Vec::new() };
    for (fixture, hour, want) in [
        ("docked", 12.0, vec![0x85d24614fcb6724d, 0xdfff3e69eaebb11d, 0xaa0bf92ae9c7c00e]),
        ("docked", 23.0, vec![0xad405d01a57cf0fd, 0x33dbc52fe34d779d, 0x554c5befe89fb90e]),
        ("wide-right", 12.0, vec![0xb552706834e0420d, 0xef8e54ce312d620f]),
    ] {
        let (m, c) = fixtures::by_name(fixture).unwrap();
        let world = World::build(&m, &c);
        let sim = Sim::with_residents(world.clone(), 7, 900, LocalClock::none(), off.clone());
        let got = hashes(&world, &sim, hour);
        assert_eq!(got, want, "{fixture} hour {hour}: {}", got.iter().map(|h| format!("{h:016x}")).collect::<Vec<_>>().join(" "));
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
        return;
    }
    let want = std::fs::read_to_string(&path).expect(
        "no snapshot: inspect `render-png --fixture docked --seed 7 --secs 30 --hour 12`, then UPDATE_SNAPSHOTS=1 cargo test --test snapshot",
    );
    assert_eq!(got, want, "pixel output changed; re-inspect PNGs and re-bless if intended");
}
