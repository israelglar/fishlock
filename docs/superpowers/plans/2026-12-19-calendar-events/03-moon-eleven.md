# Phase 03 — Full moon, coral spawning, 11:11

Spec sections: 1 (clock), 2 (schedule, `Window`, per-step dates), 3.2 (moon, spawning), 3.5 (11:11), 4 (rendering, light
cache, draw order), 6 (moon, render tests), 7 (stage 3). Read `00-index.md` ground rules first. Phases 01-02 are done:
`src/calendar/{clock,schedule,fireworks}.rs`, `Scene::events`, `render/pixel/{events,fireworks}.rs`, `--now`.

Result: on the nights round a full moon the night light turns silver and a little brighter; on the 3rd-5th evenings after
it, corals sometimes release a 3-minute cloud of pink and white eggs that rise and fade; every day at 11:11 and 23:11
for one minute the temple doorway glows, one wreck porthole lights up, the chest lid opens a crack and the arch moss
sparkles. The birthday heart and `dates.toml` are phase 04.

## Decisions taken in this phase (also in `00-index.md` deviations)

- **Moon from Meeus, not the mean month.** The spec's mean synodic month misses the published full moons of 2025-2027 by
  up to 13.0 h (Jan 2025), over the spec's own 12 h test. `full_moon(k)` adds the 7 largest periodic terms of Meeus,
  *Astronomical Algorithms* ch. 49 (same reference new moon, 2000-01-06 18:14 UTC): measured within 4 min of the table.
- **`LocalClock` gets `utc_offset` back.** Phase 01 folded it into `local0`; the moon needs UTC. `LocalClock::at` (tests,
  `--now`) has offset 0, so `--now` renders treat the given time as UTC for the moon (at most 14 h off). The saver's
  clock, `FISHLOCK_NOW` included, keeps the measured offset.
- **`Light::at(hour)` stays; `Light::at_moon(hour, moon)` is new**, `at(h) == at_moon(h, 0.0)`. Same thing as the spec's
  `Light::at(hour, moon)` without touching 30 test callers.
- **11:11 cells are drawn early** (right after the far fish, before jellies and plants), halos late with the other glows:
  a fish in front of the temple must still hide the doorway. The spec put them last.
- **`schedule()` takes `&Scene`** instead of `&[f64]` vents: spawning needs the corals.
- **After the tasks (look and gate):** the temple doorway is a `Canvas::glow` halo, centre 6 rows above the doorway's floor,
  r 30 cells, 0.7, × 0.3 in full day (a per-cell fill read as a flat panel; its test allows the halo 30 rows below the
  anchor). `CRACK_A` 0.8. Moss sparkles `0xf6ffe0` with a 0.35 plus, re-picked every 24 steps. Egg rise 1.5-3.0 mm/s.
  Porthole cells are computed once per process, arch moss cached per seed. Eggs and 11:11 live in `spawning.rs` and
  `elevens.rs`.

## Files

| File | Responsibility |
|---|---|
| Modify `src/calendar/clock.rs` | `LocalClock::utc_offset`, `utc_at` |
| Modify `src/daylight.rs` | forced clocks keep the measured offset |
| Create `src/calendar/moon.rs` | `full_moon`, `nearest_full`, `moonlight`, `spawns`, `Egg`, `eggs` |
| Modify `src/calendar/schedule.rs` | `Window`, `Events::{moon, spawns, elevens}`, hash, `elevens()`, `schedule(.., &Scene, ..)` |
| Modify `src/calendar/mod.rs`, `src/sim/scene.rs` | module, re-exports, the new argument |
| Modify `src/render/pixel/light.rs`, `backdrop.rs`, `mod.rs` | moonlight, silver shafts, light cache keyed on (hour, moon) |
| Create `src/render/pixel/spawning.rs` | draw eggs |
| Modify `src/render/pixel/props/{mod,temple,wreck,chest,arch}.rs` | expose anchors and the cells the overlays need |
| Create `src/render/pixel/elevens.rs` | 11:11 details |
| Modify `src/render/pixel/glow.rs` | `glint_at`, shared with the chest crack |
| Modify `src/render/pixel/events.rs` tests | strip advent and hat only, keep the moon |
| Modify `tests/cross_process.rs`, `tests/cost.rs`, `README.md`, progress files | determinism, cost, docs |

## Numbers

