//! Wall-clock hour for the light, shared by every saver.
//! The hour is local time floored to `LIGHT_STEP_MIN` minutes, so all savers
//! agree on the light and a step only changes every few minutes. The time is
//! an argument (the same clock as the step index), never read here.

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
