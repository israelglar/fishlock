//! Local wall time without libc: dates from day counts (Howard Hinnant's civil algorithms) and the
//! lock's local clock. `local0` is the local wall time at step 0 as seconds since 1970-01-01 00:00
//! *local* (that is, unix seconds plus the UTC offset), so a step's date is plain integer math.
use super::dates::{is_birthday, MonthDay};
use crate::daylight::quantise;
use crate::sim::STEP_HZ;

pub const DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

/// Days since 1970-01-01 of a proleptic Gregorian date.
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let (m, d) = (i64::from(m), i64::from(d));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date `z` days after 1970-01-01.
pub fn civil_from_days(z: i64) -> Date {
    let z = z.clamp(-1_000_000_000, 1_000_000_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    Date { y: y as i32, m, d }
}

/// `YYYY-MM-DDTHH:MM` (local wall time) as local seconds; None unless it is a real date and minute.
pub fn parse_now(v: &str) -> Option<i64> {
    let b = v.trim().as_bytes();
    if b.len() != 16 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        b[r].iter().try_fold(0u32, |a, &c| c.is_ascii_digit().then(|| a * 10 + u32::from(c - b'0')))
    };
    let (y, m, d, hh, mm) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?);
    let y = i32::try_from(y).ok()?;
    if !(1..=12).contains(&m) || d == 0 || hh > 23 || mm > 59 {
        return None;
    }
    let days = days_from_civil(y, m, d);
    (civil_from_days(days) == Date { y, m, d }).then(|| days * DAY + i64::from(hh) * 3600 + i64::from(mm) * 60)
}

/// The lock's local time. `None` in `local0` means no calendar: no events at all (tests, renders by default).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalClock {
    pub local0: Option<i64>,
    /// Seconds east of UTC in force at step 0 (0 for `at`): what the moon needs to get back to UTC.
    pub utc_offset: i64,
    /// From the dates file (none without one): the dates the birthday heart comes on.
    pub birthdays: Vec<MonthDay>,
}

impl LocalClock {
    pub fn none() -> LocalClock {
        LocalClock::default()
    }
    pub fn at(local0: i64) -> LocalClock {
        LocalClock { local0: Some(local0), utc_offset: 0, birthdays: Vec::new() }
    }
    /// From the lock's epoch (unix ns) and the UTC offset in force then (seconds east).
    pub fn from_epoch(epoch_ns: u64, utc_offset: i64) -> LocalClock {
        LocalClock { utc_offset, ..LocalClock::at((epoch_ns / 1_000_000_000) as i64 + utc_offset) }
    }
    /// The same clock with these birthdays (the saver's from the dates file, `--dates` for renders).
    pub fn with_birthdays(self, birthdays: Vec<MonthDay>) -> LocalClock {
        LocalClock { birthdays, ..self }
    }
    pub fn is_birthday(&self, d: Date) -> bool {
        is_birthday(&self.birthdays, d)
    }
    /// Local seconds at global step `step`, whole seconds.
    pub fn secs_at(&self, step: u64) -> Option<i64> {
        self.local0.map(|s| s.saturating_add((step / STEP_HZ) as i64))
    }
    /// Unix seconds at global step `step`, whole seconds.
    pub fn utc_at(&self, step: u64) -> Option<i64> {
        self.secs_at(step).map(|s| s.saturating_sub(self.utc_offset))
    }
    pub fn date_at(&self, step: u64) -> Option<Date> {
        self.secs_at(step).map(|s| civil_from_days(s.div_euclid(DAY)))
    }
    /// Light hour at `step`, floored to the light step like the saver's own clock.
    pub fn light_hour(&self, step: u64) -> Option<f64> {
        let s = self.secs_at(step)?.rem_euclid(DAY);
        Some(quantise((s / 3600) as u32, ((s % 3600) / 60) as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_round_trip_and_match_known_days() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        assert_eq!(days_from_civil(2026, 12, 19), 20_806);
        assert_eq!(civil_from_days(20_806), Date { y: 2026, m: 12, d: 19 });
        assert_eq!(civil_from_days(-1), Date { y: 1969, m: 12, d: 31 });
        for z in -800_000..800_000i64 {
            if z % 997 != 0 { continue; }
            let d = civil_from_days(z);
            assert_eq!(days_from_civil(d.y, d.m, d.d), z, "{d:?}");
        }
        // Dec 31 -> Jan 1, and a leap day
        assert_eq!(civil_from_days(days_from_civil(2026, 12, 31) + 1), Date { y: 2027, m: 1, d: 1 });
        assert_eq!(civil_from_days(days_from_civil(2028, 2, 28) + 1), Date { y: 2028, m: 2, d: 29 });
    }

    #[test]
    fn parse_now_takes_local_date_and_minute() {
        let base = days_from_civil(2026, 12, 24) * DAY;
        assert_eq!(parse_now("2026-12-24T21:00"), Some(base + 21 * 3600));
        assert_eq!(parse_now(" 2026-12-24T00:05 "), Some(base + 300));
        assert_eq!(parse_now("2028-02-29T12:00"), Some(days_from_civil(2028, 2, 29) * DAY + 12 * 3600));
        for bad in ["", "2026-12-24", "2026-13-01T00:00", "2026-02-29T12:00", "2026-12-32T00:00",
                    "2026-12-24T24:00", "2026-12-24T12:60", "2026-12-24 21:00", "abcd-ef-ghTij:kl", "2026-1-1T1:1"] {
            assert_eq!(parse_now(bad), None, "{bad}");
        }
    }

    #[test]
    fn local_clock_gives_the_date_and_light_hour_of_each_step() {
        let c = LocalClock::at(days_from_civil(2026, 12, 31) * DAY + 23 * 3600 + 59 * 60);
        assert_eq!(c.date_at(0), Some(Date { y: 2026, m: 12, d: 31 }));
        // 60 s later (30 steps per second) it is New Year
        assert_eq!(c.date_at(60 * 30), Some(Date { y: 2027, m: 1, d: 1 }));
        assert_eq!(c.light_hour(0), Some(23.0 + 57.0 / 60.0));
        assert_eq!(c.light_hour(60 * 30), Some(0.0));
        assert_eq!(LocalClock::none().date_at(0), None);
        assert_eq!(LocalClock::none().light_hour(0), None);
        // from an epoch and an offset: 2026-12-19 12:00 UTC at +1 h is 13:00 local
        let epoch_ns = (days_from_civil(2026, 12, 19) * DAY + 12 * 3600) as u64 * 1_000_000_000;
        assert_eq!(LocalClock::from_epoch(epoch_ns, 3600).light_hour(0), Some(13.0));
    }

    #[test]
    fn birthdays_ride_on_the_clock() {
        use super::super::dates::MonthDay;
        let c = LocalClock::at(0).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        assert_eq!(c.local0, Some(0));
        assert!(c.is_birthday(Date { y: 2026, m: 3, d: 14 }) && !c.is_birthday(Date { y: 2026, m: 3, d: 15 }));
        assert!(LocalClock::none().birthdays.is_empty() && LocalClock::at(0).birthdays.is_empty());
    }
}