```rust
// src/calendar/moon.rs. Lanes must be unique; no comment after the value (the lane test reads the line).
const SPAWN_LANE: u64 = 0xC05A_0001;
const SYNODIC: f64 = 29.530588861;
/// JDE of lunation 0, the new moon of 2000-01-06 18:14 UTC; JD of the unix epoch.
const K0_JDE: f64 = 2_451_550.097_66;
const UNIX_JD: f64 = 2_440_587.5;
/// Moonlight while the full moon is at most this far from the segment's start, seconds.
const FULL_SPAN: i64 = DAY;
/// Spawning: local dates this many days after the full moon's local date, these local hours.
const SPAWN_DAYS: [i64; 3] = [3, 4, 5];
const SPAWN_HOURS: (i64, i64) = (20, 24);
pub const EPISODE_SECS: i64 = 180;
const SPAWN_CHANCE: f64 = 0.5;
/// Eggs per episode (the spec's cap on screen), release spread, one coral's puff, rise speed mm/s,
/// wobble mm, fade under the surface mm, fade at the episode's end s.
pub const EGGS: usize = 120;
const RELEASE: f64 = 100.0;
const PUFF: f64 = 12.0;
const RISE_SPEED: (f64, f64) = (2.0, 4.0);
const WOBBLE: f64 = 1.2;
const FADE: f64 = 25.0;
const END_FADE: f64 = 15.0;
const EGG_COLOURS: [u32; 2] = [0xffb6d5, 0xfff6f0]; // pink, white
```

Render numbers (`light.rs`, `spawning.rs`, `elevens.rs`) are starting points, tuned on renders in task 6:
`MOON_TOP 0x4a6f9e`, `MOON_MID 0x1a3a6e`, `MOON_DEEP 0x0a1838` mixed in by 0.30 / 0.25 / 0.15 × w, `MOON_TINT [0.62, 0.70,
0.92]` by 0.35 × w, shaft → 0.6 × w + shaft × (1 − w), shaft colour toward `[225, 235, 255]` by w, where
`w = moon × night`. Egg alpha × 0.85, self-lit. Doorway `0xffcf7a` at 0.18 (lintel) to 0.40 (floor); porthole `0xffd66b`
+ halo r 5 at 0.5; crack `0xffe9a0` at 0.9 + glint; moss sparkles `0xeaffc8`, 5 cells per 12 steps.

---

### Task 1: Clock offset and the moon

- [ ] **Step 1: `LocalClock`** (`clock.rs`): add `pub utc_offset: i64` (seconds east; `Default` 0). `at(local0)` sets 0;
  `from_epoch(epoch_ns, off)` stores `off`; new `pub fn utc_at(&self, step: u64) -> Option<i64>` = `secs_at(step) -
  utc_offset` (saturating). `daylight::clock_from`: both forced arms become `LocalClock { utc_offset: offset.unwrap_or(0),
  ..LocalClock::at(...) }`. Existing tests: `a_forced_time_is_step_zero_whatever_the_start_time` compares a `Some(0)` and a
  `Some(3600)` clock; make it compare `.local0` only (it is about the start time not mattering). Add one: forced with
  `Some(3600)` has `utc_offset == 3600` and the same `local0` as with `Some(0)`.
