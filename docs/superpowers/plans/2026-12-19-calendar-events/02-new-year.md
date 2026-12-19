# Phase 02 — New Year fireworks

Spec sections: 2 (schedule, per-step dates), 3.3 (fireworks), 4 (draw order), 6 (fireworks tests), 7 (stage 2). Read
`00-index.md` ground rules first. Phase 01 is done: `src/calendar/{clock,schedule}.rs`, `Scene::events`,
`render/pixel/events.rs`, `--now`.

Result: all of Jan 1 a firework every 3–6 min from a random vent; 00:00–00:05 Jan 1 every vent fires every ~1.5 s. A
rocket rises from the vent and bursts into 20–30 coloured sparks that spread, sink a little and fade (about 6 s).

## Files

| File | Responsibility |
|---|---|
| Create `src/calendar/fireworks.rs` | `Burst`, the pure spark motion (`Burst::head`, `Burst::sparks`), `fireworks()` schedule |
| Modify `src/calendar/schedule.rs` | `Events::bursts`, hashed; `schedule()` takes terrain, vents and the scene seed |
| Modify `src/calendar/mod.rs` | `pub mod fireworks;` + re-exports |
| Modify `src/sim/scene.rs` | pass the new arguments |
| Create `src/render/pixel/fireworks.rs` | draw rockets and sparks |
| Modify `src/render/pixel/mod.rs` | `mod fireworks;`, one draw call after plankton, before `glow::glows` |
| Modify `tests/cost.rs`, `README.md`, progress files | record cost, docs |

## Numbers (all in `src/calendar/fireworks.rs`)

```rust
// Must be unique; the lane test reads the rest of the line, so no comment after the value.
const FIREWORK_LANE: u64 = 0xF12E_0001;
/// Seconds: the rocket rises for RISE, then the sparks live for SPREAD.
pub const RISE: f64 = 1.2;
pub const SPREAD: f64 = 4.8;
/// Jan 1: seconds between rocket starts.
const GAP: (f64, f64) = (180.0, 360.0);
/// The midnight show: its length after 00:00, and each vent's period with jitter, seconds.
const SHOW_SECS: i64 = 300;
const SHOW_PERIOD: (f64, f64) = (1.2, 1.8);
/// Burst height as a share of the water column above the vent (surface or the screen's top, whichever is lower).
const HEIGHT: (f64, f64) = (0.4, 0.7);
/// Spark spread radius, mm; sparks sink by SINK * t^2 mm (t seconds since the burst).
const RADIUS: (f64, f64) = (18.0, 30.0);
const MIN_RADIUS: f64 = 12.0;
const SINK: f64 = 0.8;
/// Clear water kept between the spread sparks and the screen's top edge or the surface, mm.
const MARGIN: f64 = 4.0;
const PALETTE: [u32; 5] = [0xffd84a, 0xff6ab4, 0x5ae8ff, 0x7cff6a, 0xfff8f0]; // gold, pink, cyan, green, white
```

---

### Task 1: The schedule

- [ ] **Step 1: types and the pure motion** in `src/calendar/fireworks.rs`:

```rust
/// One firework. `start_step` is segment-local (0..SEGMENT_STEPS), like `Visit::start_step`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub start_step: u64,
    /// Vent x and the ground under it (the rocket's start), mm.
    pub x: f64,
    pub y0: f64,
    /// Where it bursts, mm (above `y0`), and how far the sparks spread.
    pub top: f64,
    pub radius: f64,
    /// Colours, spark count and directions.
    pub seed: u64,
}

pub struct Spark { pub x: f64, pub y: f64, pub colour: u32, pub alpha: f32 }

impl Burst {
    pub fn steps() -> u64 { ((RISE + SPREAD) * STEP_HZ as f64).round() as u64 }
    pub fn spark_count(&self) -> usize { 20 + (self.seed % 11) as usize }
    /// The rocket's head at `t` seconds after start (t < RISE): eases out as it climbs.
    pub fn head(&self, t: f64) -> Option<(f64, f64)> {
        (0.0..RISE).contains(&t).then(|| { let p = t / RISE; (self.x, self.y0 - (self.y0 - self.top) * (1.0 - (1.0 - p) * (1.0 - p))) })
    }
    /// The sparks at `t` seconds after the start; empty before the burst and after it fades.
    pub fn sparks(&self, t: f64) -> Vec<Spark> {
        let s = t - RISE;
        if !(0.0..SPREAD).contains(&s) { return Vec::new(); }
        let n = self.spark_count();
        let (a, b) = (PALETTE[(self.seed / 11 % 5) as usize], PALETTE[(self.seed / 55 % 5) as usize]);
        let alpha = if s < SPREAD / 2.0 { 1.0 } else { 1.0 - (s - SPREAD / 2.0) / (SPREAD / 2.0) } as f32;
        (0..n).map(|i| {
            let h = mix(self.seed, i as u64);
            let unit = |k: u32| ((h >> k) & 0xFFFF) as f64 / 65535.0;
            let ang = TAU * (i as f64 + 0.3 * (unit(0) - 0.5)) / n as f64;
            let r = self.radius * (0.7 + 0.3 * unit(16)) * (1.0 - (-2.5 * s).exp());
            Spark { x: self.x + ang.cos() * r, y: self.top + ang.sin() * r + SINK * s * s, colour: if i % 2 == 0 { a } else { b }, alpha }
        }).collect()
    }
}
```

  (`mix` from `crate::rng`, `TAU` from `std::f64::consts`, `STEP_HZ` from `crate::sim`.) Furthest any spark gets from
  `(x, top)`: `radius` sideways and up, `radius + SINK * SPREAD²` down.

