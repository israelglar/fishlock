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
  fishlock [-root]              (saver mode; needs XSCREENSAVER_WINDOW)
  fishlock monitors             print monitors, EDID keys and a layout.toml profile draft
  fishlock render-png [--fixture NAME] [--seed N] [--secs S] [--renderer pixel|calibrate] [--out DIR]
  fishlock state-hash --fixture NAME --seed N --step S
  fishlock preview [--secs N]   fullscreen windows on every monitor (takes over displays)
  fishlock calibrate [--secs N] alignment grid on every monitor (takes over displays)
  fishlock smoke [--secs N]     savers on invisible windows, prints CPU use (invisible; safe to run)
  fixtures (NAME): docked, mobile, tiny, wide-right, wide-left, row3, wide-only";

/// True when invoked as a screen saver: no arguments, or the xscreensaver-style
/// `-root` that xsecurelock's saver_multiplex passes.
pub fn is_saver_invocation(args: &[String]) -> bool {
    matches!(args, []) || matches!(args, [a] if a == "-root")
}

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
    opt(args, name)?
        .map(|s| s.parse::<T>().with_context(|| format!("{name} {s}")))
        .transpose()
}

fn parse_secs(args: &[String], default: f64) -> Result<f64> {
    let secs = parse_opt::<f64>(args, "--secs")?.unwrap_or(default);
    if !secs.is_finite() || secs < 0.0 {
        return Err(anyhow!(
            "--secs {secs}: must be a finite, non-negative number"
        ));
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
    println!(
        "wrote {} screens + overview.png to {}",
        frames.len(),
        out.display()
    );
    Ok(())
}

pub fn state_hash(args: &[String]) -> Result<()> {
    let name = opt(args, "--fixture")?.ok_or_else(|| anyhow!("--fixture required"))?;
    let (m, c) = fixtures::by_name(&name).ok_or_else(|| anyhow!("unknown fixture {name}"))?;
    let seed: u64 = parse_opt(args, "--seed")?.ok_or_else(|| anyhow!("--seed required"))?;
    let step: u64 = parse_opt(args, "--step")?.ok_or_else(|| anyhow!("--step required"))?;
    println!(
        "{:016x}",
        Sim::new(World::build(&m, &c), seed, step).state.hash()
    );
    Ok(())
}

fn live_layout() -> Result<(Vec<MonitorInfo>, Config)> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    Ok((
        crate::monitors::query(&conn, root)?,
        Config::load_default()?,
    ))
}

/// The `monitors` report as text: monitors, how they were placed, refused profiles, and a
/// pasteable profile. Built as a string so tests can parse the block back.
fn layout_text(monitors: &[MonitorInfo], cfg: &Config) -> String {
    use std::fmt::Write as _;
    let mut sorted = monitors.to_vec();
    sorted.sort_by_key(|m| (m.x, m.y));
    let placement = crate::layout::place(&sorted, cfg);
    let mut o = String::new();
    let _ = writeln!(o, "# Monitors (root px, EDID mm, EDID key):");
    for m in &sorted {
        let _ = writeln!(
            o,
            "#   {}x{}+{}+{}  {}x{} mm  {}",
            m.w_px,
            m.h_px,
            m.x,
            m.y,
            m.w_mm,
            m.h_mm,
            m.edid.as_deref().unwrap_or("<no EDID>")
        );
    }
    let _ = writeln!(o, "# Layout: {}", placement.source);
    for (name, why) in &placement.rejected {
        let _ = writeln!(o, "# Profile \"{name}\" not used: {why}");
    }
    // A profile must name every monitor by EDID and cannot hold a mirror, so such a setup can
    // never be matched: comment the block out so pasting it stays valid TOML.
    let never = if sorted.iter().any(|m| m.edid.is_none()) {
        Some("a monitor has no EDID, so no profile can match this setup")
    } else if placement.screens.iter().any(|s| s.mirror) {
        Some("a mirrored screen cannot be matched by a profile")
    } else {
        None
    };
    let p = if never.is_some() { "# " } else { "" };
    let _ = writeln!(o, "# Resolved layout; paste into ~/.config/fishlock/layout.toml and edit:");
    if let Some(why) = never {
        let _ = writeln!(o, "# Not usable as a profile: {why}.");
    }
    let _ = writeln!(o, "\n{p}[[layout]]\n{p}name = \"my-desk\"");
    for (i, (m, s)) in sorted.iter().zip(&placement.screens).enumerate() {
        let rank = sorted[..i].iter().filter(|o| o.edid == m.edid).count();
        let [l, r, t, b] = s.bezel;
        let _ = writeln!(o, "\n{p}[[layout.screen]]");
        if let Some(k) = &m.edid {
            let _ = writeln!(o, "{p}match = {{ edid = \"{k}\", x_order = {rank} }}");
        }
        let _ = writeln!(o, "{p}origin_mm = [{:.1}, {:.1}]", s.visible.x, s.visible.y);
        let _ = writeln!(o, "{p}size_mm = [{:.1}, {:.1}]", s.visible.w, s.visible.h);
        let _ = writeln!(o, "{p}bezel_mm = [{l:.1}, {r:.1}, {t:.1}, {b:.1}]");
    }
    o
}