- [ ] **Step 2: failing tests** in `src/calendar/moon.rs` (imports: `std::f64::consts::TAU`, `crate::rng::{mix, Rng}`,
  `crate::sim::{Coral, SEGMENT_STEPS, STEP_HZ}`, `crate::terrain::Terrain`, `super::clock::{LocalClock, DAY}`, and in task 2
  `super::schedule::Window`):
  - `full_moons_match_the_published_table`: the 37 full moons of 2025-2027 (UTC, minute), source comment
    `Fred Espenak, astropixels.com "Phases of the Moon 2001-2100 (GMT)"`:
    `2025-01-13 22:27, 02-12 13:53, 03-14 06:55, 04-13 00:22, 05-12 16:56, 06-11 07:44, 07-10 20:37, 08-09 07:55, 09-07 18:09,
    10-07 03:48, 11-05 13:19, 12-04 23:14; 2026-01-03 10:03, 02-01 22:09, 03-03 11:38, 04-02 02:12, 05-01 17:23, 05-31 08:45,
    06-29 23:57, 07-29 14:36, 08-28 04:18, 09-26 16:49, 10-26 04:12, 11-24 14:53, 12-24 01:28; 2027-01-22 12:17, 02-20 23:23,
    03-22 10:44, 04-20 22:27, 05-20 10:59, 06-19 00:44, 07-18 15:45, 08-17 07:29, 09-15 23:03, 10-15 13:47, 11-14 03:26,
    12-13 16:09`. For each, `nearest_full(t ± 10 days)` and `nearest_full(t)` are within 1 h of `t` (spec: 12 h; measured
    4 min). Times via `days_from_civil(..) * DAY + h * 3600 + m * 60`.
  - `moonlight_is_on_within_a_day_of_full`: `LocalClock::at` (offset 0) at 2026-12-24 00:00 → `moonlight(&c, 0) == 1.0`;
    2026-12-25 01:00 → 1.0 (23.5 h after); 2026-12-26 00:00 → 0.0; 2026-12-19 12:00 → 0.0; `LocalClock::none()` → 0.0;
    segment 1 of 2026-12-25 01:20 (starts 01:50, 24.4 h after) → 0.0. With `utc_offset = 7200` and local 2026-12-25 03:00
    (01:00 UTC) → 1.0.
- [ ] **Step 3: run red.**
- [ ] **Step 4: implement**:

```rust
/// Unix seconds of full moon `k` (k = 0: 2000-01-21): Meeus ch. 49, mean phase plus its 7 largest terms.
pub fn full_moon(k: i64) -> f64 {
    let k = k as f64 + 0.5;
    let r = f64::to_radians;
    let (m, mp, f) = (r(2.5534 + 29.105_356_70 * k), r(201.5643 + 385.816_935_28 * k), r(160.7108 + 390.670_502_84 * k));
    let c = -0.40614 * mp.sin() + 0.17302 * m.sin() + 0.01614 * (2.0 * mp).sin() + 0.01043 * (2.0 * f).sin()
        + 0.00734 * (mp - m).sin() - 0.00515 * (mp + m).sin() + 0.00209 * (2.0 * m).sin();
    (K0_JDE + SYNODIC * k + c - UNIX_JD) * DAY as f64
}

/// Unix seconds of the full moon nearest to unix second `t`.
pub fn nearest_full(t: i64) -> f64 {
    let k = ((t as f64 / DAY as f64 + UNIX_JD - K0_JDE) / SYNODIC - 0.5).round() as i64;
    let d = |v: f64| (v - t as f64).abs();
    [k - 1, k, k + 1].map(full_moon).into_iter().fold(f64::NAN, |best, v| if best.is_nan() || d(v) < d(best) { v } else { best })
}

/// 1 when the full moon is within a day of the segment's start, else 0 (spec 3.2).
pub fn moonlight(clock: &LocalClock, segment: u64) -> f64 {
    let Some(t) = clock.utc_at(segment.saturating_mul(SEGMENT_STEPS)) else { return 0.0 };
    if (nearest_full(t) - t as f64).abs() <= FULL_SPAN as f64 { 1.0 } else { 0.0 }
}
```

  `Events` gets `pub moon: f64` (doc: "0..1 extra moonlight, constant for the segment"); `schedule` sets
  `moon: moon::moonlight(clock, segment)`. `hash_into`, after the bursts block: `if self.moon != 0.0 { fnv(h, 0x4d4f_4f4e);
  fnv(h, self.moon.to_bits()); }`. `calendar/mod.rs`: `pub mod moon;` + `pub use moon::{moonlight, nearest_full};`.
- [ ] **Step 5: run green**, whole `cargo test`. `cargo run --release -- state-hash --fixture docked --seed 7 --step 3000`
  and `--step 60000` still `7677951f336af9c9` / `59b9529036607118` (check the exact CLI form in `src/cli.rs` usage text).
- [ ] **Step 6: commit** `feat(calendar): full moon from the date, moonlight in the schedule`.

### Task 2: Spawning and 11:11 schedules

- [ ] **Step 1: types.** In `schedule.rs`:

