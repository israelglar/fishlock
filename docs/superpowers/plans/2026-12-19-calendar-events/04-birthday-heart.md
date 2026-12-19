# Phase 04 — Birthdays and the birthday heart

Spec sections: 1 (clock, overrides incl. `--dates`, `FISHLOCK_DATES`, `dates.toml`), 2 (schedule, `Events::heart`, per-step
dates), 3.4 (birthday heart), 4 (rendering), 5 (failure behaviour), 6 (heart, determinism, cost, by eye), Known landmines.
Read `00-index.md` ground rules first. Phases 01-03 are done: `src/calendar/{clock,schedule,fireworks,moon}.rs`,
`Scene::events`, `Window` (with `contains`), `--now`, `LocalClock::{local0, utc_offset}`.

Result: on a local date listed in `~/.config/fishlock/dates.toml` (or `$FISHLOCK_DATES`), every 30-minute segment has one
11-second moment at a random time when the tetras or the silvers (whichever the tank has more of) rush from up to about
half a metre away to points on a 105 mm heart (was 90, changed at the gate) on one screen, sit there for 5 s with slow tails and a 0.6 mm bob, and scatter.
No name is ever drawn or logged. `render-png` and `state-hash` read a dates file only with `--dates PATH`. This is the
only calendar event that moves fish, so it is the only one with sim state: `State::heart: Option<HeartRun>`, hashed.

**Never** create, edit, read or `cat` `~/.config/fishlock/dates.toml` (Israel's private file). Tests and renders use temp
files and `--dates`. (`scripts/install.sh` runs `smoke`, which runs the saver, which reads it as designed: that is fine.)

## Measured before writing this plan

Scratch probe `/tmp/fishlock-p04/probe` (a crate with `fishlock = { path = ... }`, FACTS.md): 50 seeds per fixture, a
heart planned at a random step with the probe's own copy of the rules below (`terrain.solid` checks standing in for
`Water::open_near`), and a straight-line ease-out gather with the speed cap, rock blocking the move.