- [ ] **Step 2: failing tests** (`src/calendar/fireworks.rs` tests module; worlds via `fixtures::by_name`, scenes via
  `crate::sim::new_scene`, clocks via `LocalClock::at(days_from_civil(..) * DAY + secs)`; call
  `fireworks(&clock, &world, &state.terrain, &state.scene.vents, state.scene_seed, segment)` on a real scene):
  - `jan_1_gets_rockets_every_three_to_six_minutes`: `docked`, seeds 0..20, Jan 1 2027 12:00, segment 0: at least 4
    bursts; consecutive starts 5400..=10800 steps apart; every `start_step + Burst::steps() <= SEGMENT_STEPS`; every
    `x` is one of the scene's vents.
  - `other_days_get_none`: Dec 31 12:00 and Jan 2 12:00 → empty; `LocalClock::none()` → empty.
  - `the_midnight_show_fires_every_vent`: clock Dec 31 2026 23:58:00 (segment 0 spans 23:58–00:28): for each vent,
    the bursts at that vent whose start lies in local 00:00:00–00:05:00 are 1.2–1.8 s apart (36..=54 steps) and cover
    the window (00:00 is step 3600, 00:05 step 12600: the first start at each vent is within 1.8 s after 00:00, the
    last at or after 00:05 − 1.8 s); none start before 00:00 (Dec 31); regular 3–6 min rockets resume after 00:05.
  - `every_spark_stays_in_open_water_on_its_screen`: all fixtures in `fixtures::scene_worlds()`, seeds 0..20, Jan 1
    12:00 and Dec 31 23:58: for every burst and `t` in 0..6 s by 0.1, the head and every spark are inside
    `terrain.x_min..terrain.x_max`, below `world.surface`, not `terrain.solid(x, y)`, and inside the visible rect of one
    non-mirror screen (the one the vent is shown on).
  - `no_vents_no_fireworks`: a scene with `vents` cleared gives no bursts.

- [ ] **Step 3: run red.**
- [ ] **Step 4: implement** `pub fn fireworks(clock, world, terrain, vents, scene_seed, segment) -> Vec<Burst>`:
  1. Local seconds of the segment's step 0: `l0 = clock.secs_at(segment * SEGMENT_STEPS)` (None → empty). If neither
     the date at `l0` nor at `l0 + 1800` is Jan 1, return empty (no RNG draws on other days).
  2. `spots`: for each vent `x`, `y0 = terrain.ground(x) - 1.0` (the rocket starts 1 mm above the sand: `solid(x, y)`
     is `y >= ground(x)`); the screen = the first non-mirror screen whose `visible` rect strictly contains `(x, y0)` (no
     tolerance). The "ceiling" is `max(world.surface, visible.y) + MARGIN`.
     **`fits(spot, top, radius)`**, the one geometry check used everywhere:
     - `y0 - top >= radius + SINK·SPREAD² + MARGIN`;
     - the rocket's column: every 1 mm from `y0` up to `top`, `(x, y)` is not solid and inside the screen's visible rect;
     - the sparks: 32 angles `k·TAU/32` at distance `radius + 1.0` round `(x, top)`, each at three sink levels (0, half
       and all of `SINK·SPREAD²` added to y): not solid, strictly inside the screen's visible rect, inside
       `terrain.x_min..terrain.x_max`, and below the ceiling.
     Each spot also gets a **safe burst**: the first fraction in 0.40, 0.45 … 0.70 whose `top = y0 - frac·(y0 - ceiling)`
     fits with `MIN_RADIUS`. A vent with no safe burst is dropped (no rockets from it); no spot left → no fireworks.
  3. `rng = Rng::new(mix(scene_seed, FIREWORK_LANE))`. A helper `burst(rng, spot, start)` always draws, in this order,
     `frac` in `HEIGHT`, `radius` in `RADIUS`, `seed = rng.next_u64()` (so the stream never depends on geometry);
     `top = (y0 - frac·(y0 - ceiling)).max(ceiling + radius)`; while `radius >= MIN_RADIUS` and not `fits`, shrink
     `radius` by 2 mm; if it still does not fit, use the spot's safe burst `(top, MIN_RADIUS)`. A burst is never dropped.
  4. **Regular:** `t = rng.range(0, GAP.1)` seconds; while `t·30 + Burst::steps() <= SEGMENT_STEPS`: if the local date at
     that step is Jan 1 and it is not inside the show window, push `burst(random spot)`; `t += rng.range(GAP)`.
  5. **Show:** if the segment overlaps local Jan 1 00:00:00–00:05:00: for each spot in order, `t` = the show start
     (in segment seconds, may be negative) `+ rng.range(0, SHOW_PERIOD.0)`; while `t < show end`: if `t >= 0` and
     `t·30 + steps <= SEGMENT_STEPS` push; `t += rng.range(SHOW_PERIOD)`.
  6. Sort by `start_step` (stable), return.

  `Events` gets `pub bursts: Vec<Burst>`; `hash_into` (only when not empty, as now) writes its length and each burst's
  fields (`f64::to_bits`), and only when there are bursts, so phase 01's advent hashes stay as they are. `schedule(clock, world, terrain, plants, vents, scene_seed, segment)`; `scene.rs` passes
  `&terrain, &scene.vents, scene_seed` (compute into a local first: `let events = calendar::schedule(...);
  scene.events = events;`). Update the 5 existing `schedule(...)` calls in `src/calendar/schedule.rs` tests: take
  `terrain`, `vents` and `scene_seed` from the same `new_scene` state they take `plants` from.