```rust
/// Steps local to the segment (0..SEGMENT_STEPS), like `Visit::start_step`. End exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window { pub start_step: u64, pub end_step: u64 }
impl Window { pub fn contains(&self, step: u64) -> bool { (self.start_step..self.end_step).contains(&step) } }
```

  `Events` gets `pub spawns: Vec<Window>` (coral spawning episodes) and `pub elevens: Vec<Window>` (the 11:11 and 23:11
  minutes in this segment). `hash_into`, after moon: for `(tag, ws)` in `[(0x5350_4157, &self.spawns), (0x1111, &self.elevens)]`,
  only when `ws` is not empty: `fnv(h, tag); fnv(h, ws.len() as u64);` then each `start_step`, `end_step`.
  `schedule(clock, world, terrain, plants, scene: &Scene, scene_seed, segment)` (`crate::sim::Scene`); fireworks get
  `&scene.vents`. `scene.rs`: `let events = calendar::schedule(clock, world, &terrain, &plants, &scene, scene_seed, segment);`.
  Fix the existing calls in `schedule.rs` tests (`&st.scene.vents` → `&st.scene`). Re-export `Window` from `calendar`.
- [ ] **Step 2: failing tests.** Clocks via `LocalClock::at(days_from_civil(y, m, d) * DAY + secs)`; full moon 2026-12-24
  01:28 UTC, so with offset 0 spawning evenings are Dec 27, 28 and 29.
  - `moon.rs` `spawning_comes_three_to_five_evenings_after_full_moon`: `spawns(&clock, true, mix(seed, s), s)` (the scene
    seed of segment `s`, as `new_scene` makes it) for seeds 0..200 and segments 0..8 from Dec 27 20:00: every window is
    `EPISODE_SECS as u64 * STEP_HZ` steps long, `end_step <= SEGMENT_STEPS`, and its
    start's local time (`clock.secs_at(s * SEGMENT_STEPS + start_step)`) is in 20:00..=23:57 of Dec 27; between 35% and
    65% of (seed, segment) pairs get one; never more than one per segment. Dec 28 and Dec 29 20:00 segment 0: some seed
    gets one. Dec 26 20:00, Dec 30 20:00, Dec 27 12:00: none for any seed. `has_corals = false`: none.
  - `spawning_needs_three_minutes_of_the_window`: Dec 27 19:45 (segment overlaps 15 min): every start ≥ step 27000 (20:00);
    Dec 27 23:58 (2 min before midnight): none for any seed; Dec 27 23:57: some seed gets exactly `[0, 5400)`.
  - `spawning_follows_the_local_date_of_the_full_moon`: `utc_offset = -7200` (full moon at Dec 23 23:28 local): Dec 26
    21:00 local → some seed spawns; Dec 29 21:00 local → none for any seed.
  - `schedule.rs` `eleven_eleven_is_one_minute_twice_a_day`: `elevens(&c, 0)` for 11:00 → `[19800, 21600)`; 23:00 →
    `[19800, 21600)`; for a clock at 11:10:30 (`+ 30` s) → `[900, 2700)`; 11:11:30 → `[0, 900)`; 12:00 and 00:00 → empty;
    segment 1 of 10:41 (starts 11:11) → `[0, 1800)`; `LocalClock::none()` → empty.
  - `no_events_leave_the_hash_as_it_was` gains: `Sim::with_clock(w, 7, 3000, noon(6, 15))` events are empty (already
    implied: keep it passing) and a clock at 2026-11-24 12:00 (full moon) has `moon == 1.0` and a different hash.
- [ ] **Step 3: run red.**
- [ ] **Step 4: implement** in `moon.rs`:

```rust
/// The segment's coral spawning episode, if any (spec 3.2): the local date at the segment's start is 3-5 days after the
/// local date of the full moon, at least EPISODE_SECS of 20:00-24:00 fall inside the segment, and a 50% draw says yes.
pub fn spawns(clock: &LocalClock, has_corals: bool, scene_seed: u64, segment: u64) -> Vec<Window> {
    let Some(l0) = clock.secs_at(segment.saturating_mul(SEGMENT_STEPS)) else { return Vec::new() };
    if !has_corals { return Vec::new(); }
    let day = l0.div_euclid(DAY);
    // The full moon whose local date is 3-5 days back is the one nearest to 4 days back.
    let probe = (day - 4) * DAY + DAY / 2 - clock.utc_offset;
    let full_day = (nearest_full(probe).floor() as i64).saturating_add(clock.utc_offset).div_euclid(DAY);
    if !SPAWN_DAYS.contains(&(day - full_day)) { return Vec::new(); }
    let len = (SEGMENT_STEPS / STEP_HZ) as i64;
    let (o0, o1) = (l0.max(day * DAY + SPAWN_HOURS.0 * 3600), (l0 + len).min(day * DAY + SPAWN_HOURS.1 * 3600));
    if o1 - o0 < EPISODE_SECS { return Vec::new(); }
    let mut rng = Rng::new(mix(scene_seed, SPAWN_LANE));
    if rng.f64() >= SPAWN_CHANCE { return Vec::new(); }
    let (lo, hi) = ((o0 - l0) as u64 * STEP_HZ, (o1 - EPISODE_SECS - l0) as u64 * STEP_HZ);
    let start = (lo + (rng.f64() * (hi - lo + 1) as f64) as u64).min(hi);
    vec![Window { start_step: start, end_step: start + EPISODE_SECS as u64 * STEP_HZ }]
}
```

  and in `schedule.rs`:

```rust
/// The local minutes 11:11 and 23:11 inside `segment`, clipped to it (spec 3.5).
pub fn elevens(clock: &LocalClock, segment: u64) -> Vec<Window> {
    let Some(l0) = clock.secs_at(segment.saturating_mul(SEGMENT_STEPS)) else { return Vec::new() };
    let len = (SEGMENT_STEPS / STEP_HZ) as i64;
    let mut out = Vec::new();
    for day in l0.div_euclid(DAY)..=(l0 + len).div_euclid(DAY) {
        for m in [11 * 3600 + 11 * 60, 23 * 3600 + 11 * 60] {
            let (a, b) = ((day * DAY + m).max(l0), (day * DAY + m + 60).min(l0 + len));
            if a < b { out.push(Window { start_step: (a - l0) as u64 * STEP_HZ, end_step: (b - l0) as u64 * STEP_HZ }); }
        }
    }
    out
}
```

  `schedule` sets `spawns: moon::spawns(clock, !scene.corals.is_empty(), scene_seed, segment)`, `elevens: elevens(clock, segment)`.
- [ ] **Step 5: run green**, whole suite; hashes of task 1 step 5 unchanged. Add to `tests/cross_process.rs`
  `moon_spawning_and_eleven_are_the_same_in_two_processes`: seed 7 step 3000 with `--now 2026-11-24T22:00` and
  `2026-06-15T11:10` (11:11 falls in segment 0); spawning with `--now 2026-11-27T21:00` on a seed found with the library,
  `(1..50).find(|&s| !Sim::with_clock(docked, s, 3000, clock).state.scene.events.spawns.is_empty())` (seed 7 does not
  spawn there), assert one is found. Each: equal in two processes and different from plain.
- [ ] **Step 6: commit** `feat(calendar): coral spawning and 11:11 schedules`.

### Task 3: Moonlight

- [ ] **Step 1: failing tests.**
  - `light.rs` `moonlight_changes_only_nights`: `at_moon(12.0, 1.0) == at(12.0)`; `at_moon(23.0, 1.0)`: `moon == 1.0`, `shaft > at(23.0).shaft + 0.2`, and each of
    `top`, `mid` has a larger channel sum than at 23.0 without moon.
  - `mod.rs` tests `moonlight_brightens_only_full_moon_nights`: docked seed 3 step 900, `lit` = the same state with a
    cloned scene whose `events.moon = 1.0`. Hour 12: `fresh(..)` framebuffers equal. Hour 23: more than 30% of pixels
    differ on every screen and the mean brightness of `lit` is higher.
  - `a_moon_change_alone_rebuilds_the_light`: one renderer draws plain then `lit` at 23.0 (same segment and seed); its
    framebuffer equals a fresh renderer's draw of `lit`. (Fails while the cache is keyed on the hour only.)
