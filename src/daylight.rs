//! Wall-clock hour for the light, shared by every saver.
//! The hour is local time floored to `LIGHT_STEP_MIN` minutes, so all savers
//! agree on the light and a step only changes every few minutes. The time is
//! an argument (the same clock as the step index), never read here. This is also the only place that reads
//! `FISHLOCK_NOW` and `FISHLOCK_DATES`, and that finds and reads the dates file (birthdays).

use crate::calendar::{parse_dates, parse_now, LocalClock, MonthDay};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Minutes per light step.
pub const LIGHT_STEP_MIN: u32 = 3;

/// `FISHLOCK_HOUR` value: a finite hour in 0..=24, anything else is ignored.
pub fn parse_override(v: Option<&str>) -> Option<f64> {
    let h: f64 = v?.trim().parse().ok()?;
    (h.is_finite() && (0.0..=24.0).contains(&h)).then_some(h)
}

/// Hour of day for local hour `h` and minute `m`, floored to the light step.
pub fn quantise(h: u32, m: u32) -> f64 {
    f64::from(h) + f64::from(m / LIGHT_STEP_MIN * LIGHT_STEP_MIN) / 60.0
}

fn local_hm(unix_ns: u64) -> Option<(u32, u32)> {
    let secs = libc::time_t::try_from(unix_ns / 1_000_000_000).ok()?;
    // SAFETY: tm is plain data, zeroed is valid; localtime_r only writes into it.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::localtime_r(&secs, &mut tm) };
    if r.is_null() {
        return None;
    }
    Some((u32::try_from(tm.tm_hour).ok()?, u32::try_from(tm.tm_min).ok()?))
}

/// Light hour for the instant `unix_ns`: the `FISHLOCK_HOUR` override if valid,
/// else local time floored to 3 minutes, else noon.
pub fn hour_at(unix_ns: u64) -> f64 {
    if let Some(h) = parse_override(std::env::var("FISHLOCK_HOUR").ok().as_deref()) {
        return h;
    }
    local_hm(unix_ns).map_or(12.0, |(h, m)| quantise(h, m))
}

/// Seconds east of UTC at unix time `secs` under the process's TZ; None if localtime_r fails.
pub fn utc_offset(secs: i64) -> Option<i64> {
    let t = libc::time_t::try_from(secs).ok()?;
    // SAFETY: tm is plain data, zeroed is valid; localtime_r only writes into it.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::localtime_r(&t, &mut tm) };
    if r.is_null() {
        return None;
    }
    Some(i64::from(tm.tm_gmtoff))
}

/// `FISHLOCK_NOW` (`YYYY-MM-DDTHH:MM`, local time), with a warning when it is set but bad.
pub fn now_override() -> Option<i64> {
    let raw = std::env::var_os("FISHLOCK_NOW")?;
    let parsed = raw.to_str().and_then(parse_now);
    if parsed.is_none() {
        eprintln!("fishlock: ignoring FISHLOCK_NOW={raw:?}");
    }
    parsed
}

/// Pure part of `local_clock`: `forced` is FISHLOCK_NOW's local seconds, `offset` the TZ offset
/// measured at the epoch (or at `now_ns` when the epoch is 0, as for `smoke` and `preview`).
pub fn clock_from(epoch_ns: u64, now_ns: u64, forced: Option<i64>, offset: Option<i64>) -> LocalClock {
    match forced {
        // The lock's step 0: identical for every saver of the lock.
        Some(local) if epoch_ns != 0 => LocalClock { utc_offset: offset.unwrap_or(0), ..LocalClock::at(local) },
        // No lock epoch (step 0 is 1970): the forced time is this saver's start.
        Some(local) => LocalClock { utc_offset: offset.unwrap_or(0), ..LocalClock::at(local - (now_ns / 1_000_000_000) as i64) },
        None => LocalClock::from_epoch(epoch_ns, offset.unwrap_or(0)),
    }
}

/// Largest dates file read, bytes: a birthday list is tiny, anything bigger is a mistake.
const DATES_MAX: u64 = 64 * 1024;

/// Where the dates file is: `FISHLOCK_DATES`, else `~/.config/fishlock/dates.toml` (as `FISHLOCK_CONFIG` for the layout).
pub fn dates_path_from(var: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    var.map(PathBuf::from).or_else(|| home.map(|h| PathBuf::from(h).join(".config/fishlock/dates.toml")))
}

