# Phase 01 — calendar core, advent, Santa hat

Spec sections: 1 (local clock, overrides), 2 (schedule), 3.1 (advent and hat), 4 (rendering), 6 (testing, the advent
lines), 7 (stage 1). Read `00-index.md` ground rules first.

Result: on Dec 1–26 the tallest kelp on the biggest screen carries one bauble per day of December (24 from the 24th),
glowing at night, with a star on Dec 24–26; the crab wears a Santa hat Dec 24–26. Everything else unchanged.

## Files

| File | Responsibility |
|---|---|
| Create `src/calendar/mod.rs` | Module root, re-exports |
| Create `src/calendar/clock.rs` | `Date`, civil date math, `LocalClock`, `parse_now` |
| Create `src/calendar/schedule.rs` | `Events`, `Advent`, `schedule()`, `Events::hash_into` |
| Modify `src/lib.rs` | `pub mod calendar;` |
| Modify `src/sim/mod.rs` | `Sim` keeps a `LocalClock`; `Sim::with_clock`; `fnv` becomes `pub(crate)` |
| Modify `src/sim/scene.rs` | `new_scene_with` takes the clock; schedule after plants/fish/crab; Arc last |
| Modify `src/sim/place.rs` | `Scene::events`; hashed only when not empty |
| Modify `src/daylight.rs` | `utc_offset`, `now_override`, `local_clock`, `frame_hour` |
| Modify `src/saver.rs` | builds the clock, passes it to the sim, `frame_hour` per frame |
| Modify `src/cli.rs` | `--now` on `render-png` and `state-hash` |
| Modify `src/render/pixel/plants.rs` | stem geometry extracted (`Stem`, `stem`, `stem_left`), pixels unchanged |
| Create `src/render/pixel/events.rs` | baubles, star, their night glow, the hat |
| Modify `src/render/pixel/creatures.rs` | `crab(..., hat: bool)` |
| Modify `src/render/pixel/mod.rs` | `mod events;` and the two draw calls |
| Modify `tests/cost.rs` | ignored recorder for event cost |
| Modify `README.md`, `docs/superpowers/progress/*` | docs |

---

### Task 1: Civil dates and `LocalClock`

**Files:** create `src/calendar/mod.rs`, `src/calendar/clock.rs`; modify `src/lib.rs`.

- [ ] **Step 1: module skeleton.** `src/lib.rs`: add `pub mod calendar;` after `pub mod daylight;`.
  `src/calendar/mod.rs`:

```rust
//! Calendar events: special things on special days (spec 2026-12-19-calendar-events-design.md).
//! Pure: the saver measures the local time once (`daylight::local_clock`) and everything here is
//! a function of that, the seed and the step, so every saver of a lock agrees.
pub mod clock;
pub mod schedule;

pub use clock::{civil_from_days, days_from_civil, parse_now, Date, LocalClock, DAY};
```

  (Task 2 adds `pub use schedule::{schedule, Advent, Events};`.)

  Create `src/calendar/schedule.rs` with only `//! Per-segment event schedule.` for now (filled in Task 2).

- [ ] **Step 2: failing tests** at the bottom of `src/calendar/clock.rs` (write the tests first, with the
  signatures below stubbed as `todo!()`):

```rust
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
}
```

- [ ] **Step 3: run red.** `cargo test --lib calendar::clock` → FAIL (`todo!()` panics).

- [ ] **Step 4: implement** (top of `src/calendar/clock.rs`):

```rust
//! Local wall time without libc: dates from day counts (Howard Hinnant's civil algorithms) and the
//! lock's local clock. `local0` is the local wall time at step 0 as seconds since 1970-01-01 00:00
//! *local* (that is, unix seconds plus the UTC offset), so a step's date is plain integer math.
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
}

impl LocalClock {
    pub fn none() -> LocalClock {
        LocalClock::default()
    }
    pub fn at(local0: i64) -> LocalClock {
        LocalClock { local0: Some(local0) }
    }
    /// From the lock's epoch (unix ns) and the UTC offset in force then (seconds east).
    pub fn from_epoch(epoch_ns: u64, utc_offset: i64) -> LocalClock {
        LocalClock::at((epoch_ns / 1_000_000_000) as i64 + utc_offset)
    }
    /// Local seconds at global step `step`, whole seconds.
    pub fn secs_at(&self, step: u64) -> Option<i64> {
        self.local0.map(|s| s.saturating_add((step / STEP_HZ) as i64))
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
```