- [ ] **Step 2: run red.**
- [ ] **Step 3: implement.** `Light` gets `pub moon: f32` (= moon × night, the moonlight in force). Split `at` into the
  keyframe lerp, then `if w > 0.0 { ...mix toward the MOON_* values as in Numbers... }`, then the ramp from the final
  top/mid/deep; `pub fn at(hour) -> Light { Light::at_moon(hour, 0.0) }`. Keep every expression on the `w == 0` path
  exactly as today (branch, don't multiply by zero); the guards that `at` is unchanged are the existing light tests, the
  snapshots and the state hashes. `backdrop.rs` shaft colour (built at line 123): mix the tinted
  `[255, 250, 225]` toward `[225, 235, 255]` by `light.moon`, only when `light.moon > 0`. Renderer (`mod.rs`): `hour:
  Option<f64>` becomes `key: Option<(u64, u64)>` (also where `prepare()` resets it) = `(hour.to_bits(), moon.to_bits())` with `moon =
  state.scene.events.moon`, and `Light::at_moon(hour, moon)`.
  `events.rs` tests: `without_events` and the bare scene in `advent_draws_only_near_the_tree_and_the_crab` keep the moon:
  `scene.events = Events { moon: scene.events.moon, ..Events::default() }` (Christmas Eve 2026 is a full moon; these
  tests isolate advent, not the light).
- [ ] **Step 4: run green**, whole suite, snapshots untouched.
- [ ] **Step 5: commit** `feat(render): moonlight on full-moon nights`.

### Task 4: Eggs

- [ ] **Step 1: the pure motion** in `moon.rs`:

```rust
pub struct Egg { pub x: f64, pub y: f64, pub colour: u32, pub alpha: f32 }

/// The eggs of episode `w` at segment step `step`; empty outside it. Pure in (episode, egg index, step):
/// each coral lets its eggs go in one puff, they rise with a slight wobble and fade under the surface and at the end.
pub fn eggs(w: &Window, scene_seed: u64, corals: &[Coral], terrain: &Terrain, surface: f64, step: u64) -> Vec<Egg> {
    if corals.is_empty() || !w.contains(step) { return Vec::new(); }
    let seed = mix(scene_seed ^ w.start_step, SPAWN_LANE);
    let t = (step - w.start_step) as f64 / STEP_HZ as f64;
    let end = (((w.end_step - step) as f64 / STEP_HZ as f64) / END_FADE).clamp(0.0, 1.0);
    let unit = |h: u64, k: u32| ((h >> k) & 0xFFFF) as f64 / 65535.0;
    (0..EGGS).filter_map(|i| {
        let (h, g) = (mix(seed, i as u64), mix(seed, (i + EGGS) as u64));
        let ci = (h >> 48) as usize % corals.len();
        let c = &corals[ci];
        let puff = unit(mix(seed, 1_000_000 + ci as u64), 0) * (RELEASE - PUFF);
        let age = t - puff - unit(h, 0) * PUFF;
        if age < 0.0 { return None; }
        let b = c.bounds();
        let x0 = c.x - b.left * 0.6 + unit(h, 16) * (b.left + b.right) * 0.6;
        let y = c.base_y - b.up * (0.5 + 0.4 * unit(h, 32)) - age * (RISE_SPEED.0 + (RISE_SPEED.1 - RISE_SPEED.0) * unit(g, 0));
        let x = x0 + WOBBLE * (age * 0.9 + unit(g, 16) * TAU).sin();
        if y <= surface || !(terrain.x_min..terrain.x_max).contains(&x) || terrain.solid(x, y) { return None; }
        let alpha = (((y - surface) / FADE).clamp(0.0, 1.0) * age.min(1.0) * end) as f32;
        (alpha > 0.0).then(|| Egg { x, y, colour: EGG_COLOURS[(g >> 40) as usize % 2], alpha })
    }).collect()
}
```

- [ ] **Step 2: failing tests.**
  - `moon.rs` `eggs_rise_from_corals_and_stay_in_water`: all `fixtures::scene_worlds()`, seeds 0..20, a hand-made
    `Window { start_step: 1000, end_step: 1000 + 5400 }` on each scene with corals: for steps 1000..6400 by 30, at most
    `EGGS` eggs, each `y > world.surface`, not `solid`, inside `x_min..x_max`, alpha in (0, 1]; at some step at
    least 40 eggs at the step with the most eggs (scenes with corals); none outside the window; an egg's y never increases between two steps 30 apart
    (match by index: add a `pub index: usize` field if needed).
  - `eggs_are_a_function_of_the_step`: two calls with the same arguments are equal (compare `(x, y)` bits).
  - `spawning.rs` (render): `nothing_without_spawns` (canvas equal with and without the call when `spawns` is empty);
    `eggs_show_near_corals_at_night`: docked, a scene with corals, `spawns = [Window { 0, 5400 }]` set by hand, step 3000
    (100 s in): at hour 22, on the screens that `e.sees` a coral, the cells that differ from the same state without spawns
    all lie in columns above some coral's x-range ± 10 mm, and over all screens at least 20 differ; `incremental_equals_full_while_spawning`: clock 2026-11-27T21:00 on a seed that spawns (search seeds 0..50
    with `Sim::with_clock`; assert one exists), 120 frames from the episode's start + 60 s, incremental vs full.
