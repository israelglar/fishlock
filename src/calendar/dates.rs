//! The user's dates file (`~/.config/fishlock/dates.toml`, spec 1): birthdays as month and day, read leniently so one bad
//! entry is skipped and the rest kept. Names are never drawn and never put in a warning: warnings give entry numbers.
use super::clock::{civil_from_days, days_from_civil, Date};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonthDay {
    pub m: u32,
    pub d: u32,
}

/// `MM-DD`, any day some year has (Feb 29 included).
pub fn month_day(v: &str) -> Option<MonthDay> {
    let b = v.trim().as_bytes();
    if b.len() != 5 || b[2] != b'-' || ![0, 1, 3, 4].iter().all(|&i| b[i].is_ascii_digit()) {
        return None;
    }
    let n = |i: usize| u32::from(b[i] - b'0') * 10 + u32::from(b[i + 1] - b'0');
    let (m, d) = (n(0), n(3));
    // 2000 is a leap year, so Feb 29 round-trips.
    ((1..=12).contains(&m) && d >= 1 && civil_from_days(days_from_civil(2000, m, d)) == Date { y: 2000, m, d }).then_some(MonthDay { m, d })
}

/// Birthdays in `text` (a dates.toml), sorted and without repeats, and at most one warning line.
pub fn parse_dates(text: &str) -> (Vec<MonthDay>, Option<String>) {
    let table: toml::Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            let line = e.span().map_or(0, |s| text.as_bytes()[..s.start.min(text.len())].iter().filter(|&&b| b == b'\n').count() + 1);
            return (Vec::new(), Some(format!("dates file is not valid TOML (line {line}); no birthdays")));
        }
    };
    let Some(list) = table.get("birthday") else { return (Vec::new(), None) };
    let Some(list) = list.as_array() else {
        return (Vec::new(), Some("dates file: `birthday` is not a list of [[birthday]] tables; no birthdays".into()));
    };
    let (mut out, mut bad) = (Vec::new(), Vec::new());
    for (i, e) in list.iter().enumerate() {
        match e.as_table().and_then(|t| t.get("date")).and_then(|d| d.as_str()).and_then(month_day) {
            Some(md) => out.push(md),
            None => bad.push(i + 1),
        }
    }
    out.sort();
    out.dedup();
    let warning = (!bad.is_empty()).then(|| {
        let shown: Vec<String> = bad.iter().take(10).map(|n| n.to_string()).collect();
        let more = if bad.len() > 10 { format!(" and {} more", bad.len() - 10) } else { String::new() };
        format!("dates file: skipped [[birthday]] entries {}{more}: each needs date = \"MM-DD\"", shown.join(", "))
    });
    (out, warning)
}

/// `d` is one of `birthdays`; a Feb 29 birthday counts on Feb 28 in years without a Feb 29.
pub fn is_birthday(birthdays: &[MonthDay], d: Date) -> bool {
    let leap = civil_from_days(days_from_civil(d.y, 2, 28) + 1).d == 29;
    birthdays.iter().any(|b| (b.m, b.d) == (d.m, d.d) || !leap && (b.m, b.d) == (2, 29) && (d.m, d.d) == (2, 28))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn md(m: u32, d: u32) -> MonthDay {
        MonthDay { m, d }
    }

    #[test]
    fn month_day_accepts_real_days_only() {
        assert_eq!(month_day("01-31"), Some(md(1, 31)));
        assert_eq!(month_day(" 02-29 "), Some(md(2, 29)));
        assert_eq!(month_day("12-01"), Some(md(12, 1)));
        for bad in ["02-30", "04-31", "00-10", "13-01", "12-00", "1-01", "01/01", "ab-cd", "", "01-011"] {
            assert_eq!(month_day(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_birthdays_and_skips_bad_entries_without_naming_anyone() {
        let text = r#"
[[birthday]]
date = "03-14"
name = "Zeferino"

[[birthday]]
date = "3-14"
name = "Zulmira"

[[birthday]]
name = "Zacarias"

[[birthday]]
date = "02-29"

[[birthday]]
date = "13-01"
name = "Zelia"

[[birthday]]
date = "03-14"
"#;
        let (b, w) = parse_dates(text);
        assert_eq!(b, vec![md(2, 29), md(3, 14)]);
        let w = w.expect("one warning");
        assert!(w.contains("2, 3, 5"), "{w}");
        assert!(!w.contains('Z') && !w.contains('\n'), "{w}");
    }

    #[test]
    fn bad_toml_is_one_warning_and_no_birthdays() {
        let (b, w) = parse_dates("[[birthday]]\ndate = \"03-14\"\nname = \"Zeferino\nbroken = ");
        assert!(b.is_empty());
        let w = w.expect("a warning");
        assert!(w.contains("line") && !w.contains("Zeferino") && !w.contains("broken") && !w.contains('\n'), "{w}");
    }

    #[test]
    fn no_list_is_silent_and_a_wrong_list_warns() {
        assert_eq!(parse_dates(""), (Vec::new(), None));
        assert_eq!(parse_dates("other = 1\n"), (Vec::new(), None));
        let (b, w) = parse_dates("birthday = \"03-14\"\n");
        assert!(b.is_empty() && w.is_some());
        let (b, w) = parse_dates("birthday = [1, 2]\n");
        assert!(b.is_empty() && w.is_some_and(|w| w.contains("1, 2")));
    }

    #[test]
    fn a_feb_29_birthday_falls_on_feb_28_in_other_years() {
        let b = [md(2, 29)];
        let d = |y, m, d| Date { y, m, d };
        assert!(is_birthday(&b, d(2027, 2, 28)));
        assert!(!is_birthday(&b, d(2028, 2, 28)));
        assert!(is_birthday(&b, d(2028, 2, 29)));
        assert!(!is_birthday(&b, d(2027, 3, 1)));
        assert!(is_birthday(&[md(3, 14)], d(1999, 3, 14)) && !is_birthday(&[], d(1999, 3, 14)));
        // 2100 is not a leap year
        assert!(is_birthday(&b, d(2100, 2, 28)));
    }
}
