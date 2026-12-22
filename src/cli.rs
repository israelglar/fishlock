use crate::calendar::{parse_now, LocalClock};
use crate::config::Config;
use crate::fixtures;
use crate::monitors::MonitorInfo;
use crate::png_out::{overview, write_png};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{Detail, Mode, Picks, ResidentKind, Sim, State, VisitorKind, SEGMENT_STEPS, STEP_HZ};
use crate::world::World;
use anyhow::{anyhow, Context, Result};
use std::path::PathBuf;
use x11rb::connection::Connection as _;

pub const USAGE: &str = "usage:
  fishlock [-root]              (saver mode; needs XSCREENSAVER_WINDOW)
  fishlock monitors             print monitors, EDID keys and a layout.toml profile draft
  fishlock render-png [--fixture NAME] [--seed N] [--secs S] [--hour H] [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--resident NAME]... [--no-residents] [--renderer pixel|calibrate] [--visitor whale|turtle|manta|swordfish|bottle|boat|dolphins|shark|diver [--progress P]] [--out DIR]
      --now sets the local time at step 0: calendar events follow it, and the light unless --hour is given
      --dates reads birthdays from PATH (dates.toml format); without it no dates file is read
      --resident puts a hidden resident in the scene when it can hold one (repeatable): flounder, octopus, starfish,
        seahorses, lid, hermit, cleaner, baby, ghost, ring; --no-residents draws the tank without any
      --visitor forces a visitor into the tank, at P (0..1, default 0.5) of its visit (the bottle: of its sinking and 10 s more)
  fishlock render-png --sheet [--out DIR]   fish contact sheet (every species, frame and facing) as sheet.png
  fishlock state-hash --fixture NAME --seed N --step S [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--resident NAME]... [--no-residents]
  fishlock residents [--fixture NAME] [--seed N] [--segment K] [--resident NAME]...   a scene's hidden residents and visitors and when each acts (safe to run)
  fishlock preview [--secs N]   fullscreen windows on every monitor (takes over displays)
  fishlock calibrate [--secs N] alignment grid on every monitor (takes over displays)
  fishlock smoke [--secs N]     savers on invisible windows, prints CPU and memory use (invisible; safe to run)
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

/// Every value of a repeatable `--name VALUE`, in order; an error if any occurrence has no value.
pub fn opts(args: &[String], name: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if a == name {
            match args.get(i + 1) {
                Some(v) if !v.starts_with("--") => out.push(v.clone()),
                _ => return Err(anyhow!("{name} needs a value")),
            }
        }
    }
    Ok(out)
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

/// `--hour H`: light hour, finite and within 0..=24 if given.
fn parse_hour(args: &[String]) -> Result<Option<f64>> {
    let Some(h) = parse_opt::<f64>(args, "--hour")? else { return Ok(None) };
    if !h.is_finite() || !(0.0..=24.0).contains(&h) {
        return Err(anyhow!("--hour {h}: must be a finite number from 0 to 24"));
    }
    Ok(Some(h))
}

/// `--now YYYY-MM-DDTHH:MM`: the local time at step 0.
fn parse_now_arg(args: &[String]) -> Result<Option<LocalClock>> {
    let Some(v) = opt(args, "--now")? else { return Ok(None) };
    let t = parse_now(&v).ok_or_else(|| anyhow!("--now {v}: want YYYY-MM-DDTHH:MM, a real local date and minute"))?;
    Ok(Some(LocalClock::at(t)))
}

/// `--now` with the birthdays of `--dates PATH` (a dates.toml), read by the saver's own reader (its cap and warnings).
/// Nothing reads a dates file without `--dates`, so renders never depend on the user's own file (spec 1).
fn parse_clock(args: &[String]) -> Result<Option<LocalClock>> {
    let clock = parse_now_arg(args)?;
    let Some(path) = opt(args, "--dates")? else { return Ok(clock) };
    let Some(clock) = clock else { return Err(anyhow!("--dates needs --now: without a date there are no events")) };
    let file = std::path::Path::new(&path);
    if !file.is_file() {
        return Err(anyhow!("--dates {path}: not a readable regular file"));
    }
    Ok(Some(clock.with_birthdays(crate::daylight::load_birthdays(file))))
}

/// `--visitor NAME` with its `--progress P` (finite, 0..=1, default 0.5, only with a visitor).
fn parse_visitor(args: &[String]) -> Result<Option<(VisitorKind, f64)>> {
    let progress = parse_opt::<f64>(args, "--progress")?;
    let Some(name) = opt(args, "--visitor")? else {
        return match progress {
            Some(_) => Err(anyhow!("--progress needs --visitor")),
            None => Ok(None),
        };
    };
    let kind = VisitorKind::parse(&name).ok_or_else(|| anyhow!("--visitor {name}: must be one of {}", VisitorKind::ALL.map(|k| k.name()).join(", ")))?;
    let p = progress.unwrap_or(0.5);
    if !p.is_finite() || !(0.0..=1.0).contains(&p) {
        return Err(anyhow!("--progress {p}: must be a finite number from 0 to 1"));
    }
    Ok(Some((kind, p)))
}