- [ ] **Step 3: run red.**
- [ ] **Step 4: implement** `pub(super) fn eggs(c: &mut Canvas, e: &Env, state: &State)`: for each spawn window, each egg
  with `e.sees(x, 2.0)` (call the pure one as `crate::calendar::moon::eggs`, same name): cell `(floor(f.u(x)), floor((y - f.oy) / f.ky))`, `c.blend(cell, hex(colour), alpha * 0.85)`;
  `surface = e.f.surface`. Self-lit (not through `Env::pl`). Call it in `mod.rs` after `plankton::draw`, before
  `fireworks::fireworks`.
- [ ] **Step 5: run green**, whole suite.
- [ ] **Step 6: commit** `feat(render): coral spawning eggs`.

### Task 5a: 11:11 geometry from the props

The pieces are in the static backdrop, so each detail is an overlay on the dynamic canvas, drawn only while a window in
`state.scene.events.elevens` contains `state.local_step`. All overlay cells come from the props modules, so they cannot
drift from the drawing.

- [ ] **Step 1: expose geometry** (no change to what the backdrop draws; snapshots prove it):
  - `props/mod.rs`: the submodules are private; expose what follows through `pub(in crate::render::pixel)` wrappers in
    `props/mod.rs` (as `glint_spots` does) or make those modules `pub(in crate::render::pixel)`.
    `pub(in crate::render::pixel) fn anchor(f, terrain, p: &Piece) -> (i32, i32)` (the `(ax, ay)` that
    `piece` and `glint_spots` compute today; both use it) and `pub(in crate::render::pixel) fn place(ax, ay, flip, (x, y))
    -> (i32, i32)` = `(if flip { ax - 1 - x } else { ax + x }, ay + y)`. Local cells everywhere below have the module's
    `off` already applied, as `chest::glint_spots` does.
  - `temple.rs`: `pub fn doorway() -> Vec<(i32, i32)>`: the open cells between the two columns, local x -43..=-24, rows
    -69..=-2 (above the sunk base, below the lintel).
  - `wreck.rs`: refactor `hull` so one per-cell function decides each colour, and add `pub fn portholes() -> [Vec<(i32,
    i32)>; 4]` (the wreck drawing takes no seed): the cells where the hull draws porthole glass (`d < 2.2`) and moss did
    not overwrite them. It walks the whole hull: call it only for a wreck that `e.sees`.
  - `chest.rs`: `pub fn lid(open: i32, put: &mut dyn FnMut(i32, i32, u32))`: the lid's local cells raised by `open` rows,
    with their colours; `draw` calls `lid(0, ..)` through the pen. For batch 2's lid as well.
  - `arch.rs`: refactor so `draw` and a new `pub fn moss(seed) -> Vec<(i32, i32)>` share the per-cell code; `moss` lists
    the cells drawn in a `MOSS` colour (faces and hanging strands).
  - Tests in `props/tests.rs` with its existing helpers: drawing the temple alone, no doorway cell is drawn and every
    doorway row has a temple cell within 3 columns left and right of x -43..-24 (the shafts end at -46 and start at -21);
    the wreck's porthole cells are drawn in the glass colour (lit) and at least 3 of the 4 portholes have cells; `lid(0, ..)` cells equal the lid
    cells of the drawing; arch `moss` cells are drawn in a moss colour and there are at least 30 of them per seed 0..20.
  - `glow.rs`: add `pub(super) fn glint_at(c, x, y)` (the plus that `glints` draws; `glints` uses it) for the chest crack.
- [ ] **Step 2: run green** (props tests, whole suite, snapshots untouched: the backdrop must not change by one pixel).
- [ ] **Step 3: commit** `refactor(props): expose set-piece geometry for overlays`.

### Task 5b: 11:11 overlays