pub fn print_layout(monitors: &[MonitorInfo], cfg: &Config) {
    print!("{}", layout_text(monitors, cfg));
}

pub fn monitors() -> Result<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let m = crate::monitors::query(&conn, root)?;
    let cfg = match Config::load_default() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("{e:#}")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            println!("# WARNING: layout.toml: {msg}; showing automatic placement");
            Config::default()
        }
    };
    print_layout(&m, &cfg);
    Ok(())
}

/// utime + stime in clock ticks from a `/proc/<pid>/stat` line. The comm field may hold
/// spaces and parentheses, so fields are counted after the LAST `)`.
fn stat_cpu_ticks(line: &str) -> Option<u64> {
    let rest = &line[line.rfind(')')? + 1..];
    // rest starts at field 3 (state); utime and stime are fields 14 and 15.
    let mut f = rest.split_whitespace().skip(11);
    let utime: u64 = f.next()?.parse().ok()?;
    let stime: u64 = f.next()?.parse().ok()?;
    Some(utime + stime)
}

/// `--secs` for smoke: under 1 s a healthy saver could legitimately show 0 ticks.
fn smoke_secs(args: &[String]) -> Result<f64> {
    let secs = parse_secs(args, 10.0)?;
    if secs < 1.0 {
        return Err(anyhow!("--secs {secs}: smoke needs at least 1 second to measure CPU use"));
    }
    Ok(secs)
}

/// Windows that are never mapped: invisible, so safe while the user works.
pub fn smoke(args: &[String]) -> Result<()> {
    run_savers(args, Kind::Smoke)
}

/// Fullscreen override-redirect windows per monitor, each driven by a child `fishlock`
/// in saver mode, exactly as xsecurelock would. TAKES OVER THE DISPLAYS: needs the user's go-ahead.
pub fn preview(args: &[String], calibrate: bool) -> Result<()> {
    run_savers(args, if calibrate { Kind::Calibrate } else { Kind::Preview })
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Preview,
    Calibrate,
    Smoke,
}