/// `--resident NAME` (repeatable) and `--no-residents`: how the scenes pick their hidden residents. They refuse each
/// other; a name given twice counts once.
fn parse_picks(args: &[String]) -> Result<Picks> {
    let off = args.iter().any(|a| a == "--no-residents");
    let mut force = Vec::new();
    for name in opts(args, "--resident")? {
        let k = ResidentKind::parse(&name).ok_or_else(|| anyhow!("--resident {name}: must be one of {}", ResidentKind::ALL.map(|k| k.name()).join(", ")))?;
        force.push(k);
    }
    force.sort();
    force.dedup();
    if off && !force.is_empty() {
        return Err(anyhow!("--resident with --no-residents: use one or the other"));
    }
    Ok(Picks { mode: if off { Mode::Off } else { Mode::On }, force })
}

/// One stderr line per forced kind the scene could not hold (render-png, state-hash and residents say the same).
fn warn_unplaced(picks: &Picks, state: &State) {
    for k in picks.force.iter().filter(|&&k| !state.scene.residents.has(k)) {
        eprintln!("residents: this scene cannot hold {}", k.name());
    }
}

fn layout(args: &[String]) -> Result<(Vec<MonitorInfo>, Config)> {
    match opt(args, "--fixture")? {
        Some(n) => fixtures::by_name(&n).ok_or_else(|| anyhow!("unknown fixture {n}")),
        None => live_layout(),
    }
}

pub fn render_png(args: &[String]) -> Result<()> {
    if args.iter().any(|a| a == "--sheet") {
        let out = PathBuf::from(opt(args, "--out")?.unwrap_or_else(|| "target/render".into()));
        std::fs::create_dir_all(&out)?;
        write_png(&out.join("sheet.png"), &render::pixel::fish::sheet())?;
        println!("wrote sheet.png to {}", out.display());
        return Ok(());
    }
    let seed: u64 = parse_opt(args, "--seed")?.unwrap_or(7);
    let secs = parse_secs(args, 30.0)?;
    let hour = parse_hour(args)?;
    let step = (secs * STEP_HZ as f64) as u64;
    let renderer = opt(args, "--renderer")?.unwrap_or_else(|| "pixel".into());
    let out = PathBuf::from(opt(args, "--out")?.unwrap_or_else(|| "target/render".into()));
    let visitor = parse_visitor(args)?;
    let clock = parse_clock(args)?;
    if clock.is_some() && visitor.is_some() {
        return Err(anyhow!("--now with --visitor: --visitor draws without the calendar"));
    }
    let picks = parse_picks(args)?;
    if visitor.is_some() && picks != Picks::default() {
        return Err(anyhow!("--resident or --no-residents with --visitor: --visitor draws the scene's own residents"));
    }
    let hour = crate::daylight::pick_hour(hour, &clock.clone().unwrap_or_default(), clock.is_some(), step).unwrap_or(12.0);
    let (monitors, cfg) = layout(args)?;
    let world = World::build(&monitors, &cfg);
    let sim = match visitor {
        Some((kind, p)) => Sim::with_forced_visit(world.clone(), seed, step, kind, p).ok_or_else(|| anyhow!("--visitor {}: this tank cannot hold it", kind.name()))?,
        None => Sim::with_residents(world.clone(), seed, step, clock.unwrap_or_default(), picks.clone()),
    };
    warn_unplaced(&picks, &sim.state);
    std::fs::create_dir_all(&out)?;
    let mut frames = Vec::new();
    for (i, s) in world.screens.iter().enumerate() {
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = render::make(&renderer);
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, hour, &mut fb);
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
    let clock = parse_clock(args)?.unwrap_or_default();
    let picks = parse_picks(args)?;
    let sim = Sim::with_residents(World::build(&m, &c), seed, step, clock, picks.clone());
    warn_unplaced(&picks, &sim.state);
    println!("{:016x}", sim.state.hash());
    Ok(())
}

/// `fishlock residents`: the hidden residents a scene picks and every behaviour window, so a by-eye check knows which
/// `--secs` to render. Builds one scene; touches no display when `--fixture` is given.
pub fn residents(args: &[String]) -> Result<()> {
    let seed: u64 = parse_opt(args, "--seed")?.unwrap_or(7);
    let segment: u64 = parse_opt(args, "--segment")?.unwrap_or(0);
    let picks = parse_picks(args)?;
    if picks.mode == Mode::Off {
        return Err(anyhow!("--no-residents: there would be nothing to list"));
    }
    let (monitors, cfg) = layout(args)?;
    let world = World::build(&monitors, &cfg);
    let mut sim = Sim::with_residents(world, seed, segment.saturating_mul(SEGMENT_STEPS), crate::calendar::LocalClock::none(), picks.clone());
    warn_unplaced(&picks, &sim.state);
    print!("{}", residents_text(&sim.state, seed, segment));
    if let Some(line) = cleaner_stops(&mut sim, segment) {
        println!("{line}");
    }
    Ok(())
}

/// When the cleaner's host really stops, arrival to release: the plan only says from when each visit waits, so `sim`
/// (at the segment's start) is walked through the segment. None without a cleaner.
fn cleaner_stops(sim: &mut Sim, segment: u64) -> Option<String> {
    use crate::sim::residents::cleaner::HOLD_STEPS;
    let visits = sim.state.scene.residents.cleaner.as_ref()?.visits.clone();
    let secs = |step: u64| step as f64 / STEP_HZ as f64;
    let mut line = "cleaner stops".to_string();
    for (k, w) in visits.iter().enumerate() {
        // Past the 120 s wait and the 10 s approach, long before the next visit: the run is still in the state.
        let settled = (w.start_step + 150 * STEP_HZ).min(SEGMENT_STEPS - 1);
        sim.advance_to(segment.saturating_mul(SEGMENT_STEPS).saturating_add(settled));
        if let Some(a) = sim.state.cleaning.as_ref().filter(|r| r.visit == k).and_then(|r| r.arrived) {
            line.push_str(&format!(" {:.1}-{:.1}", secs(a), secs(a + HOLD_STEPS)));
        }
    }
    Some(line)
}