- [ ] **Step 5: run green.** `cargo test --lib calendar::clock` → PASS. If `days_from_civil(2026,12,19)` is not
  20_806, check the test's constant with `date -u -d 2026-12-19 +%s` / 86400 before touching the code.
- [ ] **Step 6: commit** `feat(calendar): civil dates and the lock's local clock`.

---

### Task 2: The schedule (advent and hat) in the scene

**Files:** fill `src/calendar/schedule.rs`; modify `src/sim/mod.rs`, `src/sim/scene.rs`, `src/sim/place.rs`.

Rules (spec 3.1): segment date = `clock.date_at(segment * SEGMENT_STEPS)`. Advent Dec 1–24 → that many baubles,
Dec 25–26 → 24; star Dec 24–26; else none. Hat Dec 24–26. The tree: among `Kelp`/`GiantKelp` plants, prefer those rooted
on the largest-area visible screen (non-mirror; rooted = the screen's `visible` contains `(p.x, p.base_y)`, bottom edge
inclusive), then the tallest; ties → lowest index. No kelp → no advent.

- [ ] **Step 1: plumbing first (no behaviour).**
  - `src/calendar/schedule.rs`: a stub that compiles: `#[derive(Clone, Debug, Default, PartialEq)] pub struct Events {}`
    with `is_empty() -> bool { true }` and `hash_into(&self, _h: &mut u64) {}`, and
    `pub fn schedule(_clock: &LocalClock, _world: &World, _plants: &[Plant], _segment: u64) -> Events { Events::default() }`.
    `src/calendar/mod.rs`: `pub use schedule::{schedule, Events};` (add `Advent` in Step 4).
  - `src/sim/place.rs`: `Scene` gets `pub events: crate::calendar::Events,` (last field, doc: "Calendar events of this
    segment; empty on ordinary days"); `hash_into` ends with `self.events.hash_into(h);`. Every `Scene` literal uses
    `..Scene::default()`, so nothing else changes.
  - `src/sim/mod.rs`: `fn fnv` → `pub(crate) fn fnv`. `Sim` gets a field `clock: crate::calendar::LocalClock`.
    `Sim::new` and `Sim::with_population` keep their signatures and pass `LocalClock::none()`; add

    ```rust
    /// A sim whose scenes carry the calendar events of `clock` (the saver's; tests use `none`).
    pub fn with_clock(world: World, seed: u64, step: u64, clock: LocalClock) -> Sim
    ```

    Route all three through one private constructor. `advance_to` passes `&self.clock` to `new_scene_with`.
  - `src/sim/scene.rs`: `new_scene_with(world, seed, segment, population, clock: &LocalClock)`; `new_scene` passes
    `&LocalClock::none()`. Add `use crate::calendar::{self, LocalClock};` to `scene.rs`. Fix the three callers in
    `src/sim/population.rs` tests (`grep -n new_scene_with src/sim/population.rs`) → add `&LocalClock::none()`.
  - Reorder `new_scene_with` so the scene stays a plain `Scene` until the end:

    ```rust
    let mut scene = build_scene(world, &mut terrain, scene_seed);
    let terrain = Arc::new(terrain);
    scene.visits = visitors::schedule(world, &terrain, scene_seed);
    let fish = population::spawn(world, &terrain, &scene, scene_seed, population);
    let plants = plants::place_plants(world, &terrain, &scene, scene_seed);
    let (eels, crab) = bottom::spawn(&terrain, &scene.eels, scene.crab, scene_seed);
    // After plants: the advent tree is one of them (spec 2).
    scene.events = calendar::schedule(clock, world, &plants, segment);
    let scene = Arc::new(scene);
    let jellies = jelly::spawn(world, &terrain, scene_seed);
    ```

    (keep the existing order of the RNG-using calls exactly; only the `Arc::new` moves).
  - Run `cargo test` → still green except compile errors you are fixing. The state hashes must not change: run
    `cargo run --release -q -- state-hash --fixture docked --seed 7 --step 3000` before and after this step and compare.

- [ ] **Step 2: failing tests** in `src/calendar/schedule.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, DAY};
    use crate::fixtures;
    use crate::sim::{new_scene, PlantKind, Sim, SEGMENT_STEPS};
    use crate::world::World;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }
    fn noon(m: u32, d: u32) -> LocalClock {
        LocalClock::at(days_from_civil(2026, m, d) * DAY + 12 * 3600)
    }

    #[test]
    fn advent_counts_follow_the_date() {
        let w = world_of("docked");
        let plants = new_scene(&w, 1, 0).plants;
        assert!(plants.iter().any(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)), "docked seed 1 has no kelp: pick another seed");
        let count = |m, d| schedule(&noon(m, d), &w, &plants, 0).advent.map(|a| (a.baubles, a.star));
        assert_eq!(count(11, 30), None);
        assert_eq!(count(12, 1), Some((1, false)));
        assert_eq!(count(12, 19), Some((19, false)));
        assert_eq!(count(12, 23), Some((23, false)));
        assert_eq!(count(12, 24), Some((24, true)));
        assert_eq!(count(12, 26), Some((24, true)));
        assert_eq!(count(12, 27), None);
        assert_eq!(count(6, 15), None);
    }

    #[test]
    fn the_hat_is_for_christmas_only() {
        let w = world_of("docked");
        let plants = new_scene(&w, 1, 0).plants;
        for (d, want) in [(23, false), (24, true), (25, true), (26, true), (27, false)] {
            assert_eq!(schedule(&noon(12, d), &w, &plants, 0).hat, want, "Dec {d}");
        }
    }

    #[test]
    fn the_date_is_the_segment_start_s() {
        let w = world_of("docked");
        let plants = new_scene(&w, 1, 0).plants;
        // 23:50 on Nov 30: segment 0 is November, segment 1 starts on Dec 1 at 00:20
        let c = LocalClock::at(days_from_civil(2026, 11, 30) * DAY + 23 * 3600 + 50 * 60);
        assert!(schedule(&c, &w, &plants, 0).advent.is_none());
        assert_eq!(schedule(&c, &w, &plants, 1).advent.map(|a| a.baubles), Some(1));
    }

    #[test]
    fn the_tree_is_the_tallest_kelp_on_the_biggest_screen() {
        // `max_by` keeps the last of equal maxima (docked's two externals): test and code agree on that.
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let big = w.screens.iter().filter(|s| !s.mirror)
                .max_by(|a, b| (a.visible.w * a.visible.h).total_cmp(&(b.visible.w * b.visible.h))).unwrap();
            let mut with_tree = 0;
            for seed in 0..50u64 {
                let plants = new_scene(&w, seed, 0).plants;
                let Some(a) = schedule(&noon(12, 19), &w, &plants, 0).advent else {
                    assert!(!plants.iter().any(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)), "{name} {seed}");
                    continue;
                };
                with_tree += 1;
                let p = &plants[a.plant];
                assert!(matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp));
                let on = |q: &crate::sim::Plant| big.visible.contains_x(q.x) && q.base_y >= big.visible.y && q.base_y <= big.visible.bottom();
                let rivals = plants.iter().filter(|q| matches!(q.kind, PlantKind::Kelp | PlantKind::GiantKelp));
                if rivals.clone().any(on) {
                    assert!(on(p), "{name} seed {seed}: tree not on the biggest screen");
                    assert!(rivals.filter(|q| on(q)).all(|q| q.height <= p.height), "{name} seed {seed}: not the tallest");
                } else {
                    assert!(rivals.clone().all(|q| q.height <= p.height), "{name} seed {seed}: fallback is not the tallest kelp");
                }
            }
            if ["docked", "row3", "wide-right", "wide-left", "wide-only"].contains(&name) {
                assert!(with_tree >= 45, "{name}: a tree in only {with_tree} of 50 seeds");
            }
        }
    }

    #[test]
    fn no_events_leave_the_hash_as_it_was() {
        let w = world_of("docked");
        assert!(Sim::new(w.clone(), 7, 3000).state.plants.iter().any(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)), "docked seed 7 has no kelp: pick another seed");
        let plain = Sim::new(w.clone(), 7, 3000).state.hash();
        assert_eq!(Sim::with_clock(w.clone(), 7, 3000, LocalClock::none()).state.hash(), plain);
        assert_eq!(Sim::with_clock(w.clone(), 7, 3000, noon(6, 15)).state.hash(), plain);
        assert_ne!(Sim::with_clock(w.clone(), 7, 3000, noon(12, 19)).state.hash(), plain);
        assert_ne!(Sim::with_clock(w.clone(), 7, 3000, noon(12, 19)).state.hash(),
                   Sim::with_clock(w, 7, 3000, noon(12, 20)).state.hash());
        let _ = SEGMENT_STEPS;
    }
}
```

  If `RectMm` has no `contains_x`/`bottom`, use the helpers it does have (`src/geom.rs`); do not add new geometry types.
  The `>= 45` bar applies only to the big tanks; if one of them is legitimately lower, read the plant rules
  (`src/sim/plants/mod.rs`) and lower the bar for that fixture only, with a comment saying why.

- [ ] **Step 3: run red.** `cargo test --lib calendar::schedule`.
- [ ] **Step 4: implement** `src/calendar/schedule.rs` (replace the stub, keep the tests below it):

```rust
//! Per-segment event schedule: what the calendar asks of this segment's scene. Built once in
//! `new_scene`, after plants and fish, from the clock and the segment; stored in `Scene::events`.
//! Empty events add nothing to the scene's hash, so an ordinary day is exactly the old tank.
use super::clock::{Date, LocalClock};
use crate::sim::{fnv, Plant, PlantKind, SEGMENT_STEPS};
use crate::world::World;

/// The advent kelp: `plant` indexes `State::plants`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advent {
    pub plant: usize,
    pub baubles: u8,
    pub star: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Events {
    pub advent: Option<Advent>,
    /// The crab wears the Santa hat.
    pub hat: bool,
}

impl Events {
    pub fn is_empty(&self) -> bool {
        *self == Events::default()
    }
    pub fn hash_into(&self, h: &mut u64) {
        if self.is_empty() {
            return;
        }
        match self.advent {
            Some(a) => {
                fnv(h, 1);
                fnv(h, a.plant as u64);
                fnv(h, u64::from(a.baubles));
                fnv(h, u64::from(a.star));
            }
            None => fnv(h, 0),
        }
        fnv(h, u64::from(self.hat));
    }
}

/// Baubles and star for a date: Dec 1-24 one per day, 24 on Dec 25-26, the star Dec 24-26.
fn advent_for(d: Date) -> Option<(u8, bool)> {
    match (d.m, d.d) {
        (12, 1..=24) => Some((d.d as u8, d.d == 24)),
        (12, 25..=26) => Some((24, true)),
        _ => None,
    }
}

/// Tallest kelp rooted on the largest visible screen, else the tallest anywhere.
fn tree(world: &World, plants: &[Plant]) -> Option<usize> {
    let big = world.screens.iter().filter(|s| !s.mirror).max_by(|a, b| (a.visible.w * a.visible.h).total_cmp(&(b.visible.w * b.visible.h)));
    let on_big = |p: &Plant| big.is_some_and(|s| s.visible.contains_x(p.x) && p.base_y >= s.visible.y && p.base_y <= s.visible.bottom());
    let mut best: Option<(usize, bool, f64)> = None;
    for (i, p) in plants.iter().enumerate() {
        if !matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp) {
            continue;
        }
        let key = (on_big(p), p.height);
        if best.is_none_or(|(_, b, h)| key.0 && !b || key.0 == b && key.1 > h) {
            best = Some((i, key.0, key.1));
        }
    }
    best.map(|b| b.0)
}

pub fn schedule(clock: &LocalClock, world: &World, plants: &[Plant], segment: u64) -> Events {
    let Some(date) = clock.date_at(segment.saturating_mul(SEGMENT_STEPS)) else { return Events::default() };
    let advent = advent_for(date).and_then(|(baubles, star)| Some(Advent { plant: tree(world, plants)?, baubles, star }));
    Events { advent, hat: date.m == 12 && (24..=26).contains(&date.d) }
}
```

  `src/calendar/mod.rs`: `pub use schedule::{schedule, Advent, Events};`.
  `sim/mod.rs` may need `pub use` of `fnv` — import it as `crate::sim::fnv` (make the `fn` `pub(crate)`).
  (`Option::is_none_or` needs Rust 1.82; if the toolchain is older use `map_or(true, …)`.)

- [ ] **Step 5: run green.** `cargo test` (whole suite: snapshots and hashes must be unchanged).
- [ ] **Step 6: commit** `feat(calendar): advent and Santa hat in the segment schedule`.

---

### Task 3: Draw the baubles, star and hat

**Files:** modify `src/render/pixel/plants.rs`, `src/render/pixel/creatures.rs`, `src/render/pixel/mod.rs`; create
`src/render/pixel/events.rs`.

- [ ] **Step 1: extract the stem geometry from `kelp()`** without changing a pixel:

```rust
/// Where a kelp's stem is on this canvas: the root row, the rows it rises and its width - 1.
pub(super) struct Stem {
    pub base: i32,
    pub rows: i32,
    pub w: i32,
}

pub(super) fn stem(e: &Env, p: &Plant) -> Stem {
    let w: i32 = if p.height >= THICK_MM { 2 } else { 1 };
    let base = e.ground_row(e.col_round(p.x)) + KELP_SINK;
    Stem { base, rows: (p.height / e.f.ky).ceil().clamp(0.0, 4000.0) as i32, w }
}

/// Left cell of the stem at canvas row `cy` at plant time `e.t` (the old closure `left`).
pub(super) fn stem_left(e: &Env, p: &Plant, s: &Stem, cy: i32) -> i32 { /* body of `left`, with t = e.t * KELP_PACE */ }
```

  `kelp()` uses them. Also make `KELP_REACH` `pub(super)`. Run `cargo test` → snapshots unchanged (this proves it).
  Commit `refactor(render): kelp stem geometry as functions`.

- [ ] **Step 2: failing tests** in `src/render/pixel/events.rs` (use the helpers in `plants::tests`: `world_of`,
  `vp_of`, `with_env`; and the `canvas(world, i, state, hour)` pattern from `glow.rs` tests, copied locally):

  - `bauble_spots_are_distinct_and_hang_on_the_stem`: for `docked` seed 1..10 on Dec 24 (`Sim::with_clock(.., 900, ..)`),
    `bauble_spots(e, p, s, n)` returns `n` spots, pairwise distinct, each within `w + 3` cells of `stem_left` at its row.
  - `nothing_changes_without_events`: the canvas of every screen of `docked` seed 3 at 12:00 and 22:00 is equal
    between `Sim::new` and `Sim::with_clock(.., noon(6, 15))`.
  - `advent_draws_only_near_the_tree_and_the_crab`: Dec 24 22:00 vs the same sim with `events` cleared
    (`Arc::make_mut`-style: clone the scene, set `events = Events::default()`): every differing cell lies within
    `KELP_REACH` (in cells, plus 8 for the star and halo) of the tree's root column, or within 12 cells of the crab.
    And at least `24 * 4` cells differ on the tree's screen.
  - `the_hat_sits_on_the_crab` (in `creatures.rs`'s `tests` module, which can call the private `crab_sink`): draw `crab` alone (via `with_env`) with `hat` false, then true, for a crab
    found on a screen (search `docked` seeds 0..50 for a state whose crab `e.sees` and whose ground row is on the
    canvas, as `the_crab_is_drawn_only_on_the_screen_that_reaches_its_ground` does). With anchor `ax =
    e.col_round(crab.x)` and `ay = (e.ground_row(ax) + crab_sink(&state.scene)).min(c.h - 1)` (the foot row; a crab in
    front of a wreck sinks 12 rows, not 1), every differing cell has x in `ax-4..=ax+4` and y in
    `ay-11..=ay-6`, and at least 8 cells differ.
  - `incremental_equals_full_with_events`: Dec 24 22:00, docked screen with the tree, 60 consecutive frames drawn
    incrementally equal a fresh full draw of the last state (copy the existing incremental test in `mod.rs` tests and
    give it the clock).

- [ ] **Step 3: run red.**
- [ ] **Step 4: implement** `src/render/pixel/events.rs`:

```rust
//! Calendar events on the canvas: the advent kelp's baubles and star (lit by depth by day, glowing
//! at night) and the crab's Santa hat. Positions come from the plant's stem at the 10 Hz plant
//! clock, so baubles sway with their kelp and change on the same ticks as the kelp itself.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::{stem, stem_left, Env, Stem, KELP_REACH};
use crate::noise::smoothstep;
use crate::sim::{Plant, State};

/// Fixed slots up the stem, as a share of its height: 24, from 25% to 95%. Day n fills slot
/// `(n * 7) % 24`, so the tree fills evenly instead of from the bottom up.
const SLOTS: usize = 24;
const LOW: f64 = 0.25;
const HIGH: f64 = 0.95;
/// Bauble colours: (light, base, dark). Red, gold, silver in turn.
const BAUBLES: [(u32, u32, u32); 3] = [(0xff7a7a, 0xc8283a, 0x7a1020), (0xfff0a0, 0xe8b030, 0x8a6010), (0xffffff, 0xc8d0dc, 0x707a8a)];
const STAR: u32 = 0xffe066;
const STAR_CORE: u32 = 0xfffbe0;
/// Night glow: halo radius (cells) and strength, full from `NIGHT_FULL` night amount.
const BAUBLE_HALO: (i32, f64) = (4, 0.45);
const STAR_HALO: (i32, f64) = (7, 0.6);
const NIGHT_FROM: f64 = 0.3;
const NIGHT_FULL: f64 = 0.5;

/// Top-left cell of each of the first `n` baubles (2x2 each) and its colour index.
pub(super) fn bauble_spots(e: &Env, p: &Plant, s: &Stem, n: u8) -> Vec<(i32, i32, usize)> {
    (0..usize::from(n).min(SLOTS))
        .map(|i| {
            let slot = (i * 7) % SLOTS;
            let fr = LOW + (HIGH - LOW) * (slot as f64 + 0.5) / SLOTS as f64;
            let cy = s.base - (fr * p.height / e.f.ky).round() as i32;
            let left = stem_left(e, p, s, cy);
            let x = if slot % 2 == 0 { left + s.w + 1 } else { left - 2 };
            (x, cy, i % 3)
        })
        .collect()
}

fn tree<'a>(e: &Env, state: &'a State) -> Option<(&'a Plant, crate::calendar::Advent)> {
    let a = state.scene.events.advent?;
    let p = state.plants.get(a.plant)?;
    e.sees(p.x, KELP_REACH).then_some((p, a))
}

/// Baubles and star, drawn right after the kelp so fish and crab pass in front.
pub(super) fn advent(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, a)) = tree(e, state) else { return };
    let s = stem(e, p);
    for (x, y, k) in bauble_spots(e, p, &s, a.baubles) {
        let (light, base, dark) = BAUBLES[k];
        let (xf, yf) = (f64::from(x), f64::from(y));
        e.pl_hex(c, xf, yf, light);
        e.pl_hex(c, xf + 1.0, yf, base);
        e.pl_hex(c, xf, yf + 1.0, base);
        e.pl_hex(c, xf + 1.0, yf + 1.0, dark);
    }
    if a.star {
        let (x, y) = star_cell(e, p, &s);
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            e.pl_hex(c, f64::from(x + dx), f64::from(y + dy), if dx == 0 && dy == 0 { STAR_CORE } else { STAR });
        }
    }
}

fn star_cell(e: &Env, p: &Plant, s: &Stem) -> (i32, i32) {
    let top = s.base - s.rows - 2;
    (stem_left(e, p, s, top + 2) + s.w / 2, top)
}

/// At night: halos and unlit (bright) baubles and star, drawn with the other glows, last.
pub(super) fn advent_glows(c: &mut Canvas, e: &Env, state: &State) {
    let k = smoothstep(((f64::from(e.light.night) - NIGHT_FROM) / (NIGHT_FULL - NIGHT_FROM)).clamp(0.0, 1.0));
    if k <= 0.0 {
        return;
    }
    let Some((p, a)) = tree(e, state) else { return };
    let s = stem(e, p);
    // The cells brighten with the halo (blend by k), so nothing pops on at dusk.
    let a32 = k as f32;
    for (x, y, i) in bauble_spots(e, p, &s, a.baubles) {
        let (light, base, _) = BAUBLES[i];
        c.glow(x, y, BAUBLE_HALO.0, hex(base), BAUBLE_HALO.1 * k);
        c.blend(x, y, hex(light), a32);
        c.blend(x + 1, y, hex(base), a32);
        c.blend(x, y + 1, hex(base), a32);
    }
    if a.star {
        let (x, y) = star_cell(e, p, &s);
        c.glow(x, y, STAR_HALO.0, hex(STAR), STAR_HALO.1 * k);
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
            c.blend(x + dx, y + dy, hex(if dx == 0 && dy == 0 { STAR_CORE } else { STAR }), a32);
        }
    }
}
```

  (`noise::smoothstep` takes one argument in 0..1, as `glow.rs` uses it; `Canvas::put` ignores off-canvas cells.) Hat, in `creatures::crab`: new last parameter `hat: bool`; after the body,
  if `hat`, draw (offsets from the anchor `(x, y)`, `t = if crab.dir < 0.0 { 1.0 } else { -1.0 }` so the tip trails):

```rust
const HAT_RED: u32 = 0xd02030;
const HAT_WHITE: u32 = 0xf4f4f0;
// (dx, dy, white?) - brim between the eyes, cone, drooping tip with a pompom
const HAT: [(f64, f64, bool); 10] = [(-1.0, -7.0, true), (0.0, -7.0, true), (1.0, -7.0, true),
    (-1.0, -8.0, false), (0.0, -8.0, false), (1.0, -8.0, false), (0.0, -9.0, false), (1.0, -9.0, false),
    (2.0, -10.0, false), (3.0, -10.0, true)];
```

  each cell at `(x + t * dx, y + dy)` via `e.pl_hex`. In `mod.rs`: `mod events;`; call `events::advent(&mut cur, &env,
  state)` right after `plants::kelps(...)`; pass `state.scene.events.hat` to `creatures::crab`; call
  `events::advent_glows(&mut cur, &env, state)` right after `glow::glows(...)`. Update the crab tests' calls with `false`.

- [ ] **Step 5: run green.** `cargo test`. Snapshots must be unchanged.
- [ ] **Step 6: commit** `feat(render): advent baubles, star and the crab's Santa hat`.

---

### Task 4: The clock reaches the saver and the CLI

**Files:** modify `src/daylight.rs`, `src/saver.rs`, `src/cli.rs`.

- [ ] **Step 1: failing tests.**
  - `daylight`: `utc_offset(1_800_000_000)` is `Some(o)` with `o.abs() <= 14 * 3600`.
    `clock_from(e, n, None, Some(3600))` = `LocalClock::from_epoch(e, 3600)`; offset None → `from_epoch(e, 0)`.
    `FISHLOCK_NOW` is the local time **at step 0** (spec 1), the same for every saver of a lock however late it
    started: `clock_from(e, n, Some(local), _)` = `LocalClock::at(local)` for `e != 0`. Only with `e == 0` (`smoke`,
    `preview` without the lock script, where step 0 is 1970) it is the time at the saver's start:
    `LocalClock::at(local - n / 1e9)`. Test both, and that two savers with the same `e` and `forced` but `n` 10 minutes
    apart get the same clock.
  - `cli` (unit tests, with `--out` a temp dir like the existing ones): `render-png --now 2026-12-24T22:00 --fixture
    tiny --secs 0` succeeds; `--now 2026-13-01T00:00` and `--now x` fail with an error naming `--now`; `--now` with
    `--visitor` fails (`--visitor draws without the calendar`); `USAGE` contains `--now`.
  - `tests/cross_process.rs` (runs the binary): give `hash()` an extra args slice. `state-hash --fixture docked --seed 7
    --step 3000 --now 2026-12-19T12:00` is the same in two processes and differs from the same without `--now`;
    `--now 2026-06-15T12:00` equals the hash without `--now`.

- [ ] **Step 2: run red.**
- [ ] **Step 3: implement.** In `daylight.rs`:

```rust
/// Seconds east of UTC at unix time `secs` under the process's TZ; None if localtime_r fails.
pub fn utc_offset(secs: i64) -> Option<i64> { /* localtime_r as in local_hm; Some(tm.tm_gmtoff as i64) */ }

/// `FISHLOCK_NOW` (`YYYY-MM-DDTHH:MM`, local time *now*), with a warning when it is set but bad.
pub fn now_override() -> Option<i64> { /* parse_now; eprintln!("fishlock: ignoring FISHLOCK_NOW={v:?}") when bad */ }

/// Pure part of `local_clock`: `forced` is FISHLOCK_NOW's local seconds, `offset` the TZ offset
/// measured at the epoch (or at `now_ns` when the epoch is 0, as for `smoke` and `preview`).
pub fn clock_from(epoch_ns: u64, now_ns: u64, forced: Option<i64>, offset: Option<i64>) -> LocalClock {
    match forced {
        // The lock's step 0: identical for every saver of the lock.
        Some(local) if epoch_ns != 0 => LocalClock::at(local),
        // No lock epoch (step 0 is 1970): the forced time is this saver's start.
        Some(local) => LocalClock::at(local - (now_ns / 1_000_000_000) as i64),
        None => LocalClock::from_epoch(epoch_ns, offset.unwrap_or(0)),
    }
}

/// The calendar clock of this lock, and whether FISHLOCK_NOW forced it (then the light follows it).
pub fn local_clock(epoch_ns: u64, now_ns: u64) -> (LocalClock, bool) {
    let at = if epoch_ns == 0 { now_ns } else { epoch_ns } / 1_000_000_000;
    let forced = now_override();
    (clock_from(epoch_ns, now_ns, forced, utc_offset(at as i64)), forced.is_some())
}

/// The light hour for a frame: FISHLOCK_HOUR wins; with FISHLOCK_NOW the light follows the forced
/// clock; else the local clock as before.
pub fn frame_hour(clock: &LocalClock, forced: bool, step: u64, now_ns: u64) -> f64 {
    if forced && parse_override(std::env::var("FISHLOCK_HOUR").ok().as_deref()).is_none() {
        return clock.light_hour(step).unwrap_or(12.0);
    }
    hour_at(now_ns)
}
```

  `saver.rs` (it never reads `FISHLOCK_NOW` itself): after `params`, `let start = now_ns(); let (clock, forced) =
  daylight::local_clock(params.epoch_ns, start);`; the sim becomes `Sim::with_clock(world, params.seed,
  step_index(params.epoch_ns, start), clock.clone())`; in the loop compute `let step = step_index(params.epoch_ns,
  now);`, keep `if sim.advance_to(step) { renderer.invalidate(); }` exactly, and draw with
  `daylight::frame_hour(&clock, forced, step, now)`.

  `cli.rs`: `--now` → `parse_now`, error `--now {v}: want YYYY-MM-DDTHH:MM, a real local date and minute`. It is the
  local time at step 0. `render-png`: `Sim::with_clock(.., LocalClock::at(t))` (the forced-visitor path keeps `Sim`
  without a clock); hour = `--hour` if given, else with `--now` `clock.light_hour(step)`, else 12. `parse_hour` returns
  `Option<f64>` for that. `--now` together with `--visitor` is an error (the forced visit replaces the scene's
  schedule without a clock). `state-hash`: same clock. USAGE lines for both commands gain `[--now YYYY-MM-DDTHH:MM]`.

- [ ] **Step 4: run green.** `cargo test`.
- [ ] **Step 5: commit** `feat: FISHLOCK_NOW and --now drive the calendar`.

---

### Task 5: Look, cost, install, docs

- [ ] **Step 1: renders** (orchestrator looks at them itself, zooming into `screenN.png`), seeds 1–6:
  `fishlock render-png --fixture F --seed S --now N --out /tmp/fl-advent/F-S-N` for F in docked, row3, mobile,
  wide-right and N in `2026-12-19T12:00`, `2026-12-19T22:00`, `2026-12-24T22:00`, `2026-12-25T12:00`. Check: baubles read
  as baubles on a kelp (not as fish, not floating), the star on top, halos soft not blotchy, the hat reads as a Santa hat
  and sits on the crab. Tune colours/offsets in `events.rs` only. Show Israel the best ones (docked Dec 19 22:00 and
  Dec 24 22:00 at least) before installing.
- [ ] **Step 2: cost record.** In `tests/cost.rs` add `run_with(.., clock: LocalClock)` (and make `run` call it with
  `none`), plus an `#[ignore]`d `record_advent_cost` printing mean/worst damage for docked screens on Dec 24 22:00 and
  Dec 19 12:00, seeds 1–6. Also record whether a whole-tank damage share above 0 appears on Dec 24 day vs night (halos). Run `cargo test --release --test cost -- --ignored --nocapture record_advent` and append the
  numbers to `docs/superpowers/progress/FACTS.md`. Not a gate; if the mean on an external rises by more than 1 point,
  tell Israel.
- [ ] **Step 3: docs.** README: `FISHLOCK_NOW`, `--now` in the commands table, a short "Calendar events" section (what
  happens when, and that `render-png --now` shows it), the DST landmine. Progress file `docs/superpowers/progress/2026-12-19-calendar-events.md` (create it in the rich-tank file's format):
  row for phase 01 and a handover.
- [ ] **Step 4: gate.** Opus reviewer on `git diff <phase start>..HEAD` with this file and the spec sections; fix what
  is real.
- [ ] **Step 5: install.** `scripts/install.sh` (runs tests, smoke, atomic copy). Commit, push.
