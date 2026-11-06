use crate::config::Config;
use crate::fixtures;
use crate::monitors::MonitorInfo;
use crate::png_out::{overview, write_png};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{Sim, STEP_HZ};
use crate::world::World;
use anyhow::{anyhow, Result};
use std::path::PathBuf;

pub const USAGE: &str = "usage:
  fishlock                      (saver mode; needs XSCREENSAVER_WINDOW)
  fishlock monitors             print monitors, EDID keys and a layout.toml draft
  fishlock render-png [--fixture docked|mobile|tiny] [--seed N] [--secs S] [--renderer pixel|calibrate] [--out DIR]
  fishlock state-hash --fixture NAME --seed N --step S
  fishlock preview [--secs N]   fullscreen windows on every monitor (takes over displays)
  fishlock calibrate [--secs N] alignment grid on every monitor (takes over displays)";

pub fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn layout(args: &[String]) -> Result<(Vec<MonitorInfo>, Config)> {
    match opt(args, "--fixture") {
        Some(n) => fixtures::by_name(&n).ok_or_else(|| anyhow!("unknown fixture {n}")),
        None => live_layout(),
    }
}

/// Read-only RandR query of the running X server (replaced in Task 13).
fn live_layout() -> Result<(Vec<MonitorInfo>, Config)> {
    Err(anyhow!("live monitors not implemented yet; pass --fixture"))
}

pub fn render_png(args: &[String]) -> Result<()> {
    let seed: u64 = opt(args, "--seed").map(|s| s.parse()).transpose()?.unwrap_or(7);
    let secs: f64 = opt(args, "--secs").map(|s| s.parse()).transpose()?.unwrap_or(30.0);
    let renderer = opt(args, "--renderer").unwrap_or_else(|| "pixel".into());
    let out = PathBuf::from(opt(args, "--out").unwrap_or_else(|| "target/render".into()));
    let (monitors, cfg) = layout(args)?;
    let world = World::build(&monitors, &cfg);
    let sim = Sim::new(world.clone(), seed, (secs * STEP_HZ as f64) as u64);
    std::fs::create_dir_all(&out)?;
    let mut frames = Vec::new();
    for (i, s) in world.screens.iter().enumerate() {
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = render::make(&renderer);
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, &mut fb);
        write_png(&out.join(format!("screen{i}.png")), &fb)?;
        frames.push((s.px, fb));
    }
    write_png(&out.join("overview.png"), &overview(&frames, 4))?;
    println!("wrote {} screens + overview.png to {}", frames.len(), out.display());
    Ok(())
}

pub fn state_hash(args: &[String]) -> Result<()> {
    let name = opt(args, "--fixture").ok_or_else(|| anyhow!("--fixture required"))?;
    let (m, c) = fixtures::by_name(&name).ok_or_else(|| anyhow!("unknown fixture {name}"))?;
    let seed: u64 = opt(args, "--seed").ok_or_else(|| anyhow!("--seed required"))?.parse()?;
    let step: u64 = opt(args, "--step").ok_or_else(|| anyhow!("--step required"))?.parse()?;
    println!("{:016x}", Sim::new(World::build(&m, &c), seed, step).state.hash());
    Ok(())
}