fn run_savers(args: &[String], kind: Kind) -> Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, WindowClass};

    let calibrate = kind == Kind::Calibrate;
    let smoke = kind == Kind::Smoke;
    let secs = if smoke { smoke_secs(args)? } else { parse_secs(args, 20.0)? };
    let secs = Duration::try_from_secs_f64(secs).context("--secs too large")?;
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let monitors = crate::monitors::query(&conn, root)?;
    let cfg = Config::load_default()?;
    let world = World::build(&monitors, &cfg);
    if calibrate {
        print_layout(&monitors, &cfg);
    } else {
        println!("fishlock: layout: {}", world.source);
    }
    let epoch = crate::sim::now_ns();
    let seed = epoch ^ 0x9E37_79B9_7F4A_7C15;
    let exe = std::env::current_exe()?;
    let term = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGINT, term.clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGTERM, term.clone())?;
    let mut wins = Vec::new();
    let mut geoms = Vec::new();
    // Children not yet reaped; (window, child).
    let mut kids: Vec<(u32, std::process::Child)> = Vec::new();
    // Everything that can fail half-way runs in here, so the cleanup below always runs.
    let result = (|| -> Result<()> {
        for s in &world.screens {
            let win = conn.generate_id()?;
            conn.create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                win,
                root,
                s.px.x as i16,
                s.px.y as i16,
                s.px.w as u16,
                s.px.h as u16,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new()
                    .override_redirect(1)
                    .background_pixel(0),
            )?;
            wins.push(win);
            geoms.push(format!("{}x{}+{}+{}", s.px.w, s.px.h, s.px.x, s.px.y));
            if !smoke {
                conn.map_window(win)?;
            }
        }
        if smoke && wins.is_empty() {
            return Err(anyhow!("smoke: no monitors, no savers to check"));
        }
        conn.get_input_focus()?.reply()?;
        for &win in &wins {
            let mut cmd = std::process::Command::new(&exe);
            cmd.env("XSCREENSAVER_WINDOW", win.to_string())
                .env("FISHLOCK_EPOCH", epoch.to_string())
                .env("FISHLOCK_SEED", seed.to_string());
            if calibrate {
                cmd.env("FISHLOCK_CALIBRATE", "1");
            }
            if smoke {
                // A blanked display or battery would pause the saver and pass without drawing.
                cmd.env("FISHLOCK_FORCE_FULL", "1");
            }
            let child = cmd
                .spawn()
                .with_context(|| format!("spawn saver for window 0x{win:x}"))?;
            kids.push((win, child));
        }
        let start = Instant::now();
        let end = start + secs;
        while Instant::now() < end && !term.load(Ordering::Relaxed) {
            for i in 0..kids.len() {
                if let Some(status) = kids[i].1.try_wait()? {
                    let (win, _) = kids.remove(i);
                    // Ctrl-C reaches the children too; that is a normal stop, not a failure.
                    if term.load(Ordering::Relaxed) {
                        if smoke {
                            return Err(anyhow!("smoke interrupted before the end"));
                        }
                        return Ok(());
                    }
                    return Err(anyhow!(
                        "saver for window 0x{win:x} exited early ({status}); stopping preview"
                    ));
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if smoke {
            if term.load(Ordering::Relaxed) {
                return Err(anyhow!("smoke interrupted before the end"));
            }
            // Read before SIGTERM, while the savers are still running.
            let wall = start.elapsed().as_secs_f64();
            let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
            if hz <= 0 {
                return Err(anyhow!("cannot read the clock tick rate"));
            }
            let hz = hz as f64;
            let mut idle = Vec::new();
            for ((_, k), geom) in kids.iter().zip(&geoms) {
                let path = format!("/proc/{}/stat", k.id());
                let line = std::fs::read_to_string(&path).with_context(|| path.clone())?;
                let ticks = stat_cpu_ticks(&line).ok_or_else(|| anyhow!("cannot parse {path}"))?;
                let cpu = ticks as f64 / hz;
                println!("smoke: {geom}  cpu {cpu:.2}s  wall {wall:.2}s  {:.1}%", 100.0 * cpu / wall);
                if ticks == 0 {
                    idle.push(geom.clone());
                }
            }
            if !idle.is_empty() {
                return Err(anyhow!("smoke: no CPU time used by {}", idle.join(", ")));
            }
        }
        Ok(())
    })();
    // Only children still unreaped are signalled, so a recycled pid is never hit.
    for (_, k) in &kids {
        unsafe { libc::kill(k.id() as i32, libc::SIGTERM) };
    }
    for (_, k) in &mut kids {
        let _ = k.wait();
    }
    for w in wins {
        let _ = conn.destroy_window(w);
    }
    let _ = conn.flush();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn saver_mode_accepts_xscreensaver_root_flag() {
        // xsecurelock's saver_multiplex runs the saver as `fishlock -root`.
        assert!(is_saver_invocation(&a(&[])));
        assert!(is_saver_invocation(&a(&["-root"])));
        assert!(!is_saver_invocation(&a(&["preview"])));
        assert!(!is_saver_invocation(&a(&["-root", "extra"])));
    }

    #[test]
    fn opt_reads_values_and_rejects_missing_ones() {
        assert_eq!(
            opt(&a(&["--seed", "3"]), "--seed").unwrap(),
            Some("3".into())
        );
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
    fn stat_ticks_survive_odd_comm_names() {
        let rest = "S 1 2 3 4 5 6 7 8 9 10 120 35 0 0 20 0 1 0 99";
        for comm in ["fishlock", "a b", "x) S 1 (y", "((("] {
            let line = format!("42 ({comm}) {rest}");
            assert_eq!(stat_cpu_ticks(&line), Some(155), "{comm}");
        }
        assert_eq!(stat_cpu_ticks("42 (x) S 1"), None);
        assert_eq!(stat_cpu_ticks("garbage"), None);
        assert_eq!(stat_cpu_ticks("42 (x) S 1 2 3 4 5 6 7 8 9 10 a b"), None);
    }

    #[test]
    fn smoke_rejects_short_runs() {
        assert!(smoke_secs(&a(&["--secs", "0.5"])).is_err());
        assert!(smoke_secs(&a(&["--secs", "0"])).is_err());
        assert_eq!(smoke_secs(&a(&[])).unwrap(), 10.0);
        assert_eq!(smoke_secs(&a(&["--secs", "1"])).unwrap(), 1.0);
    }

    fn sorted_fixture(name: &str) -> Vec<MonitorInfo> {
        let (mut ms, _) = fixtures::by_name(name).unwrap();
        ms.sort_by_key(|m| (m.x, m.y));
        ms
    }

    #[test]
    fn printed_block_is_accepted_as_a_profile() {
        for name in ["wide-right", "docked"] {
            let ms = sorted_fixture(name);
            let auto = crate::layout::place(&ms, &Config::default());
            let text = layout_text(&ms, &Config::default());
            let cfg = Config::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}\n{text}"));
            let p = crate::layout::place(&ms, &cfg);
            assert_eq!(p.source, crate::layout::Source::Profile("my-desk".into()), "{name}\n{text}");
            for (a, b) in p.screens.iter().zip(&auto.screens) {
                let (u, v) = (a.visible, b.visible);
                for (x, y) in [(u.x, v.x), (u.y, v.y), (u.w, v.w), (u.h, v.h)].into_iter().chain(a.bezel.into_iter().zip(b.bezel)) {
                    assert!((x - y).abs() < 0.06, "{name}: {x} vs {y}\n{text}");
                }
            }
        }
    }

    #[test]
    fn text_names_the_source_and_rejected_profiles() {
        let cfg = Config::parse("[[screen]]\nmatch = { edid = \"NOP-0000-00000000\" }\norigin_mm = [0, 0]").unwrap();
        let text = layout_text(&sorted_fixture("mobile"), &cfg);
        assert!(text.contains("# Layout: automatic"), "{text}");
        assert!(text.contains("# Profile \"default\" not used: no monitor for NOP-0000-00000000"), "{text}");
    }

    #[test]
    fn block_is_commented_out_when_a_profile_could_never_match() {
        let mut ms = sorted_fixture("docked");
        ms[2].edid = None;
        let text = layout_text(&ms, &Config::default());
        assert!(text.contains("# [[layout]]") && text.contains("# [[layout.screen]]"), "{text}");
        assert!(text.contains("EDID"), "{text}");
        assert!(Config::parse(&text).unwrap().profiles().is_empty());
        // A mirrored screen is the same: it cannot be matched either.
        let mut ms = sorted_fixture("mobile");
        ms.push(ms[0].clone());
        let text = layout_text(&ms, &Config::default());
        assert!(text.contains("# [[layout]]") && text.contains("mirror"), "{text}");
        assert!(Config::parse(&text).unwrap().profiles().is_empty());
    }

    #[test]
    fn unknown_fixture_is_an_error() {
        assert!(render_png(&a(&["--fixture", "nope"])).is_err());
    }
}