/// Birthdays in the file at `path` and at most one warning. Missing: none, silently (spec 1). The file is opened with
/// `O_NONBLOCK` (a FIFO would block a plain `open`) and refused unless the open handle is a regular file.
pub fn read_birthdays(path: &Path) -> (Vec<MonthDay>, Option<String>) {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let refuse = |w: String| (Vec::new(), Some(w));
    let cannot = |e: std::io::Error| format!("cannot read the dates file ({}); no birthdays", e.kind());
    let file = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), None),
        Err(e) => return refuse(cannot(e)),
    };
    match file.metadata() {
        Ok(m) if m.is_file() => {}
        Ok(_) => return refuse("dates file is not a regular file; no birthdays".into()),
        Err(e) => return refuse(cannot(e)),
    }
    let mut bytes = Vec::new();
    if let Err(e) = file.take(DATES_MAX + 1).read_to_end(&mut bytes) {
        return refuse(cannot(e));
    }
    if bytes.len() as u64 > DATES_MAX {
        return refuse(format!("dates file is over {DATES_MAX} bytes; no birthdays"));
    }
    match String::from_utf8(bytes) {
        Ok(text) => parse_dates(&text),
        Err(_) => refuse("dates file is not valid UTF-8; no birthdays".into()),
    }
}

/// `read_birthdays`, with its warning on stderr.
pub fn load_birthdays(path: &Path) -> Vec<MonthDay> {
    let (birthdays, warning) = read_birthdays(path);
    if let Some(w) = warning {
        eprintln!("fishlock: {w}");
    }
    birthdays
}

/// The birthdays at `path`, only when the zone offset is real: if `localtime_r` failed the clock runs at offset 0 and
/// there are no birthdays (spec 1).
fn birthdays_if(offset: Option<i64>, path: Option<PathBuf>) -> Vec<MonthDay> {
    match (offset, path) {
        (Some(_), Some(p)) => load_birthdays(&p),
        _ => Vec::new(),
    }
}

/// The calendar clock of this lock, and whether FISHLOCK_NOW forced it (then the light follows it).
pub fn local_clock(epoch_ns: u64, now_ns: u64) -> (LocalClock, bool) {
    let at = if epoch_ns == 0 { now_ns } else { epoch_ns } / 1_000_000_000;
    let forced = now_override();
    let offset = utc_offset(at as i64);
    let birthdays = birthdays_if(offset, dates_path_from(std::env::var_os("FISHLOCK_DATES"), std::env::var_os("HOME")));
    (clock_from(epoch_ns, now_ns, forced, offset).with_birthdays(birthdays), forced.is_some())
}

/// The light hour for a frame: FISHLOCK_HOUR wins; with FISHLOCK_NOW the light follows the forced
/// clock; else the local clock as before.
pub fn frame_hour(clock: &LocalClock, forced: bool, step: u64, now_ns: u64) -> f64 {
    let override_h = parse_override(std::env::var("FISHLOCK_HOUR").ok().as_deref());
    pick_hour(override_h, clock, forced, step).unwrap_or_else(|| if forced { 12.0 } else { hour_at(now_ns) })
}

