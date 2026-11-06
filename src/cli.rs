use crate::config::Config;
use crate::fixtures;
use crate::monitors::MonitorInfo;
use crate::png_out::{overview, write_png};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{Sim, STEP_HZ};
use crate::world::World;
use anyhow::{anyhow, Result};
use x11rb::connection::Connection as _;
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

fn live_layout() -> Result<(Vec<MonitorInfo>, Config)> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    Ok((crate::monitors::query(&conn, root)?, Config::load_default()?))
}

pub fn print_layout(monitors: &[MonitorInfo], world: &World, cfg: &Config) {
    for w in crate::world::layout_warnings(monitors, cfg) {
        println!("# WARNING: {w}");
    }
    println!("# Monitors (root px, EDID mm, EDID key):");
    let mut sorted = monitors.to_vec();
    sorted.sort_by_key(|m| (m.x, m.y));
    for m in &sorted {
        println!(
            "#   {}x{}+{}+{}  {}x{} mm  {}",
            m.w_px, m.h_px, m.x, m.y, m.w_mm, m.h_mm, m.edid.as_deref().unwrap_or("<no EDID>")
        );
    }
    println!("# Resolved layout; paste into ~/.config/fishlock/layout.toml and edit:");
    for (i, (m, s)) in sorted.iter().zip(&world.screens).enumerate() {
        let rank = sorted[..i].iter().filter(|o| o.edid == m.edid).count();
        let b = [
            s.visible.x - s.outer.x,
            s.outer.right() - s.visible.right(),
            s.visible.y - s.outer.y,
            s.outer.bottom() - s.visible.bottom(),
        ];
        println!("\n[[screen]]");
        match &m.edid {
            Some(k) => println!("match = {{ edid = \"{k}\", x_order = {rank} }}"),
            None => println!("# no EDID: cannot be matched, uses fallback"),
        }
        println!("origin_mm = [{:.1}, {:.1}]", s.visible.x, s.visible.y);
        println!("size_mm = [{:.1}, {:.1}]", s.visible.w, s.visible.h);
        println!("bezel_mm = [{:.1}, {:.1}, {:.1}, {:.1}]", b[0], b[1], b[2], b[3]);
    }
}

pub fn monitors() -> Result<()> {
    let (m, cfg) = live_layout()?;
    print_layout(&m, &World::build(&m, &cfg), &cfg);
    Ok(())
}