| | docked | row3 | under-seam | wide-right | wide-left | stacked |
|---|---|---|---|---|---|---|
| tetras / silvers per tank (mean) | 17.8 / 18.2 | 17.3 / 18.7 | 16.8 / 17.2 | 12.4 / 13.6 | 13.3 / 12.7 | 14.3 / 14.7 |
| spec rules, no line rule: hearts / with >= 80% arrived | 50 / 32 | 46 / 46 | 50 / 47 | 50 / 50 | 50 / 50 | 50 / 50 |
| **spec rules + clear line (chosen)**: hearts / >= 80% arrived | **49 / 49** | **46 / 46** | 50 / 50 | 50 / 50 | 50 / 50 | 50 / 50 |
| same, window at steps 600-6000 (the test's) | 48 / 48 | 49 / 49 | 48 / 48 | 50 / 50 | 50 / 50 | 50 / 50 |
| `GATHER_SPEED` 2.5 + clear line | 45 / 45 | 40 / 40 | 48 / 48 | 45 / 45 | 47 / 47 | 50 / 50 |
| `GATHER_SPEED` 1.6 (the spec's "54 mm/s") + clear line | 31 | 35 | 39 | 34 | 36 | 39 |

- **This plan's code, applied task by task in a scratch worktree before handing it over:** after each of tasks 1-7
  `cargo build --all-targets` has no warning, and the lib tests pass after tasks 2, 4 and 5; at the end the full
  `cargo test` is green (460 lib tests + every integration test, the snapshots untouched), `cargo clippy --all-targets`
  gives the same per-file warning counts as before the phase (none in `dates.rs` or `heart.rs`); the spec test forms
  hearts in docked 48/50, row3 49/50, under-seam 48/50, wide-right / wide-left / stacked 50/50, the small fixtures 0,
  every one with >= 80% arrived and its arrived fish facing fully one way; heart sizes are even (18, 26 on the
  heartfind cases); the three event-free hashes below unchanged; release budget: a segment with a heart fast-forwards
  in 0.197 s (docked) and 0.137 s (row3); cross-process heart test green.
- Worst share of a heart's fish arriving within 3 mm, chosen rules: 94% (docked), 96% (under-seam), else 100%.
- Paths with the chosen rules: mean 360 mm, max 845 mm, 64% over 300 mm. With 2.5x: mean 250 mm, max 500 mm.
- Fixtures `mobile`, `tiny`, `small`, `lowres` (3.5-4 of each species), `wide-only` (9), `below-one` (10), `mirrored` (7)
  never reach 12 fish of one species: no hearts there, as the spec's minimum implies.
- Planning one heart (105 candidate centres on docked, release, 50 seeds per fixture): mean 1.5-3.6 ms, worst 7.2 ms
  (under-seam), once per window.
- Heart curve `x = 16 sin^3 t, y = 13 cos t - 5 cos 2t - 2 cos 3t - cos 4t`: height / width 0.904 (90 mm wide = 81 mm
  tall), outline 287 mm long. Points by arc length starting at the top dip: neighbour gaps within 1-3% of each other for
  even counts (a half-step offset put two points 3 mm apart round the dip). Odd counts put the two points either side
  of the bottom tip at 0.33-0.48 of the mean gap (two fish overlapping at the tip), so a heart always has an even
  number of fish (see Decisions). Sorting fish and points by angle and
  picking the best rotation leaves 0 crossing paths for a ring of fish, but 10-57 crossing pairs (of 66-435) when the
  school sits to one side; swapping crossing pairs ("untangle", at most 4n passes) leaves 0.
- Event-free hashes today: `state-hash --fixture docked --seed 7 --step 3000` `7677951f336af9c9`, `--step 60000`
  `59b9529036607118`, `--fixture row3 --seed 3 --step 30000` `bd00de4fb7a841ce`. They must not change in this phase.

## Decisions taken in this phase (also in `00-index.md` deviations, task 7)

- **The gather keeps the spec's multipliers, not its millimetres.** The spec's "about 54 mm/s, reach about 230 mm" used a
  13.5 mm/s cruise (the clownfish's); tetras cruise 34.5 mm/s (x 0.85-1.15 per fish) and silvers 45. So the cap is
  4 x cruise (about 138 mm/s for a tetra) and the reach 0.7 x 4 x cruise x 6 s (about 580 mm). The literal 54 mm/s
  forms hearts in only 31/50 seeds on docked. `GATHER_SPEED` joins `REACH_SHARE` and `MIN_FISH` as a knob; if the rush
  looks wrong on renders, 2.5 is the fallback (row3 then forms in exactly 40/50: the test's floor).
- **Clear-line rule (not in the spec).** A fish counts as within reach only if the straight line from it to the heart's
  centre is water (`!solid` every 4 mm, and 2 mm under it). Without it, fish in docked's laptop trench were picked for
  hearts on the externals and 18 of 50 hearts had under 80% arrive.
- **Reach is measured to the heart's centre** (the outline is at most 45 mm from it, inside the 0.7 margin): it decides
  the candidates before any point exists. Then each fish must also have a clear line to **its own** point: fish that
  do not are dropped and the points re-spaced (`fit`, at most 3 rounds, still >= 12 fish). Found while checking this
  plan: with the less-swimming tie-break, docked seed 7 had 4 of 18 fish below a rock lip whose line to the centre was
  clear but to their point was not (14 of 18 arrived, under the 80% floor). Candidates are ranked by the count `fit`
  keeps, not by the raw within-reach count.
- **Even counts only** (the spec says 12-30). An odd count puts two fish overlapping beside the tip, so each `fit` round
  first drops the farthest fish when the count is odd (13 becomes 12; 11 is already too few). Hearts have 12, 14, .. 30.
- **Species tie goes to the tetra** (the bigger fish reads better). **Candidate ties:** more fish, then the larger
  screen, then the least swimming (sum of the fish's distances to the centre). "First in grid order" was tried first:
  the reach covers most of a screen, so many centres tie on count and every heart sat on a screen's top row; the
  distance key puts the heart where its school is (docked/row3 centres measured at 112-224 mm down a 336 mm screen).
- **Smallest heart 45 mm wide** (the spec has no floor). A screen that cannot fit a 45 mm heart with its 15 mm margin
  offers no centres. No fixture's screen is that small; the 105 mm heart fits every screen of every fixture.
- **Window on one date.** The whole window (gather start to hold end) lies on one birthday's local date. A segment
  that crosses midnight draws only from its birthday side (or either side when both days are birthdays). Gather starts
  are drawn uniformly over what is allowed, lane `HEART_LANE`.
- **`State::heart` covers the window's local steps.** The run is planned in the step that *reaches* the window's start
  (after `local_step += 1`), from the positions at that step, and dropped in the step that reaches its end. So a State
  at local step `s` has `Some` exactly when `start <= s < end` (and a heart formed).
- **Motion:** gather = ease-out toward the point (`v = 2 d / t_left`, arriving 0.5 s before the hold, then sitting
  still), capped at 4 x cruise, through `confine` (rock and home still apply). Hold = point plus a vertical bob of
  0.6 mm (period 1.6 s, phase per fish), facing frozen. Scatter = cruise speed straight away from the centre.
  Participants skip `move_fish` (they still draw their wander number, so everyone else's stream is unchanged). In the
  gather's last `SETTLE` a fish too slow to turn by its swim finishes any half turn toward the way it faces, so no fish
  holds the heart squashed mid-turn (`TURN_PER_STEP` is 1/6 a step: a whole half turn fits in the 15 settle steps).
- **Points:** start at the top dip, spaced by arc length, assigned by angle round the fish's centre and the heart's
  centre with the cheapest rotation, then any two crossing paths swap points ("so paths do not cross").
- **Renderer:** participants beat their tails at 1/3 x from the hold's start (continuous at that instant); facing is
  the sim's and does not change in the hold, so the renderer needs nothing else. **`HOLD_BEAT` is exactly 1/3, not a
  knob:** the slow clock falls `5 s x 2/3` behind, which is 20 swim frames at the 1x rate and 28 at the 1.4x rate
  (tetras and silvers), both whole 4-frame cycles, so when the run ends and the fish's clock is the state's again it
  shows the frame it was already on: no jump, and nothing to remember after the hold. 0.35 jumped 19.5 / 27.3 frames.
- **`LocalClock` gets `birthdays: Vec<MonthDay>`.** It is `Clone`, not `Copy`, already; the schedule takes `&LocalClock`
  and the saver clones it once, so a `Vec` costs nothing. `none()` and `at()` have none; `with_birthdays(v)` adds them.
- **`dates.toml` is parsed as a `toml::Table`** (in `toml` 1.x, `Value::from_str` parses one value, not a document), then
  read dynamically, so one bad entry is skipped and the rest kept. Warnings give entry numbers and the TOML error's
  line, never file text. Files over 64 KiB are refused with a warning. A missing default file is silent;
  `FISHLOCK_DATES` is found like `FISHLOCK_CONFIG`.
- **`--dates` needs `--now`** (without a clock there are no events), and a `--dates` path that is not a regular file is
  an error (a typo in a flag should not pass silently); the file is then read by `daylight::load_birthdays`, the saver's
  own reader (same 64 KiB cap, same warnings).
- **Not a regular file** (a FIFO, a directory, a device) at the dates path: one warning, no birthdays, and it is never
  opened (`std::fs::metadata` first: opening a FIFO would block the saver). **No birthdays without a real UTC offset:**
  when `localtime_r` fails the clock runs at offset 0 and the dates file is not read (spec 1).
- **Tests:** the all-fixtures x 50-seeds heart test moves each window to a seed-varied step in 600..6000 (as
  `with_forced_visit` replaces visits) so it does not fast-forward whole segments; one more test runs the scheduled
  window. The budget test uses `Sim::with_clock` (default population) because there is no clock-plus-population builder.

## Files

| File | Responsibility |
|---|---|
| Create `src/calendar/dates.rs` | `MonthDay`, `month_day`, `parse_dates`, `is_birthday` |
| Modify `src/calendar/clock.rs` | `LocalClock::birthdays`, `with_birthdays`, `is_birthday` |
| Modify `src/calendar/mod.rs` | module, re-exports |
| Modify `src/daylight.rs` | `dates_path_from`, `read_birthdays`, `load_birthdays`, `birthdays_if`; `local_clock` adds birthdays |
| Modify `src/cli.rs` | `parse_clock` (`--now` + `--dates`), `USAGE` |
| Modify `src/calendar/schedule.rs` | `Events::heart`, hash, `heart_window`, `HEART_LANE` |
| Create `src/sim/heart.rs` | constants, `HeartRun`, `Curve`, planning, `update`, `drive`, `scatter` |
| Modify `src/sim/mod.rs` | `mod heart`, re-exports, `State::heart`, hash, every-field test |
| Modify `src/sim/scene.rs` | `heart: None` in both `State` literals |
| Modify `src/sim/step.rs` | `heart::update` after the step, participants skip `move_fish`, `turn_to`, `confine` shared |
| Modify `src/render/pixel/fish.rs`, `mod.rs` | `beat_time`; `fish()` uses it; render tests |
| Modify `tests/{cross_process,budget,cost}.rs` | determinism, budget, `record_heart_cost` |
| Modify `README.md`, `00-index.md`, progress, `FACTS.md` | docs (task 7) |

## Numbers

```rust
// src/sim/heart.rs
pub const HEART_GATHER_STEPS: u64 = 6 * STEP_HZ;
pub const HEART_HOLD_STEPS: u64 = 5 * STEP_HZ;
const GATHER_SPEED: f64 = 4.0;   // x cruise, the gather's cap (spec 3.4)
const REACH_SHARE: f64 = 0.7;    // reach = REACH_SHARE * GATHER_SPEED * cruise * 6 s
const MIN_FISH: usize = 12;
const MAX_FISH: usize = 30;
const WIDTH: f64 = 105.0;        // mm (was 90, changed at the gate)
const MARGIN: f64 = 15.0;        // mm inside the screen's visible area
const MIN_WIDTH: f64 = 45.0;     // mm
const GRID: (usize, usize) = (7, 5);
const CLEAR: f64 = 6.0;          // mm of open water under an outline point (Water::open_near)
const LINE_STEP: f64 = 4.0;      // mm between clear-line samples
const LINE_GAP: f64 = 2.0;       // mm kept under the line (step.rs's M)
const SETTLE: f64 = 0.5;         // s: arrive this long before the hold
const WOBBLE: f64 = 0.6;         // mm, vertical bob in the hold (spec: at most 1)
const WOBBLE_PERIOD: f64 = 1.6;  // s
const TURN_MIN: f64 = 2.0;       // mm/s: slower than this sideways, a gathering fish does not turn
const SAMPLES: usize = 720;      // heart curve samples
const FIT_ROUNDS: usize = 3;       // drop-and-refit rounds when a fish cannot reach its own point
// src/calendar/schedule.rs. Lanes must be unique; no comment after the value (the lane test reads the line).
const HEART_LANE: u64 = 0x4EA2_0001;
const HEART_FIRST_SECS: u64 = 20;
const HEART_LAST_SECS: u64 = 30;
// src/render/pixel/fish.rs
const HOLD_BEAT: f64 = 1.0 / 3.0;  // exactly: the slow clock's lag is whole 4-frame cycles
// src/daylight.rs
const DATES_MAX: u64 = 64 * 1024;
```

---

### Task 0: Commit this plan

- [ ] `git add docs/superpowers/plans/2026-12-19-calendar-events/04-birthday-heart.md docs/superpowers/progress/2026-12-19-calendar-events.md`
  and commit `docs: phase 04 plan`. Task 7's gate diffs from this commit
  (`git log -1 --format=%H --grep '^docs: phase 04 plan$'`).

### Task 1: `dates.toml` and birthdays on the clock

**Files:** create `src/calendar/dates.rs`; modify `src/calendar/clock.rs`, `src/calendar/mod.rs`, `src/daylight.rs`.

- [ ] **Step 1: failing tests.** In `src/calendar/dates.rs` (new file, module doc below, tests at the bottom):

```rust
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
```

  In `clock.rs` tests:

```rust
    #[test]
    fn birthdays_ride_on_the_clock() {
        use super::super::dates::MonthDay;
        let c = LocalClock::at(0).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        assert_eq!(c.local0, Some(0));
        assert!(c.is_birthday(Date { y: 2026, m: 3, d: 14 }) && !c.is_birthday(Date { y: 2026, m: 3, d: 15 }));
        assert!(LocalClock::none().birthdays.is_empty() && LocalClock::at(0).birthdays.is_empty());
    }
```

  In `daylight.rs` tests (temp files only; never the real config dir):

```rust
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
```

- [ ] **Step 2: run red.** `cargo test dates` and `cargo test birthdays_ride` fail to compile (no `dates` module, no
  `with_birthdays`, no `birthdays_if`). Expected: compile errors naming those items.
- [ ] **Step 3: implement.** `src/calendar/dates.rs`:

```rust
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
```

  `clock.rs`: `use super::dates::{is_birthday, MonthDay};`; `LocalClock` gets
  `/// From the dates file (none without one): the dates the birthday heart comes on. pub birthdays: Vec<MonthDay>,`;
  `at` becomes `LocalClock { local0: Some(local0), utc_offset: 0, birthdays: Vec::new() }`; add

```rust
    /// The same clock with these birthdays (the saver's from the dates file, `--dates` for renders).
    pub fn with_birthdays(self, birthdays: Vec<MonthDay>) -> LocalClock {
        LocalClock { birthdays, ..self }
    }
    pub fn is_birthday(&self, d: Date) -> bool {
        is_birthday(&self.birthdays, d)
    }
```

  `calendar/mod.rs`: `pub mod dates;` and `pub use dates::{is_birthday, month_day, parse_dates, MonthDay};`.
  `daylight.rs` (imports `crate::calendar::{parse_dates, parse_now, LocalClock, MonthDay}`, `std::ffi::OsString`,
  `std::path::{Path, PathBuf}`):

```rust
/// Largest dates file read, bytes: a birthday list is tiny, anything bigger is a mistake.
const DATES_MAX: u64 = 64 * 1024;

/// Where the dates file is: `FISHLOCK_DATES`, else `~/.config/fishlock/dates.toml` (as `FISHLOCK_CONFIG` for the layout).
pub fn dates_path_from(var: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    var.map(PathBuf::from).or_else(|| home.map(|h| PathBuf::from(h).join(".config/fishlock/dates.toml")))
}

/// Birthdays in the file at `path` and at most one warning. Missing: none, silently (spec 1). Anything but a regular
/// file (a FIFO would block `open`) is refused before it is opened.
pub fn read_birthdays(path: &Path) -> (Vec<MonthDay>, Option<String>) {
    use std::io::Read;
    let refuse = |w: String| (Vec::new(), Some(w));
    let cannot = |e: std::io::Error| format!("cannot read the dates file ({}); no birthdays", e.kind());
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), None),
        Err(e) => return refuse(cannot(e)),
        Ok(m) if !m.is_file() => return refuse("dates file is not a regular file; no birthdays".into()),
        Ok(_) => {}
    }
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => return refuse(cannot(e)),
    };
    let mut text = String::new();
    match file.take(DATES_MAX + 1).read_to_string(&mut text) {
        Ok(n) if n as u64 > DATES_MAX => refuse(format!("dates file is over {DATES_MAX} bytes; no birthdays")),
        Ok(_) => parse_dates(&text),
        Err(e) => refuse(cannot(e)),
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
```

  and `local_clock` becomes:

```rust
pub fn local_clock(epoch_ns: u64, now_ns: u64) -> (LocalClock, bool) {
    let at = if epoch_ns == 0 { now_ns } else { epoch_ns } / 1_000_000_000;
    let forced = now_override();
    let offset = utc_offset(at as i64);
    let birthdays = birthdays_if(offset, dates_path_from(std::env::var_os("FISHLOCK_DATES"), std::env::var_os("HOME")));
    (clock_from(epoch_ns, now_ns, forced, offset).with_birthdays(birthdays), forced.is_some())
}
```

  Update the module doc of `daylight.rs` to say it also finds and reads the dates file (still the only place that reads
  `FISHLOCK_NOW` and now `FISHLOCK_DATES`).
- [ ] **Step 4: run green.** `cargo test` whole suite, then `cargo run --release -- state-hash --fixture docked --seed 7
  --step 3000` → `7677951f336af9c9` and `--step 60000` → `59b9529036607118`.
- [ ] **Step 5: commit** `feat(calendar): birthdays from dates.toml on the local clock`.

### Task 2: `--dates` on `render-png` and `state-hash`

**Files:** modify `src/cli.rs`.

- [ ] **Step 1: failing test** in `cli.rs` tests:

```rust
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
```

- [ ] **Step 2: run red** (`cargo test --lib cli::tests::dates`): no `parse_clock`.
- [ ] **Step 3: implement.**

```rust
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
```

  `render_png`: `let clock = parse_clock(args)?;` (instead of `parse_now_arg`). `state_hash`:
  `let clock = parse_clock(args)?.unwrap_or_default();`. `USAGE`: the render-png line's `[--now YYYY-MM-DDTHH:MM]`
  becomes `[--now YYYY-MM-DDTHH:MM [--dates PATH]]`, and after the `--now sets ...` line add
  `      --dates reads birthdays from PATH (dates.toml format); without it no dates file is read`; the state-hash line ends
  `[--now YYYY-MM-DDTHH:MM [--dates PATH]]`.
- [ ] **Step 4: run green**, whole suite; the event-free hashes of task 1 step 4 unchanged.
- [ ] **Step 5: commit** `feat(cli): --dates for render-png and state-hash`.

### Task 3: The heart's window in the schedule

**Files:** create `src/sim/heart.rs` (constants only in this task); modify `src/sim/mod.rs`, `src/calendar/schedule.rs`,
`src/calendar/mod.rs`.

- [ ] **Step 1: constants.** `src/sim/heart.rs`:

```rust
//! The birthday heart (spec 3.4): at the start of a scheduled window the sim picks a schooling species, a centre and up
//! to 30 fish and gives each fish a point on a heart curve; the fish gather there, hold, then scatter. The run lives in
//! `State::heart` (hashed) until its hold ends. Pure: decided from the fish positions, no RNG.
use super::STEP_HZ;

/// The gather (6 s) and the hold (5 s): a window is their sum.
pub const HEART_GATHER_STEPS: u64 = 6 * STEP_HZ;
pub const HEART_HOLD_STEPS: u64 = 5 * STEP_HZ;
```

  `sim/mod.rs`: `mod heart;` (with the others) and `pub use heart::{HEART_GATHER_STEPS, HEART_HOLD_STEPS};`.
- [ ] **Step 2: failing tests** in `schedule.rs` tests (imports: `crate::calendar::MonthDay`, `crate::rng::mix`,
  `crate::sim::{HEART_GATHER_STEPS, HEART_HOLD_STEPS, SEGMENT_STEPS, STEP_HZ}`):

```rust
    fn bday(m: u32, d: u32, secs: i64, list: &[(u32, u32)]) -> LocalClock {
        LocalClock::at(days_from_civil(2026, m, d) * DAY + secs).with_birthdays(list.iter().map(|&(m, d)| MonthDay { m, d }).collect())
    }
    const LEN: u64 = HEART_GATHER_STEPS + HEART_HOLD_STEPS;

    #[test]
    fn a_birthday_gives_each_segment_one_heart_window() {
        let c = bday(3, 14, 12 * 3600, &[(3, 14)]);
        let mut starts = std::collections::BTreeSet::new();
        for seed in 0..200u64 {
            for s in 0..4u64 {
                let w = heart_window(&c, mix(seed, s), s).expect("a window on the birthday");
                assert_eq!(w.end_step - w.start_step, LEN);
                assert!(w.start_step >= 20 * STEP_HZ && w.end_step <= SEGMENT_STEPS - 30 * STEP_HZ, "{w:?}");
                starts.insert(w.start_step);
            }
        }
        assert!(starts.len() > 700, "{} distinct starts", starts.len());
        assert_eq!(heart_window(&bday(3, 15, 12 * 3600, &[(3, 14)]), 1, 0), None);
        assert_eq!(heart_window(&bday(3, 14, 12 * 3600, &[]), 1, 0), None);
        assert_eq!(heart_window(&LocalClock::none().with_birthdays(vec![MonthDay { m: 3, d: 14 }]), 1, 0), None);
    }

    #[test]
    fn a_feb_29_birthday_has_its_heart_on_feb_28_in_other_years() {
        let at = |y, m, d| LocalClock::at(days_from_civil(y, m, d) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 2, d: 29 }]);
        assert!(heart_window(&at(2027, 2, 28), 1, 0).is_some());
        assert!(heart_window(&at(2028, 2, 28), 1, 0).is_none());
        assert!(heart_window(&at(2028, 2, 29), 1, 0).is_some());
        assert!(heart_window(&at(2027, 3, 1), 1, 0).is_none());
    }

    #[test]
    fn a_heart_stays_on_the_birthday_side_of_midnight() {
        let eve = bday(3, 13, 23 * 3600 + 50 * 60, &[(3, 14)]); // the birthday starts 600 s in
        let last = bday(3, 14, 23 * 3600 + 50 * 60, &[(3, 14)]); // the birthday ends 600 s in
        let late = bday(3, 14, 23 * 3600 + 59 * 60 + 50, &[(3, 14)]); // 10 s of it left
        for seed in 0..200u64 {
            let w = heart_window(&eve, seed, 0).expect("after midnight");
            assert!(w.start_step >= 600 * STEP_HZ, "{w:?}");
            let w = heart_window(&last, seed, 0).expect("before midnight");
            assert!(w.end_step <= 600 * STEP_HZ, "{w:?}");
            assert_eq!(heart_window(&late, seed, 0), None);
        }
        // two birthdays in a row: either side, never across midnight
        let both = bday(3, 14, 23 * 3600 + 50 * 60, &[(3, 14), (3, 15)]);
        let after = (0..200u64).filter(|&s| heart_window(&both, s, 0).unwrap().start_step >= 600 * STEP_HZ).count();
        assert!(after > 100 && after < 200, "{after}");
        assert!((0..200u64).all(|s| { let w = heart_window(&both, s, 0).unwrap(); w.end_step <= 600 * STEP_HZ || w.start_step >= 600 * STEP_HZ }));
    }
```

  and in `no_events_leave_the_hash_as_it_was`, before the last assertions (2026-03-14 noon has no moon, spawning or
  11:11, so it is an ordinary day without birthdays):

```rust
        let pi = |list: &[(u32, u32)]| Sim::with_clock(w.clone(), 7, 3000, bday(3, 14, 12 * 3600, list)).state.hash();
        assert_eq!(pi(&[]), plain);
        assert_eq!(pi(&[(5, 1)]), plain);
        assert_ne!(pi(&[(3, 14)]), plain);
```

- [ ] **Step 3: run red** (`cargo test --lib calendar::schedule`): no `heart_window`.
- [ ] **Step 4: implement** in `schedule.rs` (imports: `super::clock::civil_from_days`, `crate::rng::{mix, Rng}`,
  `crate::sim::{HEART_GATHER_STEPS, HEART_HOLD_STEPS}`):

```rust
const HEART_LANE: u64 = 0x4EA2_0001;
/// The gather never starts in a segment's first 20 s; the hold is over 30 s before it ends (spec 3.4).
const HEART_FIRST_SECS: u64 = 20;
const HEART_LAST_SECS: u64 = 30;

/// The birthday heart's window in `segment` (spec 3.4), gather start to hold end: one at a random step on a birthday,
/// the whole window on that local date, so a segment crossing midnight only uses its birthday side.
pub fn heart_window(clock: &LocalClock, scene_seed: u64, segment: u64) -> Option<Window> {
    if clock.birthdays.is_empty() {
        return None;
    }
    let l0 = clock.secs_at(segment.saturating_mul(SEGMENT_STEPS))?;
    let len = HEART_GATHER_STEPS + HEART_HOLD_STEPS;
    let (first, last) = (HEART_FIRST_SECS * STEP_HZ, SEGMENT_STEPS - HEART_LAST_SECS * STEP_HZ - len);
    let secs = (SEGMENT_STEPS / STEP_HZ) as i64;
    // Inclusive ranges of allowed gather starts, one per birthday the segment touches (at most two).
    let mut spans: Vec<(u64, u64)> = Vec::new();
    for day in l0.div_euclid(DAY)..=l0.saturating_add(secs).div_euclid(DAY) {
        if !clock.is_birthday(civil_from_days(day)) {
            continue;
        }
        let from = (day.saturating_mul(DAY) - l0).max(0) as u64 * STEP_HZ;
        let to = (day.saturating_add(1).saturating_mul(DAY) - l0).max(0) as u64 * STEP_HZ;
        let (lo, hi) = (from.max(first), to.saturating_sub(len).min(last));
        if lo <= hi {
            spans.push((lo, hi));
        }
    }
    let total: u64 = spans.iter().map(|&(lo, hi)| hi - lo + 1).sum();
    if total == 0 {
        return None;
    }
    let mut k = ((Rng::new(mix(scene_seed, HEART_LANE)).f64() * total as f64) as u64).min(total - 1);
    for (lo, hi) in spans {
        if k <= hi - lo {
            return Some(Window { start_step: lo + k, end_step: lo + k + len });
        }
        k -= hi - lo + 1;
    }
    None
}
```

  `Events` gets `/// The birthday heart: gather start to hold end; the rest is decided in the sim. pub heart: Option<Window>,`.
  `schedule` sets `heart: heart_window(clock, scene_seed, segment)`. `hash_into`, after the spawns/elevens loop:
  `if let Some(w) = self.heart { fnv(h, 0x4845_4152); fnv(h, w.start_step); fnv(h, w.end_step); }`.
  `calendar/mod.rs`: re-export `heart_window` with `schedule`.
- [ ] **Step 5: run green**, whole suite (the lane test sees `0x4EA2_0001`); event-free hashes unchanged.
- [ ] **Step 6: commit** `feat(calendar): the birthday heart's window`.

### Task 4: Planning the heart in the sim

**Files:** modify `src/sim/heart.rs`, `src/sim/mod.rs`, `src/sim/scene.rs`, `src/sim/step.rs`.

- [ ] **Step 1: state and hash.** `sim/mod.rs`: re-export `pub use heart::{HeartRun, HEART_GATHER_STEPS, HEART_HOLD_STEPS};`;
  `State` gets, after `jellies`: `/// The birthday heart in progress (spec 3.4): None outside its window or when none formed. pub heart: Option<HeartRun>,`;
  both `State { .. }` literals in `scene.rs` get `heart: None`. `State::hash`, after the jellies loop:

```rust
        if let Some(r) = &self.heart {
            fnv(&mut h, 0x4845_4152);
            fnv(&mut h, r.start_step);
            for v in [r.centre.x, r.centre.y, r.width] {
                fnv(&mut h, v.to_bits());
            }
            fnv(&mut h, r.spots.len() as u64);
            for &(i, p) in &r.spots {
                fnv(&mut h, i as u64);
                fnv(&mut h, p.x.to_bits());
                fnv(&mut h, p.y.to_bits());
            }
        }
```

  `every_field_of_the_state_is_in_the_hash`: after `base.crab = ...` add
  `base.heart = Some(HeartRun { start_step: 10, centre: V2::new(300.0, 100.0), width: 90.0, spots: vec![(0, V2::new(290.0, 95.0))] });`
  (import `crate::geom::V2` is already in `super::*`), and these fields:

```rust
        field!("heart.start_step", |s| s.heart.as_mut().unwrap().start_step += 1);
        field!("heart.centre.x", |s| s.heart.as_mut().unwrap().centre.x += 1.0);
        field!("heart.centre.y", |s| s.heart.as_mut().unwrap().centre.y += 1.0);
        field!("heart.width", |s| s.heart.as_mut().unwrap().width += 1.0);
        field!("heart.spot.fish", |s| s.heart.as_mut().unwrap().spots[0].0 += 1);
        field!("heart.spot.x", |s| s.heart.as_mut().unwrap().spots[0].1.x += 1.0);
        field!("heart.spot.y", |s| s.heart.as_mut().unwrap().spots[0].1.y += 1.0);
        field!("heart.spots", |s| s.heart.as_mut().unwrap().spots.push((1, V2::new(310.0, 95.0))));
        field!("heart", |s| s.heart = None);
```

- [ ] **Step 2: failing tests** in `heart.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, LocalClock, MonthDay, Window, DAY};
    use crate::fixtures;
    use crate::sim::testkit::world_of;
    use crate::sim::Sim;
    use crate::world::World;
    use std::sync::Arc;

    /// 2026-03-14 noon with a birthday that day: an ordinary day otherwise (no moon, spawning or 11:11).
    fn birthday() -> LocalClock {
        LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }])
    }

    /// A birthday sim whose segment-0 heart window starts at `start` instead of the scheduled step, so a test need
    /// not fast-forward far (as `with_forced_visit` replaces visits).
    fn with_window(world: &World, seed: u64, start: u64) -> Sim {
        let mut sim = Sim::with_clock(world.clone(), seed, 0, birthday());
        let mut scene = (*sim.state.scene).clone();
        scene.events.heart = Some(Window { start_step: start, end_step: start + HEART_GATHER_STEPS + HEART_HOLD_STEPS });
        sim.state.scene = Arc::new(scene);
        sim
    }

    /// Spec 6: the outline is open water on one screen and inside every participant's home; 12-30 distinct fish of
    /// one schooling species.
    fn check_plan(name: &str, seed: u64, world: &World, st: &State, h: &HeartRun) {
        let n = h.spots.len();
        assert!((MIN_FISH..=MAX_FISH).contains(&n), "{name} {seed}: {n} fish");
        assert_eq!(n % 2, 0, "{name} {seed}: an odd count puts two fish on the tip");
        let mut ids: Vec<usize> = h.spots.iter().map(|s| s.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "{name} {seed}: a fish has two points");
        let sp = st.fish[ids[0]].species;
        assert!(matches!(sp, Species::Tetra | Species::Silver) && ids.iter().all(|&i| st.fish[i].species == sp), "{name} {seed}: mixed or not schooling");
        assert!((MIN_WIDTH..=WIDTH).contains(&h.width), "{name} {seed}: width {}", h.width);
        assert!(world.screens.iter().filter(|s| !s.mirror).any(|s| h.spots.iter().all(|&(_, p)| s.visible.contains(p))), "{name} {seed}: not on one screen");
        for &(_, p) in &h.spots {
            assert!(!st.terrain.solid(p.x, p.y) && !st.terrain.solid(p.x, p.y + 3.0), "{name} {seed}: point {p:?} not open water");
            assert!(ids.iter().all(|&i| st.fish[i].home.contains(p)), "{name} {seed}: point {p:?} outside a home");
        }
    }

    /// Spec 6 (heart), all fixtures x 50 seeds on a birthday. Hearts form in at least 80% of seeds on docked and row3.
    #[test]
    fn hearts_follow_the_spec_on_every_fixture() {
        for name in fixtures::scene_worlds() {
            let world = world_of(name);
            let mut formed = 0;
            for seed in 0..50u64 {
                let start = 600 + (seed * 997) % 5400;
                let end = start + HEART_GATHER_STEPS + HEART_HOLD_STEPS;
                let mut sim = with_window(&world, seed, start);
                sim.advance_to(start - 1);
                assert!(sim.state.heart.is_none(), "{name} {seed}: a run before its window");
                sim.advance_to(start);
                let Some(h) = sim.state.heart.clone() else { continue };
                formed += 1;
                check_plan(name, seed, &world, &sim.state, &h);
                sim.advance_to(end - 1);
                assert_eq!(sim.state.heart.as_ref(), Some(&h), "{name} {seed}: the run changed or ended early");
                sim.advance_to(end);
                assert!(sim.state.heart.is_none(), "{name} {seed}: run outlived its hold");
            }
            println!("{name}: hearts in {formed} of 50 seeds");
            if ["docked", "row3"].contains(&name) {
                assert!(formed >= 40, "{name}: hearts formed in {formed} of 50 seeds");
            }
        }
    }

    /// The schedule's own window, not a hand-set one.
    #[test]
    fn the_scheduled_window_runs_a_heart() {
        let world = world_of("docked");
        let (seed, w) = (0..10u64)
            .find_map(|s| {
                let w = Sim::with_clock(world.clone(), s, 0, birthday()).state.scene.events.heart?;
                Sim::with_clock(world.clone(), s, w.start_step, birthday()).state.heart.is_some().then_some((s, w))
            })
            .expect("a heart in seeds 0..10");
        let mut sim = Sim::with_clock(world.clone(), seed, w.start_step - 1, birthday());
        assert!(sim.state.heart.is_none());
        sim.advance_to(w.end_step - 1);
        assert!(sim.state.heart.is_some());
        sim.advance_to(w.end_step);
        assert!(sim.state.heart.is_none());
        assert_eq!(sim.state.hash(), Sim::with_clock(world, seed, w.end_step, birthday()).state.hash());
    }

    #[test]
    fn the_curve_is_a_heart_spaced_evenly_from_its_dip() {
        let curve = Curve::new();
        assert!((0.89..0.92).contains(&curve.aspect), "{}", curve.aspect);
        let c = V2::new(500.0, 200.0);
        for n in [12usize, 24, 30] {
            let p = curve.points(n, c, 90.0);
            assert_eq!(p.len(), n);
            let (x0, x1) = p.iter().fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.x), a.1.max(q.x)));
            assert!(x1 - x0 > 85.0 && x1 - x0 <= 90.0 + 1e-9, "n {n}: width {}", x1 - x0);
            // the first point is the top dip, on the axis; the lowest point is the tip, under the centre
            assert!((p[0].x - c.x).abs() < 1e-3 && p[0].y < c.y, "{:?}", p[0]);
            let tip = p.iter().cloned().fold(p[0], |a, q| if q.y > a.y { q } else { a });
            assert!((tip.x - c.x).abs() < 1e-3 && (tip.y - (c.y + 45.0 * curve.aspect)).abs() < 1.0, "{tip:?}");
            // mirror image across the axis
            assert!(p.iter().all(|q| p.iter().any(|r| (r.x - (2.0 * c.x - q.x)).abs() < 1e-3 && (r.y - q.y).abs() < 1e-3)));
            let gaps: Vec<f64> = (0..n).map(|i| (p[(i + 1) % n] - p[i]).len()).collect();
            let mean = gaps.iter().sum::<f64>() / n as f64;
            assert!(gaps.iter().all(|g| (g / mean - 1.0).abs() < 0.1), "n {n}: {gaps:?}");
        }
    }

    #[test]
    fn points_go_one_to_one_and_paths_do_not_cross() {
        let curve = Curve::new();
        let c = V2::new(500.0, 200.0);
        for n in [12usize, 19, 30] {
            let pts = curve.points(n, c, 90.0);
            // a school off to one side, as tanks have them
            let fish: Vec<Fish> = (0..n).map(|i| Fish::new(Species::Tetra, V2::new(800.0 + (i % 6) as f64 * 15.0, 300.0 + (i / 6) as f64 * 12.0), V2::new(30.0, 0.0))).collect();
            let ids: Vec<usize> = (0..n).collect();
            let spots = assign(&fish, &ids, &pts, c);
            let mut used: Vec<usize> = spots.iter().map(|s| s.0).collect();
            used.sort_unstable();
            assert_eq!(used, ids);
            assert!(pts.iter().all(|p| spots.iter().filter(|s| s.1 == *p).count() == 1));
            for i in 0..n {
                for j in i + 1..n {
                    let (a, b) = (fish[spots[i].0].pos, spots[i].1);
                    let (q, r) = (fish[spots[j].0].pos, spots[j].1);
                    assert!(!crosses(a, b, q, r), "n {n}: paths {i} and {j} cross");
                }
            }
        }
    }

    #[test]
    fn eleven_fish_make_no_heart() {
        let st = Sim::new(world_of("docked"), 1, 0).state;
        assert!(plan(&st.water, &st.terrain, &st.fish, 0).is_some(), "docked seed 1 makes a heart with all its fish: pick another seed");
        let tetras: Vec<Fish> = st.fish.iter().filter(|f| f.species == Species::Tetra).take(11).cloned().collect();
        assert!(plan(&st.water, &st.terrain, &tetras, 0).is_none());
        assert!(plan(&st.water, &st.terrain, &[], 0).is_none());
    }
}
```
- [ ] **Step 3: run red** (`cargo test --lib sim::heart`): `HeartRun`, `Curve`, `plan`, `assign`, `crosses` missing.
- [ ] **Step 4: implement** the rest of `heart.rs` (imports: `super::water::Water`, `super::{Fish, Species, State, STEP_HZ}`,
  `crate::geom::{RectMm, V2}`, `crate::terrain::Terrain`, `std::f64::consts::TAU`; the `heart.rs` constants from
  Numbers **except** `SETTLE`, `WOBBLE`, `WOBBLE_PERIOD` and `TURN_MIN`, which task 5 adds with `drive`, so no commit has
  a dead-code warning):

```rust
/// A birthday heart in progress: who swims to which point, decided once at gather start.
#[derive(Clone, Debug, PartialEq)]
pub struct HeartRun {
    /// Local step the gather started (the schedule's window start).
    pub start_step: u64,
    /// Centre of the heart's bounding box, and its width, mm.
    pub centre: V2,
    pub width: f64,
    /// (index into `State::fish`, its point on the outline), never reassigned.
    pub spots: Vec<(usize, V2)>,
}

impl HeartRun {
    pub fn hold_start(&self) -> u64 {
        self.start_step.saturating_add(HEART_GATHER_STEPS)
    }
    pub fn end_step(&self) -> u64 {
        self.hold_start().saturating_add(HEART_HOLD_STEPS)
    }
    /// The fish sit on their points at this local step.
    pub fn holding(&self, local_step: u64) -> bool {
        (self.hold_start()..self.end_step()).contains(&local_step)
    }
    /// Fish `i` takes part.
    pub fn has(&self, i: usize) -> bool {
        self.spots.iter().any(|s| s.0 == i)
    }
}

/// The heart curve `x = 16 sin^3 t, y = 13 cos t - 5 cos 2t - 2 cos 3t - cos 4t`, flipped to y down, its bounding box
/// 1 wide and centred on 0; `along[k]` is the arc length up to sample k. Sample 0 is the top dip.
struct Curve {
    pts: Vec<V2>,
    along: Vec<f64>,
    /// Height over width.
    aspect: f64,
}

impl Curve {
    fn new() -> Curve {
        let raw: Vec<V2> = (0..SAMPLES)
            .map(|k| {
                let t = k as f64 / SAMPLES as f64 * TAU;
                let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                V2::new(16.0 * t.sin().powi(3), -y)
            })
            .collect();
        let (x0, x1) = raw.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.x), a.1.max(p.x)));
        let (y0, y1) = raw.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.y), a.1.max(p.y)));
        let w = x1 - x0;
        let mid = V2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let pts: Vec<V2> = raw.iter().map(|&p| (p - mid) * (1.0 / w)).collect();
        let mut along = vec![0.0; SAMPLES + 1];
        for k in 0..SAMPLES {
            along[k + 1] = along[k] + (pts[(k + 1) % SAMPLES] - pts[k]).len();
        }
        Curve { pts, along, aspect: (y1 - y0) / w }
    }

    /// `n` points spaced evenly by arc length from the top dip, on a heart `width` wide centred on `c`.
    fn points(&self, n: usize, c: V2, width: f64) -> Vec<V2> {
        let total = self.along[SAMPLES];
        let mut k = 0;
        (0..n)
            .map(|j| {
                let s = j as f64 / n as f64 * total;
                while k + 1 < SAMPLES && self.along[k + 1] < s {
                    k += 1;
                }
                let (a, b) = (self.pts[k], self.pts[(k + 1) % SAMPLES]);
                let seg = self.along[k + 1] - self.along[k];
                let f = if seg > 0.0 { ((s - self.along[k]) / seg).clamp(0.0, 1.0) } else { 0.0 };
                c + (a + (b - a) * f) * width
            })
            .collect()
    }
}

/// Water all along the straight line from `a` to `b`, every `LINE_STEP` mm and `LINE_GAP` under it: a fish behind rock
/// is not within reach (the probe found docked's trench fish picked for hearts on the externals without this).
fn clear_line(t: &Terrain, a: V2, b: V2) -> bool {
    let n = ((b - a).len() / LINE_STEP).ceil().clamp(1.0, 1000.0) as usize;
    (0..=n).all(|k| {
        let p = a + (b - a) * (k as f64 / n as f64);
        !t.solid(p.x, p.y) && !t.solid(p.x, p.y + LINE_GAP)
    })
}

/// The fish of `sp` that can reach a heart at `c`: within `REACH_SHARE * GATHER_SPEED * cruise * gather` of it along a
/// clear line, nearest first, at most `MAX_FISH`.
fn reachable(t: &Terrain, fish: &[Fish], sp: Species, c: V2) -> Vec<usize> {
    let gather = HEART_GATHER_STEPS as f64 / STEP_HZ as f64;
    let mut near: Vec<(f64, usize)> = fish
        .iter()
        .enumerate()
        .filter(|(_, f)| f.species == sp)
        .map(|(i, f)| ((f.pos - c).len(), i))
        .filter(|&(d, i)| d <= REACH_SHARE * GATHER_SPEED * fish[i].cruise * gather)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    near.into_iter().map(|(_, i)| i).filter(|&i| clear_line(t, fish[i].pos, c)).take(MAX_FISH).collect()
}

/// The segments a-b and c-d cross (touching does not count).
fn crosses(a: V2, b: V2, c: V2, d: V2) -> bool {
    let side = |p: V2, q: V2, r: V2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Points to fish by angle round the fish's centre and the heart's (spec 3.4), the rotation with the least squared
/// distance; then two paths that cross swap points (each swap shortens the total, at most 4n passes).
fn assign(fish: &[Fish], ids: &[usize], pts: &[V2], centre: V2) -> Vec<(usize, V2)> {
    let n = ids.len().min(pts.len());
    if n == 0 {
        return Vec::new();
    }
    let mid = ids[..n].iter().fold(V2::ZERO, |a, &i| a + fish[i].pos) * (1.0 / n as f64);
    let angle = |d: V2| d.y.atan2(d.x);
    let mut by_fish: Vec<(f64, usize)> = ids[..n].iter().map(|&i| (angle(fish[i].pos - mid), i)).collect();
    by_fish.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut by_point: Vec<(f64, V2)> = pts[..n].iter().map(|&p| (angle(p - centre), p)).collect();
    by_point.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cost = |r: usize| {
        (0..n)
            .map(|j| {
                let d = fish[by_fish[j].1].pos - by_point[(j + r) % n].1;
                d.x * d.x + d.y * d.y
            })
            .sum::<f64>()
    };
    let r = (0..n).min_by(|&a, &b| cost(a).total_cmp(&cost(b))).unwrap_or(0);
    let mut spots: Vec<(usize, V2)> = by_fish.iter().enumerate().map(|(j, &(_, i))| (i, by_point[(j + r) % n].1)).collect();
    for _ in 0..4 * n {
        let mut swapped = false;
        for i in 0..n {
            for j in i + 1..n {
                if crosses(fish[spots[i].0].pos, spots[i].1, fish[spots[j].0].pos, spots[j].1) {
                    let p = spots[i].1;
                    spots[i].1 = spots[j].1;
                    spots[j].1 = p;
                    swapped = true;
                }
            }
        }
        if !swapped {
            break;
        }
    }
    spots
}

/// The spots of a heart `width` wide at `c` on the screen `v`, or None. Every participant must reach its own point
/// along a clear line (spec 3.4: "within reach of their point"): fish whose line is blocked are dropped and the
/// points re-spaced, at most `FIT_ROUNDS` times. Every point open water, on `v`, in every participant's home. The count
/// is kept even (an odd one puts two fish on the tip): the farthest fish goes. `ids` is nearest first.
// One private call site: a parameter struct would only rename these.
#[allow(clippy::too_many_arguments)]
fn fit(curve: &Curve, water: &Water, terrain: &Terrain, fish: &[Fish], mut ids: Vec<usize>, v: &RectMm, c: V2, width: f64) -> Option<Vec<(usize, V2)>> {
    for _ in 0..FIT_ROUNDS {
        if ids.len() % 2 == 1 {
            ids.pop();
        }
        if ids.len() < MIN_FISH {
            return None;
        }
        let pts = curve.points(ids.len(), c, width);
        if !pts.iter().all(|&p| v.contains(p) && water.open_near(p, CLEAR) && ids.iter().all(|&i| fish[i].home.contains(p))) {
            return None;
        }
        let spots = assign(fish, &ids, &pts, c);
        let blocked: Vec<usize> = spots.iter().filter(|&&(i, p)| !clear_line(terrain, fish[i].pos, p)).map(|s| s.0).collect();
        if blocked.is_empty() {
            return Some(spots);
        }
        ids.retain(|i| !blocked.contains(i));
    }
    None
}

/// The best candidate so far: ((fish, screen area, minus the summed distances), centre, width, spots); larger keys win.
type Best = ((usize, f64, f64), V2, f64, Vec<(usize, V2)>);

/// The run for a window opening at `start_step` (spec 3.4), from where the fish are now; None when no centre works.
/// Species: tetra or silver, whichever has more fish (a tie: tetra). Centres: a `GRID` on each screen, the heart
/// shrunk to fit inside its 15 mm margin. Best: most fish, then the larger screen, then the least swimming in all.
pub(super) fn plan(water: &Water, terrain: &Terrain, fish: &[Fish], start_step: u64) -> Option<HeartRun> {
    let count = |sp: Species| fish.iter().filter(|f| f.species == sp).count();
    let sp = if count(Species::Silver) > count(Species::Tetra) { Species::Silver } else { Species::Tetra };
    let curve = Curve::new();
    let mut best: Option<Best> = None;
    for v in water.views() {
        let width = WIDTH.min(v.w - 2.0 * MARGIN).min((v.h - 2.0 * MARGIN) / curve.aspect);
        if width.is_nan() || width < MIN_WIDTH {
            continue;
        }
        let (mx, my) = (width / 2.0 + MARGIN, width * curve.aspect / 2.0 + MARGIN);
        let area = v.w * v.h;
        for gy in 0..GRID.1 {
            for gx in 0..GRID.0 {
                let c = V2::new(
                    v.x + mx + (v.w - 2.0 * mx) * gx as f64 / (GRID.0 - 1) as f64,
                    v.y + my + (v.h - 2.0 * my) * gy as f64 / (GRID.1 - 1) as f64,
                );
                let ids = reachable(terrain, fish, sp, c);
                // Dropping fish only lowers the count: a centre that cannot beat the best even with all of them is skipped.
                if ids.len() < MIN_FISH || best.as_ref().is_some_and(|b| (ids.len(), area) < (b.0 .0, b.0 .1)) {
                    continue;
                }
                let Some(spots) = fit(&curve, water, terrain, fish, ids, v, c, width) else { continue };
                // Larger is better in each place: fish, screen area, then less swimming in all.
                let key = (spots.len(), area, -spots.iter().map(|&(i, _)| (fish[i].pos - c).len()).sum::<f64>());
                if best.as_ref().is_none_or(|b| key > b.0) {
                    best = Some((key, c, width, spots));
                }
            }
        }
    }
    let (_, centre, width, spots) = best?;
    Some(HeartRun { start_step, centre, width, spots })
}

/// After every step (`local_step` already advanced): a run whose hold is over ends, and a run is planned when the
/// schedule's window opens at this step. So a State has its run exactly at the window's local steps.
pub(super) fn update(s: &mut State) {
    if s.heart.as_ref().is_some_and(|h| s.local_step >= h.end_step()) {
        s.heart = None;
    }
    if s.heart.is_none() {
        if let Some(w) = s.scene.events.heart {
            if w.start_step == s.local_step {
                s.heart = plan(&s.water, &s.terrain, &s.fish, w.start_step);
            }
        }
    }
}
```

  `step.rs`: right after `s.local_step += 1;` add `super::heart::update(s);`.
- [ ] **Step 5: run green**: `cargo test --lib sim::heart -- --nocapture` (the "hearts in N of 50" lines: expect docked
  and row3 well over 40, per the probe 48 / 49). Then the whole suite; event-free hashes unchanged; snapshots untouched.
  **If docked or row3 forms fewer than 40:** do not touch the test. Print, for one failing seed, why each screen's best
  candidate failed (fish count vs outline open vs home) and report BLOCKED with those numbers: `Water::open_near` is more
  pessimistic than the probe's check near cliffs, and the fix (a smaller `CLEAR`, or `REACH_SHARE`) is the controller's call.
- [ ] **Step 6: commit** `feat(sim): plan the birthday heart at gather start`.

### Task 5: Gather, hold, scatter

**Files:** modify `src/sim/heart.rs`, `src/sim/step.rs`.

- [ ] **Step 1: failing test.** Replace the body of `hearts_follow_the_spec_on_every_fixture` with the full spec check
  (imports in the test module: add `crate::sim::Fish` if missing):

```rust
        for name in fixtures::scene_worlds() {
            let world = world_of(name);
            let mut formed = 0;
            for seed in 0..50u64 {
                let start = 600 + (seed * 997) % 5400;
                let end = start + HEART_GATHER_STEPS + HEART_HOLD_STEPS;
                let mut sim = with_window(&world, seed, start);
                sim.advance_to(start - 1);
                assert!(sim.state.heart.is_none(), "{name} {seed}: a run before its window");
                sim.advance_to(start);
                let Some(h) = sim.state.heart.clone() else { continue };
                formed += 1;
                check_plan(name, seed, &world, &sim.state, &h);
                let (mut arrived, mut facing) = (Vec::new(), Vec::new());
                for step in start + 1..=end {
                    sim.advance_to(step);
                    let st = &sim.state;
                    for &(i, _) in &h.spots {
                        let f = &st.fish[i];
                        let r = f.home;
                        let home = f.pos.x >= r.x && f.pos.x <= r.right() && f.pos.y >= r.y && f.pos.y <= r.bottom();
                        assert!(!st.terrain.solid(f.pos.x, f.pos.y) && home, "{name} {seed} step {step}: fish {i} in rock or out of its home at {:?}", f.pos);
                    }
                    let gap = |i: usize, p: V2| (st.fish[i].pos - p).len();
                    if step == start + HEART_GATHER_STEPS {
                        arrived = h.spots.iter().filter(|&&(i, p)| gap(i, p) <= 3.0).map(|s| s.0).collect();
                        assert!(arrived.len() * 5 >= h.spots.len() * 4, "{name} {seed}: {} of {} arrived", arrived.len(), h.spots.len());
                        facing = h.spots.iter().map(|&(i, _)| st.fish[i].facing).collect();
                        for &i in &arrived {
                            assert_eq!(st.fish[i].facing.abs(), 1.0, "{name} {seed}: fish {i} holds mid-turn");
                        }
                    }
                    if step > start + HEART_GATHER_STEPS && step < end {
                        assert_eq!(st.heart.as_ref(), Some(&h), "{name} {seed} step {step}: the run changed");
                        for (k, &(i, p)) in h.spots.iter().enumerate() {
                            if arrived.contains(&i) {
                                assert!(gap(i, p) <= 1.0, "{name} {seed} step {step}: fish {i} {:.2} mm off its point", gap(i, p));
                            }
                            assert_eq!(st.fish[i].facing, facing[k], "{name} {seed} step {step}: fish {i} turned in the hold");
                        }
                    }
                }
                let st = &sim.state;
                assert!(st.heart.is_none(), "{name} {seed}: run outlived its hold");
                for &(i, _) in &h.spots {
                    let f = &st.fish[i];
                    let away = (f.pos.x - h.centre.x) * f.vel.x + (f.pos.y - h.centre.y) * f.vel.y;
                    assert!(away > 0.0 && (f.vel.len() - f.cruise).abs() < 1e-6, "{name} {seed}: fish {i} does not scatter: {:?}", f.vel);
                }
            }
            println!("{name}: hearts in {formed} of 50 seeds");
            if ["docked", "row3"].contains(&name) {
                assert!(formed >= 40, "{name}: hearts formed in {formed} of 50 seeds");
            }
        }
```

- [ ] **Step 2: run red**: arrival and scatter fail (the fish ignore their points).
- [ ] **Step 3: implement.** `step.rs`: make `confine` `pub(super)`; add `turn_to` and use it in `move_fish` as
  `turn_to(f, if f.vel.x < 0.0 { -1.0 } else { 1.0 });` (same arithmetic as the two lines it replaces, so event-free
  hashes stay):

```rust
/// Turns `f` toward `want` (-1 left, 1 right), by at most `TURN_PER_STEP`.
pub(super) fn turn_to(f: &mut Fish, want: f64) {
    f.facing = (f.facing + (want - f.facing).clamp(-TURN_PER_STEP, TURN_PER_STEP)).clamp(-1.0, 1.0);
}
```

  `move_fish(t, w, fish, rng, run: Option<&HeartRun>)`: loop `for (i, f) in fish.iter_mut().enumerate()`; keep
  `let r = rng.next_u64();` first, then `// A fish in the birthday heart is moved by heart::drive (spec 3.4); it still
  draws its number, so the others' wander is unchanged.` `if run.is_some_and(|h| h.has(i)) { continue; }`. The test
  `steps_to_turn` passes `None`. `step()`:

```rust
    let State { terrain, water, fish, eels, crab, rng, scene, local_step, scene_seed, heart: run, .. } = s;
    // (forces block unchanged)
    move_fish(terrain, water, fish, rng, run.as_ref());
    if let Some(h) = run.as_ref() {
        super::heart::drive(h, terrain, water, fish, *local_step);
    }
```

  `heart.rs` (imports `super::step::{confine, turn_to}`, `super::DT`; constants `SETTLE`, `WOBBLE`, `WOBBLE_PERIOD`,
  `TURN_MIN` from Numbers):

```rust
/// Moves the run's fish for the step at `local_step` (spec 3.4): in the gather an ease-out to the point, on time for a
/// fish that can keep up and slowing as it arrives, `SETTLE` before the hold, capped at `GATHER_SPEED` x cruise; in
/// the hold the point plus a small bob, facing kept. Rock and home still apply (`confine`). In the last `SETTLE` a fish
/// too slow to turn by its swim finishes any half turn, so none holds the heart squashed.
pub(super) fn drive(h: &HeartRun, t: &Terrain, w: &Water, fish: &mut [Fish], local_step: u64) {
    let since = local_step.saturating_sub(h.start_step);
    let gathering = since < HEART_GATHER_STEPS;
    let settling = gathering && (HEART_GATHER_STEPS - since) as f64 * DT <= SETTLE;
    for (k, &(i, p)) in h.spots.iter().enumerate() {
        let Some(f) = fish.get_mut(i) else { continue };
        let prev = f.pos;
        let want = if gathering {
            let left = (HEART_GATHER_STEPS - since) as f64 * DT - SETTLE;
            (p - f.pos) * if left <= 2.0 * DT { 1.0 / DT } else { 2.0 / left }
        } else {
            let t = (since - HEART_GATHER_STEPS) as f64 * DT;
            let bob = V2::new(0.0, WOBBLE * (TAU * t / WOBBLE_PERIOD + k as f64 * 0.9).sin());
            (p + bob - f.pos) * (1.0 / DT)
        };
        let cap = GATHER_SPEED * f.cruise;
        let len = want.len();
        f.vel = if len > cap { want * (cap / len) } else { want };
        f.pos = f.pos + f.vel * DT;
        confine(t, w, f, prev);
        if gathering && f.vel.x.abs() > TURN_MIN {
            turn_to(f, f.vel.x.signum());
        } else if settling {
            turn_to(f, if f.facing < 0.0 { -1.0 } else { 1.0 });
        }
    }
}

/// The run is over: each fish leaves at its cruise speed straight away from the centre (spec 3.4).
fn scatter(h: &HeartRun, fish: &mut [Fish]) {
    for &(i, _) in &h.spots {
        let Some(f) = fish.get_mut(i) else { continue };
        let d = f.pos - h.centre;
        let len = d.len();
        let dir = if len > 1e-9 { d * (1.0 / len) } else { V2::new(if f.facing < 0.0 { -1.0 } else { 1.0 }, 0.0) };
        f.vel = dir * f.cruise;
    }
}
```

  and in `update`, the end becomes `if let Some(h) = s.heart.take() { scatter(&h, &mut s.fish); }` inside the
  `is_some_and(.. >= end_step)` branch (so the State at `end_step` has the scattering velocities and no run).
- [ ] **Step 4: run green**: `cargo test --lib sim::heart -- --nocapture`, then the whole suite. Event-free hashes
  unchanged (`move_fish` with `None` draws and moves exactly as before); snapshots untouched.
- [ ] **Step 5: commit** `feat(sim): fish gather into the birthday heart, hold and scatter`.

### Task 6: Slow tails, determinism and the budget

**Files:** modify `src/render/pixel/fish.rs`, `src/render/pixel/mod.rs`, `tests/cross_process.rs`, `tests/budget.rs`.

- [ ] **Step 1: failing tests.** `fish.rs` tests:

```rust
    #[test]
    fn heart_fish_beat_slowly_only_while_they_hold() {
        use crate::sim::{HeartRun, Sim, HEART_GATHER_STEPS, DT};
        let (m, c) = crate::fixtures::by_name("docked").unwrap();
        let mut st = Sim::new(crate::world::World::build(&m, &c), 1, 900).state;
        let hold_start = 900 - 30;
        st.heart = Some(HeartRun { start_step: hold_start - HEART_GATHER_STEPS, centre: st.fish[0].pos, width: 90.0, spots: vec![(0, st.fish[0].pos)] });
        let t0 = hold_start as f64 * DT;
        assert!((beat_time(&st, 0) - (t0 + 30.0 * DT * HOLD_BEAT)).abs() < 1e-9);
        assert_eq!(beat_time(&st, 1), st.time());
        st.heart.as_mut().unwrap().start_step = 900 - 10; // still gathering
        assert_eq!(beat_time(&st, 0), st.time());
        st.heart = None;
        assert_eq!(beat_time(&st, 0), st.time());
    }

    /// When the hold ends the fish's clock is the state's again: the slow clock's lag is whole 4-frame cycles, so the
    /// frame does not jump (both beat rates: tetras and silvers are 1.4x, slower species 1x).
    #[test]
    fn the_slow_beat_ends_on_the_frame_it_would_show() {
        use crate::sim::{Fish, Species, HEART_HOLD_STEPS, DT};
        let hold = HEART_HOLD_STEPS as f64 * DT;
        for sp in [Species::Tetra, Species::Silver, Species::Clown] {
            for k in 0..10 {
                let mut f = Fish::new(sp, V2::new(0.0, 0.0), V2::new(1.0, 0.0));
                f.phase = k as f64 * 0.97 + 0.13;
                for t0 in [3.517, 271.0333, 1234.5678, 1799.01] {
                    assert_eq!(frame_no(&f, t0 + hold * HOLD_BEAT), frame_no(&f, t0 + hold), "{sp:?} phase {} t0 {t0}", f.phase);
                }
            }
        }
    }
```

  `mod.rs` tests:

```rust
    /// Through the end of a heart's gather and into its hold, the incremental renderer equals a full redraw on the
    /// screen showing the heart.
    #[test]
    fn incremental_frames_equal_full_redraws_through_a_heart() {
        use crate::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
        use crate::sim::HEART_GATHER_STEPS;
        let world = world_of("docked");
        let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        let (seed, w, centre) = (1..20u64)
            .find_map(|s| {
                let w = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart?;
                let h = Sim::with_clock(world.clone(), s, w.start_step, clock.clone()).state.heart?;
                Some((s, w, h.centre))
            })
            .expect("a heart in seeds 1..20");
        let i = world.screens.iter().position(|s| !s.mirror && s.visible.contains(centre)).expect("the heart's screen");
        let vp = vp_of(&world, i);
        let mut inc = PixelRenderer::default();
        inc.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let from = w.start_step + HEART_GATHER_STEPS - 30;
        let mut sim = Sim::with_clock(world.clone(), seed, from, clock.clone());
        for step in from..from + 90 {
            sim.advance_to(step);
            inc.draw(&sim.state, 12.0, &mut fb);
            if step % 10 == 0 {
                assert!(fb == fresh(&world, &vp, &sim.state, 12.0), "step {step}: incremental != full");
            }
        }
    }
```

  `tests/cross_process.rs`:

```rust
#[test]
fn a_birthday_heart_is_the_same_in_two_processes() {
    use fishlock::calendar::{parse_now, LocalClock, MonthDay};
    use fishlock::sim::Sim;
    use fishlock::world::World;
    let path = std::env::temp_dir().join(format!("fishlock-xproc-dates-{}.toml", std::process::id()));
    std::fs::write(&path, "[[birthday]]\ndate = \"03-14\"\n").unwrap();
    let now = "2026-03-14T12:00";
    let (m, c) = fishlock::fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let clock = LocalClock::at(parse_now(now).unwrap()).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
    // a seed and a step inside its hold
    let (seed, step) = (1..30u64)
        .find_map(|s| {
            let w = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart?;
            let step = w.start_step + 200;
            Sim::with_clock(world.clone(), s, step, clock.clone()).state.heart.is_some().then_some((s, step))
        })
        .expect("a heart in seeds 1..30");
    let (seed, step, p) = (seed.to_string(), step.to_string(), path.to_str().unwrap().to_string());
    let p = p.as_str();
    let a = hash_with(&seed, &step, &["--now", now, "--dates", p]);
    assert_eq!(a, hash_with(&seed, &step, &["--now", now, "--dates", p]));
    assert_ne!(a, hash_with(&seed, &step, &["--now", now]));
    // without the dates file it is an ordinary day
    assert_eq!(hash_with(&seed, &step, &["--now", now]), hash(&seed, &step));
    let _ = std::fs::remove_file(&path);
}
```

  `tests/budget.rs`:

```rust
/// A segment with a birthday heart (planned once, up to 30 fish moved for 11 s) must fast-forward as fast. Default
/// population: there is no clock-plus-population builder.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn a_segment_with_a_birthday_heart_fast_forwards_under_half_a_second() {
    use fishlock::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
    let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
    for name in ["docked", "row3"] {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let seed = (1..20u64)
            .find(|&s| {
                let Some(w) = Sim::with_clock(world.clone(), s, 0, clock.clone()).state.scene.events.heart else { return false };
                Sim::with_clock(world.clone(), s, w.start_step, clock.clone()).state.heart.is_some()
            })
            .expect("a heart in seeds 1..20");
        let mut best = f64::INFINITY;
        for _ in 0..3 {
            let t = Instant::now();
            let sim = Sim::with_clock(world.clone(), seed, SEGMENT_STEPS - 1, clock.clone());
            best = best.min(t.elapsed().as_secs_f64());
            assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
        }
        println!("{name}: a segment with a heart (seed {seed}) took {best:.3} s");
        assert!(best < 0.5, "{name}: fast-forward with a heart took {best:.3} s");
    }
}
```

- [ ] **Step 2: run red**: no `beat_time` (and the frame test fails for 0.35 if tried: the lag must be whole cycles). (The incremental, cross-process and budget tests may pass already: the sim is done. That is fine; they guard it.)
- [ ] **Step 3: implement.** `fish.rs` (imports add `State` and `DT` from `crate::sim`):

```rust
/// Tail beat of a heart's fish while they hold their points, as a share of the usual (spec 3.4: tails beat slowly).
/// Exactly 1/3: the hold's 5 s then lag 20 frames at 1x and 28 at 1.4x, whole 4-frame cycles, so the frame does not
/// jump when the hold ends and the fish's clock is the state's again. Not a knob.
const HOLD_BEAT: f64 = 1.0 / 3.0;

/// The clock fish `i` beats its tail by: the state's time, slowed from the hold's start for a heart's fish while
/// they hold (continuous at that instant).
pub(super) fn beat_time(state: &State, i: usize) -> f64 {
    let time = state.time();
    match &state.heart {
        Some(h) if h.holding(state.local_step) && h.has(i) => {
            let t0 = h.hold_start() as f64 * DT;
            t0 + (time - t0) * HOLD_BEAT
        }
        _ => time,
    }
}
```

  `mod.rs` `fish()`: `for (i, f) in state.fish.iter().enumerate()` and `fish::draw(c, f, fish::beat_time(state, i), x / art, y / art, env.light, &depth);`
  (lures keep `env.t`). Facing needs nothing: the sim freezes it in the hold.
- [ ] **Step 4: run green**: whole suite, then `cargo test --release --test budget -- --nocapture` (both budget tests
  under 0.5 s; note the printed times for task 7) and `cargo test --release --test cross_process`. Snapshots untouched.
- [ ] **Step 5: commit** `feat(render): slow tails in the birthday heart; heart determinism and budget tests`.

### Task 7: Look, cost, docs, install

- [ ] **Find hearts to look at.** Scratch crate `/tmp/fishlock-p04/heartfind` (`fishlock = { path = ... }`), `main.rs`:

```rust
use fishlock::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
use fishlock::sim::{Sim, HEART_GATHER_STEPS, STEP_HZ};
use fishlock::world::World;
fn main() {
    for name in ["docked", "row3"] {
        let (m, c) = fishlock::fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        for seed in 1..=6u64 {
            for h in [12i64, 22] {
                let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + h * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
                let Some(w) = Sim::with_clock(world.clone(), seed, 0, clock.clone()).state.scene.events.heart else { continue };
                let mid = w.start_step + HEART_GATHER_STEPS + 75;
                let sim = Sim::with_clock(world.clone(), seed, mid, clock);
                let Some(r) = &sim.state.heart else { println!("{name} seed {seed} {h}:00 no heart"); continue };
                let (i, s) = world.screens.iter().enumerate().find(|(_, s)| !s.mirror && s.visible.contains(r.centre)).unwrap();
                let k = s.px.w as f64 / s.visible.w;
                let (cx, cy, half) = ((r.centre.x - s.visible.x) * k, (r.centre.y - s.visible.y) * k, 80.0 * k);
                println!("{name} seed {seed} {h}:00 --secs {:.3} screen{i}.png crop {:.0}x{:.0}+{:.0}+{:.0} fish {} width {:.0}",
                    (mid as f64 + 0.5) / STEP_HZ as f64, 2.0 * half, 2.0 * half, cx - half, cy - half, r.spots.len(), r.width);
            }
        }
    }
}
```

- [ ] **Renders** (scratch dir `/tmp/fishlock-p04/renders`, a temp dates file `/tmp/fishlock-p04/dates.toml` with
  `[[birthday]]\ndate = "03-14"`): for at least three of the found cases, day and night,
  `render-png --fixture F --seed N --now 2026-03-14T12:00|22:00 --dates /tmp/fishlock-p04/dates.toml --secs S --out ...`,
  then crop and enlarge the heart (`convert screenI.png -crop WxH+X+Y +repage -scale 300% heart.png`); also one frame
  mid-gather (`--secs` 3 s earlier) and one just after the scatter. Montage them for the controller. Check: it reads as a
  heart (dip and tip visible, fish evenly round it), the rush looks like fish gathering, not teleporting, and no name or
  text appears anywhere. Event-free renders unchanged: `render-png --fixture docked --seed 1..3` (no `--now`) with the
  new binary vs `~/.cargo/bin/fishlock` (phase 03): `cmp` the PNGs, byte-identical. Tune only the numbers in Numbers
  (`WOBBLE`, `WIDTH`, `GATHER_SPEED`, and `REACH_SHARE` if fish joining from far away look wrong; `HOLD_BEAT` is fixed
  at 1/3); any change re-runs the whole suite. A smaller `GATHER_SPEED` or `REACH_SHARE` must keep docked and row3 at
  40 or more in `hearts_follow_the_spec_on_every_fixture` (`GATHER_SPEED` 2.5 measured 45 / 40 in the probe).
- [ ] **Cost:** `record_heart_cost` in `tests/cost.rs` (pattern of `record_moon_cost`; import `MonthDay`):

```rust
/// Records (does not gate) what a birthday heart costs: per seed 1-6 whose segment-0 heart forms, ten seconds from one
/// second before its gather (6 s gather, 3 s of hold), noon and 22:00, against the same steps with no clock.
/// `cargo test --release --test cost -- --ignored --nocapture record_heart`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_heart_cost() {
    use fishlock::calendar::MonthDay;
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("case       screen | clock mean%  worst% | none mean%  worst%");
    for (name, hour, h) in [("heart noon", 12.0, 12i64), ("heart 22h", 22.0, 22)] {
        let clock = LocalClock::at(days_from_civil(2026, 3, 14) * DAY + h * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }]);
        let mut cases: Vec<(u64, u64)> = Vec::new();
        for seed in 1..=6u64 {
            let Some(w) = Sim::with_clock(world.clone(), seed, 0, clock.clone()).state.scene.events.heart else { continue };
            if Sim::with_clock(world.clone(), seed, w.start_step, clock.clone()).state.heart.is_some() {
                cases.push((seed, w.start_step - 30));
            }
        }
        println!("{name} contributors (seed, start): {cases:?}");
        assert!(cases.len() >= 3, "too few hearts: {cases:?}");
        for i in 0..world.screens.len() {
            let (mut a, mut b, mut n) = ((0.0, 0.0f64), (0.0, 0.0f64), 0.0);
            for &(seed, start) in &cases {
                let r = run_with(&world, i, seed, start, hour, Crossing::None, clock.clone());
                a = (a.0 + r.mean, a.1.max(r.worst));
                let r = run(&world, i, seed, start, hour, Crossing::None);
                b = (b.0 + r.mean, b.1.max(r.worst));
                n += 1.0;
            }
            println!("{name:10} {i:4} | {:10.3} {:7.2} | {:9.3} {:7.2}", a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
        }
    }
}
```

  Run `cargo test --release --test cost -- --ignored --nocapture record_heart`; numbers into FACTS.md (one bullet, the
  `record_moon_cost` style) and the progress handover, with the budget test's printed times. Commit
  `test: record the cost of the birthday heart`.
- [ ] **Docs:** README "Calendar events": a bullet for birthdays (the heart, what it looks like, a few times a day, no
  names), the `dates.toml` format (the spec's example block), `FISHLOCK_DATES` in "Other variables" (path of the dates
  file, like `FISHLOCK_CONFIG`), "More to come" line removed, a `--now 2026-03-14T12:00 --dates FILE --secs S` example
  (with "find S with the schedule; the heart lasts 11 s"); Commands table: `[--now YYYY-MM-DDTHH:MM [--dates PATH]]` on
  render-png and state-hash; Known landmines: "`render-png` and `state-hash` ignore the user's `dates.toml` unless
  `--dates` is given; a missing heart in a render is not a bug" and "the heart needs 12 tetras or 12 silvers in reach: small
  setups (one laptop) never show one". `00-index.md`: a "Phase 04 deviations" paragraph with every Decision above that
  departs from the spec or adds to it (multipliers vs the spec's mm, the clear-line rule (to the centre and to each
  fish's own point), candidates ranked by the count `fit` keeps rather than the raw within-reach count, even counts
  only, the least-swimming tie-break, 45 mm floor, untangle, window on one date, tetra on ties, `HOLD_BEAT` exactly 1/3,
  the settle turn, `--dates` needs `--now`, a `--dates` path that is not a regular file is an error, the 64 KiB cap,
  non-regular dates files refused unopened, no birthdays without a real UTC offset, `toml::Table`) and the measured
  numbers behind them; set phase 04's row target
  to `—` and Installs `yes`. Progress file: phase 04 row (`done`, last code commit) and a handover (what exists, the
  deviations, cost table, budget times, where the renders are for Israel: `~/.cache/fishlock-renders/phase04/`). FACTS.md:
  the probe's school counts and formation table in one bullet each; "a fish in docked's laptop trench has no straight
  water line to the externals: the heart's reach needs the clear-line rule"; good `--now` checks for the heart (the
  heartfind lines you used). Commit `docs: birthday heart`.
- [ ] **Gate:** clippy adds nothing: `cargo clippy --all-targets 2>&1 | grep -E '^ +--> ' | sed -E 's/:[0-9]+:[0-9]+$//' | sort | uniq -c`
  gives the same per-file counts as the same command at the Task 0 commit (the repo has older clippy warnings; none may
  be in `dates.rs` or `heart.rs`). Then an Opus review of `git diff $(git log -1 --format=%H --grep '^docs: phase 04 plan$')..HEAD`, this file
  and the spec sections, plus the renders; fix what is real (each fix: test, suite, commit).
- [ ] **Install:** `scripts/install.sh`, commit what it leaves (nothing, normally), progress row "installed <date>",
  `GH_TOKEN=$(gh auth token -u israelglar) git push`.