/// The hour choice, pure: an explicit override wins; else a forced clock gives its light hour;
/// else None, meaning "use the wall clock".
pub fn pick_hour(override_h: Option<f64>, clock: &LocalClock, forced: bool, step: u64) -> Option<f64> {
    override_h.or_else(|| if forced { clock.light_hour(step) } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pick_hour_prefers_override_then_forced_clock_then_wall_clock() {
        let c = LocalClock::at(13 * 3600);
        assert_eq!(pick_hour(Some(5.0), &c, true, 0), Some(5.0));
        assert_eq!(pick_hour(None, &c, true, 0), Some(13.0));
        assert_eq!(pick_hour(None, &c, false, 0), None);
    }

    #[test]
    fn utc_offset_is_a_real_zone_offset() {
        let o = utc_offset(1_800_000_000).expect("localtime_r");
        assert!(o.abs() <= 14 * 3600, "{o}");
    }

    #[test]
    fn clock_from_uses_the_epoch_and_offset() {
        let e = 1_800_000_000 * 1_000_000_000u64;
        assert_eq!(clock_from(e, e + 5, None, Some(3600)), LocalClock::from_epoch(e, 3600));
        assert_eq!(clock_from(e, e + 5, None, None), LocalClock::from_epoch(e, 0));
    }

    #[test]
    fn a_forced_time_is_step_zero_whatever_the_start_time() {
        let local = parse_now("2026-12-24T22:00").unwrap();
        let e = 1_800_000_000 * 1_000_000_000u64;
        let late = e + 600 * 1_000_000_000;
        assert_eq!(clock_from(e, e, Some(local), Some(0)), LocalClock::at(local));
        // the start time does not matter; the offset is kept (see the next test)
        assert_eq!(clock_from(e, late, Some(local), Some(0)).local0, clock_from(e, e, Some(local), Some(3600)).local0);
    }

    #[test]
    fn a_forced_clock_keeps_the_measured_offset() {
        let local = parse_now("2026-12-24T22:00").unwrap();
        let e = 1_800_000_000 * 1_000_000_000u64;
        let c = clock_from(e, e, Some(local), Some(3600));
        assert_eq!(c.utc_offset, 3600);
        assert_eq!(c.local0, clock_from(e, e, Some(local), Some(0)).local0);
    }

    #[test]
    fn without_an_epoch_the_forced_time_is_the_savers_start() {
        let local = parse_now("2026-12-24T22:00").unwrap();
        let n = 100 * 1_000_000_000u64;
        assert_eq!(clock_from(0, n, Some(local), None), LocalClock::at(local - 100));
    }

    #[test]
    fn override_accepts_hours_only() {
        assert_eq!(parse_override(Some("7.5")), Some(7.5));
        assert_eq!(parse_override(Some(" 0 ")), Some(0.0));
        assert_eq!(parse_override(Some("24")), Some(24.0));
        for bad in ["", "abc", "25", "-1", "NaN", "inf", "1e999", "12h"] {
            assert_eq!(parse_override(Some(bad)), None, "{bad}");
        }
        assert_eq!(parse_override(None), None);
    }

    #[test]
    fn quantise_floors_to_three_minutes() {
        assert_eq!(quantise(10, 0), 10.0);
        assert_eq!(quantise(10, 2), 10.0);
        assert_eq!(quantise(10, 3), 10.05);
        assert_eq!(quantise(10, 59), 10.0 + 57.0 / 60.0);
        assert_eq!(quantise(23, 59), 23.0 + 57.0 / 60.0);
    }

    #[test]
    fn clock_read_is_sane_and_stepped() {
        if std::env::var("FISHLOCK_HOUR").is_ok() {
            return;
        }
        let h = hour_at(1_800_000_000 * 1_000_000_000);
        assert!((0.0..24.0).contains(&h));
        let minutes = (h * 60.0).round() as u32;
        assert_eq!(minutes % LIGHT_STEP_MIN, 0);
        // seconds inside one 3-minute step do not move the hour
        assert_eq!(h, hour_at((1_800_000_000 + 1) * 1_000_000_000));
    }

    #[test]
    fn the_dates_file_is_found_like_the_layout_file() {
        assert_eq!(dates_path_from(Some("/tmp/d.toml".into()), Some("/home/x".into())), Some(PathBuf::from("/tmp/d.toml")));
        assert_eq!(dates_path_from(None, Some("/home/x".into())), Some(PathBuf::from("/home/x/.config/fishlock/dates.toml")));
        assert_eq!(dates_path_from(None, None), None);
    }

    #[test]
    fn reading_the_dates_file_is_quiet_when_missing_and_warns_once_when_bad() {
        use crate::calendar::MonthDay;
        let dir = std::env::temp_dir().join(format!("fishlock-daylight-dates-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(read_birthdays(&dir.join("missing.toml")), (Vec::new(), None));
        let good = dir.join("good.toml");
        std::fs::write(&good, "[[birthday]]\ndate = \"03-14\"\nname = \"Zeferino\"\n").unwrap();
        assert_eq!(read_birthdays(&good), (vec![MonthDay { m: 3, d: 14 }], None));
        let latin1 = dir.join("latin1.toml");
        std::fs::write(&latin1, b"[[birthday]]\ndate = \"03-14\"\nname = \"Z\xe9\"\n").unwrap();
        let (b, w) = read_birthdays(&latin1);
        assert!(b.is_empty() && w.is_some());
        let big = dir.join("big.toml");
        std::fs::write(&big, "#".repeat(DATES_MAX as usize + 10)).unwrap();
        assert!(read_birthdays(&big).1.is_some());
        // a cut inside a multibyte char (the 64 KiB + 1 read ends mid "é") is the size warning, not an encoding one
        let cut = dir.join("cut.toml");
        std::fs::write(&cut, format!("{}{}", "#".repeat(DATES_MAX as usize), "é".repeat(8))).unwrap();
        let (b, w) = read_birthdays(&cut);
        assert!(b.is_empty() && w.is_some_and(|w| w.contains("over")), "size warning for a cut multibyte file");
        let not_file = |p: &Path| read_birthdays(p).1.is_some_and(|w| w.contains("not a regular file"));
        assert!(not_file(&dir), "a directory");
        // a FIFO is never opened (opening one blocks until a writer comes)
        let fifo = dir.join("fifo.toml");
        let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: c is a valid NUL-terminated path; mkfifo only creates the node.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(not_file(&fifo), "a FIFO");
        // no real zone offset (localtime_r failed): offset 0 and no birthdays (spec 1)
        assert_eq!(birthdays_if(Some(3600), Some(good.clone())), vec![MonthDay { m: 3, d: 14 }]);
        assert!(birthdays_if(None, Some(good)).is_empty());
        assert!(birthdays_if(Some(0), None).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