- [ ] **Step 1: failing render tests** in `elevens.rs`:
  - `nothing_outside_the_minute`: docked, the scene with `elevens` empty vs with `[Window { 0, 1 }]` at step 900: equal.
  - `details_only_on_the_pieces`: docked seeds 0..30, hand-set `elevens = [Window { 0, SEGMENT_STEPS }]`, step 900, hour 23:
    every differing cell lies inside some piece's footprint columns ± 8 cells and rows `ay − footprint height / f.ky − 8 ..=
    ay + 2` (footprint is mm);
    for each piece kind, at least one seed where that piece is on a screen gives ≥ 3 differing cells near it.
  - `a_fish_hides_the_doorway`: a fish placed in the doorway is drawn over the glow (as `a_fish_passes_in_front_of_a_glowing_bauble`).
  - `incremental_equals_full_at_eleven_eleven`: clock 2026-06-15T11:10, from step 1790 (11:10:59.67) 60 frames, incremental
    vs full, on every screen.
- [ ] **Step 2: run red.**
- [ ] **Step 3: implement** `pub(super) fn details(c, e, state)` (early) and `pub(super) fn halos(c, e, state)` (late), for
  each piece with `e.sees(p.x, p.footprint().0 / 2.0 + 10.0)`. No row skip and no clamping: every cell through `place()`,
  the canvas clips (FACTS: never clamp a ground-anchored row).
  - **Temple**: each doorway cell `blend(0xffcf7a, a)`, `a` from 0.18 at the lintel row to 0.40 at the floor.
  - **Wreck**: porthole `p.seed % 4`, else the next ones in order, each tried once (none with cells: skip): its cells `put(0xffd66b)`; late, a
    `glow(centre, 5, 0xffc861, 0.5)`.
  - **Chest**: `lid(2, ..)` cells through `light.lit(hex(c), f.t(f.row_y(cy)), haze)` as the pen does; the closed lid's
    cells not covered by the raised lid `blend(0xffe9a0, 0.9)`; late, the chest glint plus (as `glow::glints`) at the
    middle crack cell (`glow::glint_at`), on for 12 of every 30 steps.
  - **Arch**: every 12 steps chunk `n`, 5 moss cells `moss[(mix(p.seed, n * 8 + j) % len as u64) as usize]`,
    `put(0xeaffc8)`; empty `moss` → skip.
  In `mod.rs`: `elevens::details` right after `creatures::far_fish`; `elevens::halos` after `events::advent_glows`.
- [ ] **Step 4: run green**, whole suite, snapshots untouched.
- [ ] **Step 5: commit** `feat(render): 11:11 details on the set pieces`.

### Task 6: Look, cost, docs, install

- [ ] **Renders** (controller looks itself; scratch dir outside the repo): `render-png --fixture docked|row3 --seed 1..3`
  with `--now 2026-11-24T23:00` vs `--now 2026-11-20T23:00` (moonlight vs a plain night: silver, a little brighter, still
  night), `--now 2026-11-27T21:00` at a seed and `--secs` inside an episode (find from the schedule) for eggs, and
  `--now 2026-06-15T11:11` / `T23:11` on seeds that have each piece kind (zoom into `screenN.png`). Eggs must read as
  spawning (a rising haze of dots over corals), not plankton; the details must be small and findable. Tune the render
  numbers in one place each.
- [ ] **Cost:** `record_moon_cost` in `tests/cost.rs` (pattern of `record_new_year_cost`): full-moon night
  (2026-11-24T22:00, hour 22, `STARTS`), spawning (clock 2026-11-27T21:00, hour 21, per seed the first segment `k` in 0..6
  that spawns, `start = k * SEGMENT_STEPS + w.start_step + 1800`), 11:11 (2026-06-15T11:10, start 1800, hour
  11.15), each vs no clock; numbers into FACTS.md and the progress file. Not a gate. Add a FACTS line: since this phase
  `record_advent_cost`'s "Dec 24 22:00" includes moonlight (2026-12-24 is a full moon), so it is not comparable with the
  phase 01 numbers.
- [ ] **Docs:** README "Calendar events": moon, spawning, 11:11, the `--now` examples, and "`--now` renders take the time as
  UTC for the moon". `00-index.md`: the deviations above, and fix its sentence that says `dates.toml` parsing moves to phase 03 (it is phase
  04). Progress file: phase 03 row and handover (where the renders are).
- [ ] **Gate:** Opus review of `git diff 17be7ec..HEAD`, this file and the spec sections, plus the renders; fix what is real.
- [ ] **Install:** `scripts/install.sh`, commit, push.
