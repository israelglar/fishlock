use crate::config::Config;
use crate::fixtures;
use crate::monitors::MonitorInfo;
use crate::png_out::{overview, write_png};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{Sim, STEP_HZ};
use crate::world::World;
use anyhow::{anyhow, Context, Result};
use std::path::PathBuf;
use x11rb::connection::Connection as _;

pub const USAGE: &str = "usage:
  fishlock                      (saver mode; needs XSCREENSAVER_WINDOW)
  fishlock monitors             print monitors, EDID keys and a layout.toml draft
  fishlock render-png [--fixture docked|mobile|tiny] [--seed N] [--secs S] [--renderer pixel|calibrate] [--out DIR]
  fishlock state-hash --fixture NAME --seed N --step S
  fishlock preview [--secs N]   fullscreen windows on every monitor (takes over displays)
  fishlock calibrate [--secs N] alignment grid on every monitor (takes over displays)";

/// Value of `--name VALUE`; an error if the flag is the last argument or followed by another flag.
pub fn opt(args: &[String], name: &str) -> Result<Option<String>> {
    match args.iter().position(|a| a == name) {
        None => Ok(None),
        Some(i) => match args.get(i + 1) {
            Some(v) if !v.starts_with("--") => Ok(Some(v.clone())),
            _ => Err(anyhow!("{name} needs a value")),
        },
    }
}

fn parse_opt<T>(args: &[String], name: &str) -> Result<Option<T>>
where
    T: std::str::FromStr,
    T::Err: std::error::Error + Send + Sync + 'static,
{
    opt(args, name)?.map(|s| s.parse::<T>().with_context(|| format!("{name} {s}"))).transpose()
}

fn parse_secs(args: &[String], default: f64) -> Result<f64> {
    let secs = parse_opt::<f64>(args, "--secs")?.unwrap_or(default);
    if !secs.is_finite() || secs < 0.0 {
        return Err(anyhow!("--secs {secs}: must be a finite, non-negative number"));
    }
    Ok(secs)
}

fn layout(args: &[String]) -> Result<(Vec<MonitorInfo>, Config)> {
    match opt(args, "--fixture")? {
        Some(n) => fixtures::by_name(&n).ok_or_else(|| anyhow!("unknown fixture {n}")),
        None => live_layout(),
    }
}

pub fn render_png(args: &[String]) -> Result<()> {
    let seed: u64 = parse_opt(args, "--seed")?.unwrap_or(7);
    let secs = parse_secs(args, 30.0)?;
    let renderer = opt(args, "--renderer")?.unwrap_or_else(|| "pixel".into());
    let out = PathBuf::from(opt(args, "--out")?.unwrap_or_else(|| "target/render".into()));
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
    let name = opt(args, "--fixture")?.ok_or_else(|| anyhow!("--fixture required"))?;
    let (m, c) = fixtures::by_name(&name).ok_or_else(|| anyhow!("unknown fixture {name}"))?;
    let seed: u64 = parse_opt(args, "--seed")?.ok_or_else(|| anyhow!("--seed required"))?;
    let step: u64 = parse_opt(args, "--step")?.ok_or_else(|| anyhow!("--step required"))?;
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
        // A monitor without EDID cannot be matched: comment the whole block out so pasting stays valid TOML.
        let p = if m.edid.is_some() { "" } else { "# " };
        println!();
        match &m.edid {
            Some(_) => {}
            None => println!("# no EDID: cannot be matched, uses fallback"),
        }
        println!("{p}[[screen]]");
        if let Some(k) = &m.edid {
            println!("match = {{ edid = \"{k}\", x_order = {rank} }}");
        }
        println!("{p}origin_mm = [{:.1}, {:.1}]", s.visible.x, s.visible.y);
        println!("{p}size_mm = [{:.1}, {:.1}]", s.visible.w, s.visible.h);
        println!("{p}bezel_mm = [{:.1}, {:.1}, {:.1}, {:.1}]", b[0], b[1], b[2], b[3]);
    }
}

pub fn monitors() -> Result<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let m = crate::monitors::query(&conn, root)?;
    let cfg = match Config::load_default() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("{e:#}").split_whitespace().collect::<Vec<_>>().join(" ");
            println!("# WARNING: layout.toml: {msg}; showing fallback layout");
            Config::default()
        }
    };
    print_layout(&m, &World::build(&m, &cfg), &cfg);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn opt_reads_values_and_rejects_missing_ones() {
        assert_eq!(opt(&a(&["--seed", "3"]), "--seed").unwrap(), Some("3".into()));
        assert_eq!(opt(&a(&[]), "--seed").unwrap(), None);
        assert!(opt(&a(&["--seed"]), "--seed").is_err());
        assert!(opt(&a(&["--seed", "--secs", "1"]), "--seed").is_err());
    }

    #[test]
    fn parse_errors_name_the_flag() {
        let e = parse_opt::<u64>(&a(&["--seed", "abc"]), "--seed").unwrap_err();
        assert!(format!("{e:#}").contains("--seed abc"), "{e:#}");
    }

    #[test]
    fn secs_must_be_finite_and_non_negative() {
        assert_eq!(parse_secs(&a(&["--secs", "2.5"]), 30.0).unwrap(), 2.5);
        assert_eq!(parse_secs(&a(&[]), 30.0).unwrap(), 30.0);
        for bad in ["-1", "NaN", "inf", "x"] {
            assert!(parse_secs(&a(&["--secs", bad]), 30.0).is_err(), "{bad}");
        }
    }

    #[test]
    fn unknown_fixture_is_an_error() {
        assert!(render_png(&a(&["--fixture", "nope"])).is_err());
    }
}
