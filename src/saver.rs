use crate::config::Config;
use crate::daylight;
use crate::monitors;
use crate::power::{Mode, PowerWatch};
use crate::present::{locate, pick_screen, window_format, Presenter};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{now_ns, step_index, Sim};
use crate::world::World;
use anyhow::{bail, Context, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

pub struct Params {
    pub epoch_ns: u64,
    pub seed: u64,
    pub renderer: String,
}

impl Params {
    /// FISHLOCK_EPOCH / FISHLOCK_SEED come from `fishlock-lock`; defaults keep instances in sync anyway.
    pub fn from_env() -> Params {
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.trim().parse::<u64>().ok());
        let renderer = if std::env::var("FISHLOCK_CALIBRATE").as_deref() == Ok("1") {
            "calibrate".to_string()
        } else {
            std::env::var("FISHLOCK_RENDERER").unwrap_or_else(|_| "pixel".into())
        };
        Params { epoch_ns: num("FISHLOCK_EPOCH").unwrap_or(0), seed: num("FISHLOCK_SEED").unwrap_or(0x0F15_410C), renderer }
    }
}

/// Accepts decimal or 0x-prefixed hex window ids.
pub fn parse_window(s: &str) -> Result<u32> {
    let s = s.trim();
    Ok(match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16)?,
        None => s.parse()?,
    })
}

fn sleep_checked(d: Duration, term: &AtomicBool) {
    let end = Instant::now() + d;
    while !term.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= end {
            break;
        }
        std::thread::sleep((end - now).min(Duration::from_millis(50)));
    }
}

/// How often a paused (display off) or idling saver checks its state.
pub const PAUSED_POLL: Duration = Duration::from_millis(500);

/// For permanent problems: exiting would make xsecurelock respawn us in a tight loop on every
/// monitor, so log once and wait for SIGTERM or the window going away.
fn idle(conn: &RustConnection, term: &AtomicBool, why: &str) -> Result<()> {
    eprintln!("fishlock: {why}; idling");
    while !term.load(Ordering::Relaxed) {
        while let Some(ev) = conn.poll_for_event()? {
            if matches!(ev, Event::DestroyNotify(_)) {
                return Ok(());
            }
        }
        sleep_checked(PAUSED_POLL, term);
    }
    Ok(())
}

pub fn run(window: u32) -> Result<()> {
    let term = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, term.clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, term.clone())?;
    // RESET_ON_AUTH_CLOSE is off; ignore SIGUSR1 rather than dying on it.
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, Arc::new(AtomicBool::new(false)))?;

    let params = Params::from_env();
    let (conn, _) = x11rb::connect(None).context("connect to X")?;
    let target = locate(&conn, window)?;
    // Selected before any idle path, so DestroyNotify always reaches us.
    // With picom running, xsecurelock's windows live in the composite overlay and are not
    // redirected: covered areas (auth dialog) lose their contents. Repaint fully on expose/map.
    conn.change_window_attributes(
        window,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY),
    )?;
    conn.flush()?;
    let monitors = monitors::query(&conn, target.root)?;
    let cfg = Config::load_default().unwrap_or_else(|e| {
        eprintln!("fishlock: bad layout config, using automatic placement: {e:#}");
        Config::default()
    });
    let world = World::build(&monitors, &cfg);
    eprintln!("fishlock: layout: {}", world.source);
    let Some(idx) = pick_screen(&world, &target.rect) else {
        return idle(&conn, &term, "window matches no monitor");
    };
    let alpha = match window_format(&conn, &target)? {
        Ok(a) => a,
        Err(e) => return idle(&conn, &term, &format!("unsupported window pixel format: {e:#}")),
    };
    let vp = Viewport::new(&world.screens[idx], target.rect.w, target.rect.h);
    let mut renderer = render::make(&params.renderer);
    renderer.prepare(&world, &vp);
    let mut fb = Framebuffer::new(target.rect.w, target.rect.h);
    let mut presenter = Presenter::new(&conn, &target, alpha)?;
    let start = now_ns();
    let (clock, forced) = daylight::local_clock(params.epoch_ns, start);
    let mut sim = Sim::with_clock(world, params.seed, step_index(params.epoch_ns, start), clock.clone());
    let mut power = PowerWatch::new();

    while !term.load(Ordering::Relaxed) {
        let frame_start = Instant::now();
        while let Some(ev) = conn.poll_for_event()? {
            match ev {
                Event::Expose(_) | Event::MapNotify(_) => renderer.invalidate(),
                // xsecurelock is done with this window: nothing left to draw on.
                Event::DestroyNotify(_) => return Ok(()),
                // Size changed under us: exit and let xsecurelock respawn us at the right size.
                Event::ConfigureNotify(c) if (c.width as i32, c.height as i32) != presenter.size() => {
                    eprintln!("fishlock: window resized to {}x{}; exiting", c.width, c.height);
                    return Ok(());
                }
                // Errors of unchecked requests land here; exit so xsecurelock respawns us.
                Event::Error(e) => {
                    eprintln!("fishlock: X error: {e:?}");
                    bail!("X error: {:?}", e.error_kind);
                }
                _ => {}
            }
        }
        let mode = power.poll(&conn);
        if mode == Mode::Paused {
            renderer.invalidate();
            sleep_checked(PAUSED_POLL, &term);
            continue;
        }
        // One clock read per loop: the step index and the light hour must agree.
        let now = now_ns();
        let step = step_index(params.epoch_ns, now);
        if sim.advance_to(step) {
            renderer.invalidate();
        }
        let dirty = renderer.draw(&sim.state, daylight::frame_hour(&clock, forced, step, now), &mut fb);
        if !dirty.is_empty() {
            presenter.push(&conn, &fb, &dirty)?;
        }
        let frame = Duration::from_secs_f64(1.0 / mode.fps() as f64);
        sleep_checked(frame.saturating_sub(frame_start.elapsed()), &term);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_ids_decimal_and_hex() {
        assert_eq!(parse_window("12345").unwrap(), 12345);
        assert_eq!(parse_window("0x3a00001").unwrap(), 0x3a0_0001);
        assert!(parse_window("nope").is_err());
    }
}