/// The `residents` report: one line per resident, then one per visit; times in seconds from the segment's start.
fn residents_text(state: &State, seed: u64, segment: u64) -> String {
    use crate::calendar::Window;
    use crate::sim::residents::{acts::{glide_steps, SWAP_END}, Den, Move};
    use std::fmt::Write as _;
    let secs = |step: u64| step as f64 / STEP_HZ as f64;
    let spans = |ws: &[Window]| ws.iter().map(|w| format!("{:.1}-{:.1}", secs(w.start_step), secs(w.end_step))).collect::<Vec<_>>().join(" ");
    let r = &state.scene.residents;
    let mut o = String::new();
    let _ = writeln!(o, "# seed {seed} segment {segment}: times are seconds from the segment's start (render-png --secs = 1800 x segment + time)");
    let kinds: Vec<&str> = r.kinds().into_iter().map(ResidentKind::name).collect();
    let _ = writeln!(o, "picked: {}", if kinds.is_empty() { "(none)".to_string() } else { kinds.join(" ") });
    if let Some(f) = &r.flounder {
        let spots: Vec<String> = f.spots.iter().map(|x| format!("{x:.1}")).collect();
        let end = |m: &Move| m.start_step + glide_steps(f.spots[usize::from(m.to)] - f.spots[usize::from(m.from)]);
        let moves: Vec<String> = f.moves.iter().map(|m| format!("{:.1}-{:.1}", secs(m.start_step), secs(end(m)))).collect();
        let _ = writeln!(o, "flounder spots {} moves {}", spots.join(" "), moves.join(" "));
    }
    if let Some(c) = &r.octopus {
        let den = match c.den {
            Den::Wreck(i) => format!("wreck {i}"),
            Den::Chest(i) => format!("chest {i}"),
        };
        let crawl = match &c.crawl {
            Some(k) => format!(" crawl {:.1}-{:.1} to x {:.1}", secs(k.legs.first().map_or(0, |l| l.start_step)), secs(k.legs.last().map_or(0, |l| l.end_step)), k.target_x),
            None => String::new(),
        };
        let _ = writeln!(o, "octopus den {den} peeks {}{crawl}", spans(&c.peeks));
    }
    if let Some(s) = &r.starfish {
        let _ = writeln!(o, "starfish boulder {} from the {} (crosses its top over the whole segment)", s.boulder, if s.from_left { "left" } else { "right" });
    }
    if let Some(s) = &r.seahorses {
        let _ = writeln!(o, "seahorses plant {} at {:.2} turns {}", s.plant, s.at, spans(&s.turns));
    }
    if let Some(l) = &r.lid {
        let _ = writeln!(o, "lid piece {} burps {}", l.piece, spans(&l.burps));
    }
    if let Some(h) = &r.hermit {
        let swap = h.swap.map_or(String::new(), |s| format!(" swap {:.1}-{:.1}", secs(s), secs(s + SWAP_END)));
        let _ = writeln!(o, "hermit range {:.1}-{:.1} spare shell {:.1}{swap}", h.x0, h.x1, h.spare_x);
    }
    if let Some(c) = &r.cleaner {
        let from: Vec<String> = c.visits.iter().map(|w| format!("{:.1}", secs(w.start_step))).collect();
        let _ = writeln!(o, "cleaner boulder {} host {} ({:?}) visits (waits from) {}", c.boulder, c.host, c.species, from.join(" "));
    }
    if let Some(b) = &r.baby {
        let _ = writeln!(o, "baby parent {} ({:?}) count {}", b.parent, b.species, b.count);
    }
    if let Some(g) = &r.ghost {
        let _ = writeln!(o, "ghost piece {} glows {} (only at night: --hour 23)", g.piece, spans(&g.glows));
    }
    if let Some(g) = &r.ring {
        let _ = writeln!(o, "ring vent {} rings {}", g.vent, spans(&g.rings));
    }
    for v in &state.scene.visits {
        let end = v.start_step + v.steps(&state.terrain);
        let direction = if v.left_to_right { "left to right" } else { "right to left" };
        let rest = match v.detail {
            Detail::Bottle { x } => format!("lands {:.1} at x {x:.1}", secs(v.start_step.saturating_add(v.moving_steps(&state.terrain)))),
            Detail::None => direction.to_string(),
            Detail::Boat { .. } => match (v.detail, crate::sim::anchor_window(v, &state.terrain)) {
                (Detail::Boat { anchor: Some(a) }, Some((from, to))) => format!("{direction} anchor {:.1}-{:.1} at x {:.1}", secs(from), secs(to), a.x),
                _ => direction.to_string(),
            },
            Detail::Dolphins { cx } => {
                let dives = crate::sim::dive_starts(v).map(|s| format!("{:.1}", secs(s))).join(" ");
                format!("{direction} dives {dives} at x {}", cx.map(|x| format!("{x:.1}")).join(" "))
            }
            Detail::Diver { piece, .. } => match (crate::sim::lid_window(v, &state.terrain), state.scene.pieces.get(piece)) {
                (Some((from, to)), Some(chest)) => format!("{direction} lid {:.1}-{:.1} at x {:.1}", secs(from), secs(to), chest.x),
                _ => direction.to_string(),
            },
        };
        let _ = writeln!(o, "visit {} {:.1}-{:.1} {rest}", v.kind.name(), secs(v.start_step), secs(end));
    }
    o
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
    match &placement.source {
        // A pasted second block would never be reached: the profile in use wins.
        crate::layout::Source::Profile(name) => {
            let _ = writeln!(o, "# Profile \"{name}\" is in use; its resolved values:");
        }
        _ => {
            let _ = writeln!(o, "# Resolved layout; paste into ~/.config/fishlock/layout.toml and edit:");
        }
    }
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

/// Resident memory in kB from the text of `/proc/<pid>/status`. None when there is no
/// `VmRSS` line (a zombie has none) or its number does not parse.
fn status_rss_kb(text: &str) -> Option<u64> {
    let rest = text.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
    rest.split_whitespace().next()?.parse().ok()
}

/// `--secs` for smoke: CPU is sampled at half time and at the end, and a light frame can cost
/// well under a 10 ms tick, so each half needs enough time to show growth.
const SMOKE_MIN_SECS: f64 = 4.0;

fn smoke_secs(args: &[String]) -> Result<f64> {
    let secs = parse_secs(args, 10.0)?;
    if secs < SMOKE_MIN_SECS {
        return Err(anyhow!("--secs {secs}: smoke needs at least {SMOKE_MIN_SECS} seconds to measure CPU use"));
    }
    Ok(secs)
}

/// Savers whose CPU ticks did not grow between the half-time and the final sample
/// (start-up alone uses CPU, so a frozen or idling saver would pass a single check).
/// Each sample is (label, ticks at half, ticks at end).
fn smoke_idle(samples: &[(String, u64, u64)]) -> Vec<String> {
    samples.iter().filter(|(_, half, end)| end <= half).map(|(g, _, _)| g.clone()).collect()
}

/// SIGTERM every child, give each up to `grace` to exit (polling `try_wait`), then SIGKILL and
/// reap the ones still there. Returns the tags of the children that had to be killed.
fn stop_children(kids: &mut Vec<(u32, std::process::Child)>, grace: std::time::Duration) -> Vec<u32> {
    use std::time::{Duration, Instant};
    // Only children still unreaped are signalled, so a recycled pid is never hit.
    for (_, k) in kids.iter() {
        unsafe { libc::kill(k.id() as i32, libc::SIGTERM) };
    }
    let mut stuck = Vec::new();
    for (tag, k) in kids.iter_mut() {
        let deadline = Instant::now() + grace;
        loop {
            match k.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
                _ => {
                    // Stuck, or unqueryable: SIGKILL cannot be ignored or blocked (even SIGSTOP).
                    stuck.push(*tag);
                    let _ = k.kill();
                    let _ = k.wait();
                    break;
                }
            }
        }
    }
    kids.clear();
    stuck
}