- [ ] **Step 5: run green**, whole `cargo test`; `state-hash` for docked seed 7 steps 3000 and 60000 unchanged
  (`7677951f336af9c9`, `59b9529036607118`). Add to `tests/cross_process.rs`: `--now 2027-01-01T00:02` equal in two
  processes and different from plain.
- [ ] **Step 6: commit** `feat(calendar): New Year fireworks schedule`.

### Task 2: Drawing

- [ ] **Step 1: failing tests** in `src/render/pixel/fireworks.rs` (the `canvas`/`differing` helpers in `events.rs`
  tests are private: make them `pub(super)` in that tests module and import them):
  - `nothing_without_bursts`: canvas equal with and without the call when `bursts` is empty.
  - `a_rocket_then_sparks`: a hand-made `Burst` on screen 1 of `docked`: at t = 0.6 s exactly the head cell and its
    trail differ from the plain canvas (≤ 4 cells, in the vent's column ± 1); at t = 2.0 s at least `spark_count` / 2
    cells differ and all lie within `radius + 2` cells of `top`; at t = 6.1 s nothing differs.
  - `incremental_equals_full_at_midnight`: clock 2027-01-01T00:02, 200 frames (long enough to reach the twinkle) incremental vs a full redraw of the last.
- [ ] **Step 2: run red.**
- [ ] **Step 3: implement** `pub(super) fn fireworks(c: &mut Canvas, e: &Env, state: &State)`: for each burst with
  `start_step <= state.local_step < start_step + Burst::steps()` (and `e.sees(b.x, b.radius + 4.0)`), `t = (local_step -
  start_step) / 30`:
  - **rocket**: head cell `0xfffbe0` blended at 1.0, trail 3 cells below it (rows +1, +2, +3) in `0xffd84a` at 0.6,
    0.35, 0.15, skipping any trail cell at or below `e.ground_row` of its column;
  - **flash** for the first 0.15 s after RISE: `c.glow(top cell, 4, white, 0.8)`;
  - **sparks**: each `Spark` → cell `(floor(f.u(x)), floor((y - f.oy) / f.ky))`, `c.blend(cell, hex(colour), alpha)`;
    after `t - RISE > 3.0` a spark skips frames where `mix(seed ^ i, local_step / 3) % 3 == 0` (twinkle).
  Self-lit: never through `Env::pl`. Call it in `mod.rs` right after `plankton::draw`, before `glow::glows`.
- [ ] **Step 4: run green**, whole suite, snapshots untouched.
- [ ] **Step 5: commit** `feat(render): New Year fireworks`.

### Task 3: Look, cost, docs, install

- [ ] **Renders** (controller looks itself): `render-png --fixture F --seed S --now 2027-01-01T00:02 --secs T` for docked
  and row3, seeds 1–3, `T` in 0.5, 1.5, 2.5, 4.0; and `--now 2027-01-01T12:00` at a step where a burst is mid-flight
  (find it from the schedule in a throwaway test or by trying `--secs`). Rockets must read as rockets, bursts as
  fireworks, not as plankton or fish. Tune `PALETTE`, `RADIUS`, spark count, alpha in one place.
- [ ] **Cost:** a sibling `record_new_year_cost` with start steps chosen from the schedule, not the fixed `STARTS`: the
  show (clock 2026-12-31T23:58, starts in steps 3600–12000, hour 0.0) and Jan 1 noon (a start step a second before a
  burst's `start_step`), each vs the same steps with no clock; numbers into FACTS.md and the progress file. Not a gate. The midnight show is expected to
  be expensive for five minutes a year.
- [ ] **Docs:** README "Calendar events": the fireworks line and `--now 2027-01-01T00:02`. Progress file: phase 02 row
  and handover. 00-index status.
- [ ] **Gate:** Opus review of the phase diff; fix what is real.
- [ ] **Install:** `scripts/install.sh`, commit, push.
