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

/// With `Mode::Off` the saver draws the tank without residents: seed 7, step 900, pinned when phase 05 of the rare
/// visitors began to draw fish and bubbles at 15 Hz. What still ties it to the tank of before the residents is the
/// sim: its `state-hash` did not move in that phase.
#[test]
fn mode_off_is_the_old_tank() {
    let off = Picks { mode: Mode::Off, force: Vec::new() };
    for (fixture, hour, want) in [
        ("docked", 12.0, vec![0x8dd6380605db1c49, 0xbc92bc15bea7365d, 0x807594b84fa74d2f]),
        ("docked", 23.0, vec![0xa8f3bb91c909956d, 0x2aaee6f41be6a151, 0x03844624fc71d005]),
        ("wide-right", 12.0, vec![0xc22cf9e0812f1149, 0xb5a6134efdb3a1e7]),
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