/// The run's own error wins; else a saver that needed SIGKILL fails smoke (preview only warns).
fn shutdown_outcome(result: Result<()>, stuck: &[u32], smoke: bool) -> Result<()> {
    if result.is_ok() && smoke && !stuck.is_empty() {
        return Err(anyhow!("smoke: saver did not stop on SIGTERM"));
    }
    result
}

fn read_ticks(pid: u32) -> Result<u64> {
    let path = format!("/proc/{pid}/stat");
    let line = std::fs::read_to_string(&path).with_context(|| path.clone())?;
    stat_cpu_ticks(&line).ok_or_else(|| anyhow!("cannot parse {path}"))
}

fn read_rss_kb(pid: u32) -> Result<u64> {
    let path = format!("/proc/{pid}/status");
    let text = std::fs::read_to_string(&path).with_context(|| path.clone())?;
    status_rss_kb(&text).ok_or_else(|| anyhow!("no VmRSS in {path}"))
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
    // Like the saver itself: a broken layout.toml means automatic placement, not an abort.
    let cfg = Config::load_default().unwrap_or_else(|e| {
        eprintln!("fishlock: bad layout config, using automatic placement: {e:#}");
        Config::default()
    });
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
        let half = start + secs / 2;
        let mut half_ticks: Vec<u64> = Vec::new();
        let mut half_done = !smoke;
        // Early memory sample: fast-forward and the first backdrop are done by then.
        let rss_at = start + Duration::from_secs(2);
        let mut rss_done = !smoke;
        let mut rss_first: Vec<u64> = Vec::new();
        while Instant::now() < end && !term.load(Ordering::Relaxed) {
            if !half_done && Instant::now() >= half {
                half_done = true;
                for (_, k) in &kids {
                    half_ticks.push(read_ticks(k.id())?);
                }
            }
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
            // After the exit check: a saver that just died has no VmRSS, and its status says more.
            if !rss_done && Instant::now() >= rss_at {
                rss_done = true;
                for (_, k) in &kids {
                    rss_first.push(read_rss_kb(k.id())?);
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
            let mut samples = Vec::new();
            for (i, ((_, k), geom)) in kids.iter().zip(&geoms).enumerate() {
                let ticks = read_ticks(k.id())?;
                let first = half_ticks.get(i).copied().unwrap_or(ticks);
                let cpu = ticks as f64 / hz;
                let rss_end = read_rss_kb(k.id())?;
                let rss_start = rss_first.get(i).copied().unwrap_or(rss_end);
                println!(
                    "smoke: {geom}  cpu {cpu:.2}s  wall {wall:.2}s  {:.1}%  second half +{:.2}s  rss {:.1} -> {:.1} MB",
                    100.0 * cpu / wall,
                    ticks.saturating_sub(first) as f64 / hz,
                    rss_start as f64 / 1024.0,
                    rss_end as f64 / 1024.0
                );
                samples.push((geom.clone(), first, ticks));
            }
            let idle = smoke_idle(&samples);
            if !idle.is_empty() {
                return Err(anyhow!("smoke: no CPU time used in the second half by {}", idle.join(", ")));
            }
        }
        Ok(())
    })();
    let stuck = stop_children(&mut kids, Duration::from_secs(2));
    if !smoke && !stuck.is_empty() {
        eprintln!("fishlock: {} saver(s) ignored SIGTERM and were killed", stuck.len());
    }
    for w in wins {
        let _ = conn.destroy_window(w);
    }
    let _ = conn.flush();
    shutdown_outcome(result, &stuck, smoke)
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
    fn status_rss_reads_vmrss_in_kb() {
        let text = "Name:\tfishlock\nState:\tS (sleeping)\nVmPeak:\t  200000 kB\nVmSize:\t  190000 kB\nVmHWM:\t   13000 kB\nVmRSS:\t   12610 kB\nRssAnon:\t    9000 kB\nThreads:\t4\n";
        assert_eq!(status_rss_kb(text), Some(12610));
    }

    #[test]
    fn status_rss_is_none_for_zombies_and_garbage() {
        // A zombie's status has no Vm* lines at all.
        assert_eq!(status_rss_kb("Name:\tfishlock\nState:\tZ (zombie)\nThreads:\t1\n"), None);
        assert_eq!(status_rss_kb("VmRSS:\t   lots kB\n"), None);
        assert_eq!(status_rss_kb("VmRSS:\t\n"), None);
        assert_eq!(status_rss_kb(""), None);
    }

    #[test]
    fn smoke_rejects_short_runs() {
        for bad in ["0.5", "0", "1", "3.9"] {
            assert!(smoke_secs(&a(&["--secs", bad])).is_err(), "{bad}");
        }
        assert_eq!(smoke_secs(&a(&[])).unwrap(), 10.0);
        assert_eq!(smoke_secs(&a(&["--secs", "4"])).unwrap(), 4.0);
    }

    #[test]
    fn smoke_verdict_needs_cpu_growth_in_the_second_half() {
        let s = |g: &str, half, end| (g.to_string(), half, end);
        assert!(smoke_idle(&[s("a", 5, 9), s("b", 0, 1)]).is_empty());
        // Start-up CPU alone (frozen or idling afterwards) is not a pass.
        assert_eq!(smoke_idle(&[s("a", 5, 5), s("b", 5, 8), s("c", 0, 0)]), vec!["a".to_string(), "c".to_string()]);
        assert!(smoke_idle(&[]).is_empty());
    }

    fn spawn_sh(script: &str) -> std::process::Child {
        std::process::Command::new("sh").arg("-c").arg(script).spawn().unwrap()
    }

    fn alive(pid: u32) -> bool {
        std::path::Path::new(&format!("/proc/{pid}")).exists()
    }

    #[test]
    fn stop_children_terminates_and_reaps_cooperative_ones() {
        let mut kids = vec![(1, spawn_sh("exec sleep 30")), (2, spawn_sh("exec sleep 30"))];
        let pids: Vec<u32> = kids.iter().map(|k| k.1.id()).collect();
        let t = std::time::Instant::now();
        let stuck = stop_children(&mut kids, std::time::Duration::from_secs(2));
        assert!(stuck.is_empty(), "{stuck:?}");
        assert!(t.elapsed() < std::time::Duration::from_secs(1));
        assert!(pids.iter().all(|&p| !alive(p)));
    }

    #[test]
    fn stop_children_kills_the_ones_ignoring_sigterm() {
        let mut kids = vec![(7, spawn_sh("trap '' TERM; exec sleep 30")), (8, spawn_sh("exec sleep 30"))];
        let pids: Vec<u32> = kids.iter().map(|k| k.1.id()).collect();
        std::thread::sleep(std::time::Duration::from_millis(300)); // let the trap install
        let t = std::time::Instant::now();
        let stuck = stop_children(&mut kids, std::time::Duration::from_millis(400));
        assert_eq!(stuck, vec![7]);
        assert!(t.elapsed() < std::time::Duration::from_secs(3));
        assert!(pids.iter().all(|&p| !alive(p)), "left a process behind");
    }

    #[test]
    fn stop_children_copes_with_stopped_children() {
        // SIGSTOPped: SIGTERM stays pending, so only SIGKILL ends it.
        let mut kids = vec![(3, spawn_sh("exec sleep 30"))];
        let pid = kids[0].1.id();
        std::thread::sleep(std::time::Duration::from_millis(200)); // let it exec
        unsafe { libc::kill(pid as i32, libc::SIGSTOP) };
        std::thread::sleep(std::time::Duration::from_millis(100));
        let stuck = stop_children(&mut kids, std::time::Duration::from_millis(300));
        assert_eq!(stuck, vec![3]);
        assert!(!alive(pid));
    }

    #[test]
    fn shutdown_outcome_prefers_the_run_error() {
        let ok = || Ok(());
        let err = || Err(anyhow!("boom"));
        assert!(shutdown_outcome(ok(), &[], true).is_ok());
        assert!(shutdown_outcome(ok(), &[], false).is_ok());
        assert!(shutdown_outcome(ok(), &[5], false).is_ok()); // preview: warning only
        let e = shutdown_outcome(ok(), &[5], true).unwrap_err();
        assert!(format!("{e:#}").contains("saver did not stop on SIGTERM"), "{e:#}");
        let e = shutdown_outcome(err(), &[5], true).unwrap_err();
        assert!(format!("{e:#}").contains("boom"), "{e:#}");
    }

    #[test]
    fn text_says_so_when_a_profile_is_in_use() {
        let ms = fixtures::docked();
        let text = layout_text(&ms, &fixtures::docked_config());
        assert!(text.contains("# Layout: profile"), "{text}");
        assert!(text.contains("is in use; its resolved values:"), "{text}");
        assert!(!text.contains("paste into"), "{text}");
        let auto = layout_text(&ms, &Config::default());
        assert!(auto.contains("paste into"), "{auto}");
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
    fn hour_must_be_a_finite_number_in_range() {
        let dir = std::env::temp_dir().join(format!("fishlock-hour-{}", std::process::id()));
        let out = dir.to_str().unwrap();
        for bad in ["nan", "inf", "-1", "24.5", "abc"] {
            assert!(render_png(&a(&["--fixture", "tiny", "--hour", bad, "--out", out])).is_err(), "--hour {bad}");
        }
        for ok in ["0", "12", "18.5", "24"] {
            assert!(render_png(&a(&["--fixture", "tiny", "--secs", "0", "--hour", ok, "--out", out])).is_ok(), "--hour {ok}");
        }
        assert!(USAGE.contains("--hour H"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn now_is_checked_and_documented() {
        let out = std::env::temp_dir().join("fishlock-cli-now").display().to_string();
        let out = out.as_str();
        assert!(render_png(&a(&["--fixture", "tiny", "--secs", "0", "--now", "2026-12-24T22:00", "--out", out])).is_ok());
        for bad in ["2026-13-01T00:00", "x"] {
            let e = render_png(&a(&["--fixture", "tiny", "--secs", "0", "--now", bad, "--out", out])).unwrap_err();
            assert!(e.to_string().contains("--now"), "{e}");
        }
        let e = render_png(&a(&["--fixture", "tiny", "--secs", "0", "--now", "2026-12-24T22:00", "--visitor", "whale", "--out", out])).unwrap_err();
        assert!(e.to_string().contains("--visitor draws without the calendar"), "{e}");
        assert!(USAGE.contains("--now"));
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn dates_is_checked_and_documented() {
        use crate::calendar::MonthDay;
        let dir = std::env::temp_dir().join(format!("fishlock-cli-dates-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("dates.toml");
        std::fs::write(&file, "[[birthday]]\ndate = \"03-14\"\nname = \"Zeferino\"\n").unwrap();
        let (f, out) = (file.to_str().unwrap(), dir.join("out").display().to_string());
        let clock = parse_clock(&a(&["--now", "2026-03-14T12:00", "--dates", f])).unwrap().unwrap();
        assert_eq!(clock.birthdays, vec![MonthDay { m: 3, d: 14 }]);
        assert_eq!(clock.local0, crate::calendar::parse_now("2026-03-14T12:00"));
        assert!(parse_clock(&a(&["--now", "2026-03-14T12:00"])).unwrap().unwrap().birthdays.is_empty());
        assert_eq!(parse_clock(&a(&[])).unwrap(), None);
        let e = parse_clock(&a(&["--dates", f])).unwrap_err();
        assert!(e.to_string().contains("--dates needs --now"), "{e}");
        let missing = dir.join("nope.toml");
        let e = parse_clock(&a(&["--now", "2026-03-14T12:00", "--dates", missing.to_str().unwrap()])).unwrap_err();
        assert!(format!("{e:#}").contains("--dates"), "{e:#}");
        assert!(parse_clock(&a(&["--now", "2026-03-14T12:00", "--dates", dir.to_str().unwrap()])).is_err(), "a directory");
        assert!(render_png(&a(&["--fixture", "tiny", "--secs", "0", "--now", "2026-03-14T12:00", "--dates", f, "--out", out.as_str()])).is_ok());
        assert!(USAGE.contains("--dates PATH"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn visitor_and_progress_are_checked_and_documented() {
        let out = std::env::temp_dir().join("fishlock-cli-visitor").display().to_string();
        let run = |extra: &[&str]| {
            let mut v = vec!["--fixture", "tiny", "--secs", "0", "--out", out.as_str()];
            v.extend_from_slice(extra);
            render_png(&a(&v))
        };
        for ok in [&["--visitor", "whale"][..], &["--visitor", "turtle", "--progress", "0"], &["--visitor", "whale", "--progress", "1"], &["--visitor", "turtle", "--progress", "0.25"], &["--visitor", "bottle"], &["--visitor", "boat"]] {
            assert!(run(ok).is_ok(), "{ok:?}");
        }
        for bad in [&["--visitor", "kraken"][..], &["--visitor"], &["--progress", "0.5"], &["--visitor", "whale", "--progress", "1.5"], &["--visitor", "whale", "--progress", "-0.1"], &["--visitor", "whale", "--progress", "NaN"], &["--visitor", "whale", "--progress", "inf"], &["--visitor", "whale", "--progress", "x"], &["--visitor", "whale", "--progress"]] {
            assert!(run(bad).is_err(), "{bad:?}");
        }
        assert!(USAGE.contains("--visitor whale|turtle|manta|swordfish|bottle|boat|dolphins|shark|diver [--progress P]"));
        let e = run(&["--visitor", "kraken"]).unwrap_err().to_string();
        assert!(VisitorKind::ALL.iter().all(|k| e.contains(k.name())), "{e}");
        // A tank that cannot hold the kind: it says which, and writes nothing.
        let none = std::env::temp_dir().join(format!("fishlock-cli-no-manta-{}", std::process::id()));
        let e = render_png(&a(&["--fixture", "small", "--secs", "0", "--visitor", "manta", "--out", &none.display().to_string()])).unwrap_err();
        assert!(e.to_string().contains("manta"), "{e}");
        assert!(!none.exists(), "a refused render left {}", none.display());
    }

    #[test]
    fn sheet_writes_one_png_and_needs_no_fixture() {
        let dir = std::env::temp_dir().join(format!("fishlock-sheet-{}", std::process::id()));
        let out = dir.to_str().unwrap();
        assert!(render_png(&a(&["--sheet", "--out", out])).is_ok());
        assert!(dir.join("sheet.png").metadata().unwrap().len() > 1000);
        assert!(render_png(&a(&["--sheet", "--out"])).is_err());
        assert!(USAGE.contains("--sheet"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn residents_flags_are_checked_and_documented() {
        assert_eq!(parse_picks(&a(&[])).unwrap(), Picks::default());
        let p = parse_picks(&a(&["--resident", "ghost", "--resident", "starfish", "--resident", "ghost"])).unwrap();
        assert_eq!(p, Picks { mode: Mode::On, force: vec![ResidentKind::Starfish, ResidentKind::Ghost] });
        assert_eq!(parse_picks(&a(&["--no-residents"])).unwrap().mode, Mode::Off);
        for bad in [&["--resident", "shark"][..], &["--resident"], &["--resident", "--seed", "1"], &["--no-residents", "--resident", "ghost"]] {
            assert!(parse_picks(&a(bad)).is_err(), "{bad:?}");
        }
        let e = parse_picks(&a(&["--resident", "shark"])).unwrap_err();
        assert!(e.to_string().contains("flounder, octopus, starfish, seahorses, lid, hermit, cleaner, baby, ghost, ring"), "{e}");
        let out = std::env::temp_dir().join(format!("fishlock-cli-res-{}", std::process::id())).display().to_string();
        let run = |extra: &[&str]| {
            let mut v = vec!["--fixture", "tiny", "--secs", "0", "--out", out.as_str()];
            v.extend_from_slice(extra);
            render_png(&a(&v))
        };
        assert!(run(&["--resident", "seahorses"]).is_ok());
        assert!(run(&["--no-residents"]).is_ok());
        assert!(run(&["--resident", "ghost", "--visitor", "whale"]).is_err());
        assert!(run(&["--no-residents", "--visitor", "turtle"]).is_err());
        assert!(state_hash(&a(&["--fixture", "tiny", "--seed", "1", "--step", "0", "--resident", "nope"])).is_err());
        assert!(residents(&a(&["--fixture", "tiny", "--no-residents"])).is_err());
        assert!(residents(&a(&["--fixture", "tiny", "--seed", "3", "--segment", "2", "--resident", "lid"])).is_ok());
        assert!(USAGE.contains("--resident NAME]... [--no-residents]") && USAGE.contains("fishlock residents [--fixture NAME] [--seed N] [--segment K] [--resident NAME]..."));
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn the_residents_report_lists_every_resident_and_its_windows() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let world = World::build(&m, &c);
        let picks = Picks { mode: Mode::On, force: ResidentKind::ALL.to_vec() };
        let sim = (0..20u64).map(|s| Sim::with_residents(world.clone(), s, 0, crate::calendar::LocalClock::none(), picks.clone())).find(|s| s.state.scene.residents.kinds().len() >= 8).expect("a scene with 8 kinds");
        let text = residents_text(&sim.state, 1, 0);
        let picked = text.lines().find_map(|l| l.strip_prefix("picked: ")).expect("a picked line");
        for k in sim.state.scene.residents.kinds() {
            assert!(picked.split(' ').any(|w| w == k.name()), "{text}");
            assert!(text.lines().any(|l| l.starts_with(&format!("{} ", k.name()))), "{k:?} has no line: {text}");
        }
        let g = sim.state.scene.residents.ghost.as_ref().map(|g| g.glows[0]);
        if let Some(w) = g {
            assert!(text.contains(&format!("{:.1}-{:.1}", w.start_step as f64 / 30.0, w.end_step as f64 / 30.0)), "{text}");
        }
        let empty = Sim::with_residents(world, 1, 0, crate::calendar::LocalClock::none(), Picks { mode: Mode::Off, force: Vec::new() });
        assert!(residents_text(&empty.state, 1, 0).contains("picked: (none)"));
    }

    #[test]
    fn the_residents_report_lists_the_visits() {
        use crate::sim::{bottle_at, VisitorKind};
        let (m, c) = fixtures::by_name("docked").unwrap();
        let world = World::build(&m, &c);
        let mut kinds = Vec::new();
        // Seeds with a bottle, a manta, a swordfish, dolphins and a boat with and without an anchor in segment 0;
        // segment 1 for times from its own start; a shark and a diver.
        let (mut anchored, mut passing) = (false, false);
        for (seed, segment) in [(11u64, 0u64), (17, 0), (12, 0), (11, 1), (0, 0), (15, 0), (16, 0), (27, 0), (8, 0), (69, 0), (24, 0)] {
            let sim = Sim::with_residents(world.clone(), seed, segment * SEGMENT_STEPS, crate::calendar::LocalClock::none(), Picks::default());
            let (t, visits) = (&sim.state.terrain, &sim.state.scene.visits);
            let text = residents_text(&sim.state, seed, segment);
            let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("visit ")).collect();
            let want: Vec<String> = visits
                .iter()
                .map(|v| {
                    let secs = |step: u64| format!("{:.1}", step as f64 / 30.0);
                    let span = format!("visit {} {}-{}", v.kind.name(), secs(v.start_step), secs(v.start_step + v.steps(t)));
                    match bottle_at(v, t, SEGMENT_STEPS - 1) {
                        Some(end) => {
                            let lands = (v.start_step..SEGMENT_STEPS).find(|&k| bottle_at(v, t, k).is_some_and(|b| b.lying)).expect("it lands");
                            format!("{span} lands {} at x {:.1}", secs(lands), end.pos.x)
                        }
                        None => {
                            let mut line = format!("{span} {}", if v.left_to_right { "left to right" } else { "right to left" });
                            match v.detail {
                                Detail::Boat { anchor } => {
                                    let out: Vec<u64> = (v.start_step..=v.start_step + v.steps(t)).filter(|&k| crate::sim::boat_at(v, t, k).is_some_and(|b| b.anchor.is_some())).collect();
                                    assert_eq!(out.is_empty(), anchor.is_none());
                                    anchored |= anchor.is_some();
                                    passing |= anchor.is_none();
                                    if let Some(a) = anchor {
                                        line += &format!(" anchor {}-{} at x {:.1}", secs(out[0]), secs(out[out.len() - 1]), a.x);
                                    }
                                }
                                Detail::Dolphins { cx } => {
                                    let s = v.start_step;
                                    line += &format!(" dives {} {} {} at x {:.1} {:.1} {:.1}", secs(s), secs(s + 195), secs(s + 390), cx[0], cx[1], cx[2]);
                                }
                                Detail::Diver { piece, .. } => {
                                    let open: Vec<u64> = (v.start_step..=v.start_step + v.steps(t)).filter(|&k| crate::sim::diver_at(v, t, k).is_some_and(|d| d.lid > 0)).collect();
                                    line += &format!(" lid {}-{} at x {:.1}", secs(open[0]), secs(open[open.len() - 1]), sim.state.scene.pieces[piece].x);
                                }
                                Detail::None | Detail::Bottle { .. } => {}
                            }
                            line
                        }
                    }
                })
                .collect();
            assert_eq!(lines, want, "seed {seed} segment {segment}: {text}");
            kinds.extend(visits.iter().map(|v| v.kind));
        }
        for k in VisitorKind::ALL {
            assert!(kinds.contains(&k), "no {k:?} among the seeds");
        }
        assert!(anchored && passing, "a boat with and one without an anchor");
    }

    #[test]
    fn the_residents_report_walks_the_sim_for_the_cleaners_stops() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let picks = Picks { mode: Mode::On, force: vec![ResidentKind::Cleaner] };
        let mut sim = Sim::with_residents(World::build(&m, &c), 1, SEGMENT_STEPS, crate::calendar::LocalClock::none(), picks);
        let line = cleaner_stops(&mut sim, 1).expect("a cleaner");
        let stops: Vec<(f64, f64)> = line.strip_prefix("cleaner stops ").expect("stops").split(' ').filter_map(|s| s.split_once('-')).map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap())).collect();
        assert!(stops.len() >= 2 && stops.iter().all(|&(a, b)| (b - a - 12.0).abs() < 0.11 && b < 1800.0), "{line}");
    }

    #[test]
    fn the_residents_report_gives_when_glides_and_the_swap_end() {
        use crate::sim::residents::{Flounder, Hermit, Move};
        let (m, c) = fixtures::by_name("tiny").unwrap();
        let mut sim = Sim::with_residents(World::build(&m, &c), 1, 0, crate::calendar::LocalClock::none(), Picks::default());
        let r = &mut std::sync::Arc::make_mut(&mut sim.state.scene).residents;
        r.flounder = Some(Flounder { spots: vec![100.0, 300.0], moves: vec![Move { start_step: 900, from: 0, to: 1 }, Move { start_step: 3000, from: 1, to: 0 }] });
        r.hermit = Some(Hermit { x0: 100.0, x1: 170.0, legs: Vec::new(), spare_x: 112.0, swap: Some(300) });
        let text = residents_text(&sim.state, 1, 0);
        let line = |p: &str| text.lines().find(|l| l.starts_with(p));
        assert_eq!(line("flounder "), Some("flounder spots 100.0 300.0 moves 30.0-32.2 100.0-102.2"), "{text}");
        assert_eq!(line("hermit "), Some("hermit range 100.0-170.0 spare shell 112.0 swap 10.0-16.0"), "{text}");
    }

    #[test]
    fn unknown_fixture_is_an_error() {
        assert!(render_png(&a(&["--fixture", "nope"])).is_err());
    }
}
