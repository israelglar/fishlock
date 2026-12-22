# Phase 04 — Fish: baby fish and the cleaner station

Spec sections: 2.7 (cleaner station), 2.8 (baby fish), 3.1 and 3.4 (rendering), 5 (cost), 7 (testing).

**Goal:** the last two residents. A tiny fish follows a parent of its species. A big fish now and then stops dead over a boulder where three
cleaner wrasse live, and they pick at it. These are the only residents with sim state.

**What exists:** phase 01 already picks and places both: `Residents::cleaner` (`Cleaner { boulder, stop, host, species, visits }`) and
`Residents::baby` (`BabyPlan { parent, species, count }`), hashed, tested, printed by `fishlock residents`, forced with `--resident cleaner` /
`--resident baby`. Nothing moves or draws yet. The model to copy for a steered fish is `src/sim/heart.rs` (`HeartRun`, `update`, `drive`).
Do not change `src/sim/residents/place.rs`: other draws there would change which residents every scene has.

## Decisions (they win over the spec; the closing step copies them to `00-index.md`)

- **A visit waits for its host.** The spec checks once, at the window's start, whether the host is in reach. Measured over 40 seeds on docked,
  that lets only 30 of 105 visits happen (row3 34, under-seam 37); waiting up to 120 s gives 102 of 105. So a visit starts at the first step in
  `[visit.start_step, visit.start_step + 120 s)` at which the host is in reach, once per visit. The window's `end_step` is no longer used.
- **The hold starts on arrival**, not at a fixed time, and lasts exactly 12 s. A host that has not arrived 10 s after it set off gives up.
  Everything after that (tail beat, darts, pecks, release) counts from the arrival step, so no "late host" case exists.
- **The run stays in `State::cleaning` after it is over**, until the next visit's run replaces it. It carries the visit's index: without that,
  the same visit would start again inside its 120 s. It also lets the wrasse swim home after the release.
- **Babies are one struct**, `State::babies: Option<Babies>` (parent, count, delay, trail), not a `Vec<Baby>` beside a trail.
- **Wrasse always draw right after the fish**, idle or not (spec: idle ones with the piece overlays). Plants hid the starfish there, and a wrasse
  must not change layer when it darts.
- **Cost gate:** the cleaner and the baby join `DRAWN`; the flounder, octopus and hermit stay out (open question to Israel from phase 03, see
  below). The spec's combined worst-seed cases (hermit + cleaner, baby + hermit) are left out for the same reason.

## Facts and traps

- `step::step` calls `heart::drive` with `local_step` **before** it is incremented and `heart::update` **after**. In this file "at step s" means
  the `State` whose `local_step` is s.
- `move_fish` must still draw the host's one `rng` number when it skips it, as for a heart fish; otherwise every fish's wander changes.
- Fish indices: always `get`, and check the plan's species. Test helpers replace `State::fish`. A mismatch means the resident does nothing.
- `HOLD_BEAT` in `render/pixel/fish.rs` is 1/3, so a hold of h seconds lags the tail by 4h frames at the 1x beat. All four host species beat at 1x
  (cruise under `FAST_MM_S`), so any whole number of seconds ends on the right frame. 12 s does; do not make it fractional.
- The host is a Parrot in all 40 docked seeds tried (longest first): 52 mm long, about 24 mm/s. On mobile it is a Tang or a Parrot.
- Docked, cleaner forced, first visit: host first in reach at about step 15200 (seed 1), 21119 (seed 2), 13018 (seed 3), from fish that no
  run had moved. The hold begins up to 8 s later. The station is on screen 1 in seeds 1, 2, 3 and 5, on screen 0 in 4 and 6.
- Picked without forcing, docked segment 0: baby in seeds 1 and 6 (Puffer) and 4 (Tang); cleaner in seeds 5 and 7.
- `tests/snapshots/pixel.txt` is seed 7, step 900. Docked seed 7 picks the cleaner, so **only task 3** changes snapshots. No snapshot scene
  has a baby.
- `Mode::Off` stays the old tank: both new `State` fields are `None` then and write nothing to the hash.

**Still open for Israel, not to be fixed here:** the old tank alone is over 8% in some scenes outside the gate (docked seed 10), so the three floor
walkers are not in the cost gate. Carry this into the handover.

### Task 1: What both do in the sim
```task
model: sonnet
review: yes
needs: none
files: src/sim/, src/cli.rs, src/render/pixel/mod.rs, src/render/pixel/fish.rs, src/render/pixel/residents/mod.rs, src/render/pixel/residents/baby.rs, src/render/pixel/residents/wrasse.rs
check: cargo test --lib -- residents every_field_of_the_state beat cli::
```
All the state, the steering, and the wiring the two drawing tasks plug into.

**`src/sim/residents/cleaner.rs`** (`pub mod`):
```rust
pub const HOLD_STEPS: u64 = 12 * STEP_HZ;
pub const DART_STEPS: u64 = STEP_HZ;          // the wrasse's way out and back
pub struct CleanRun { pub visit: usize, pub host: usize, pub start_step: u64, pub stop: V2, pub arrived: Option<u64> }
pub enum Phase { Approach, Hold(u64), Leaving(u64), Over }   // the numbers: steps since arrival / since release
impl CleanRun { pub fn phase(&self, step: u64) -> Phase; pub fn drives(&self, fish: usize, step: u64) -> bool }
```
`drives` is true for the host in `Approach` and `Hold`. `Leaving` lasts `DART_STEPS`. A run without an arrival is `Over` from
`start_step` + 10 s. New field `State::cleaning: Option<CleanRun>`.

- `update(&mut State)`, right after `heart::update`: starts a run, records the arrival, releases the host.
  - Start: visit k is waiting, no run has `visit == k`, the host passes the index and species check and is not in a heart run, its distance to `stop`
    is at most 0.7 x 2 x cruise x 8 s, `heart::clear_line` (make it `pub(super)`) is clear, and the longest possible run (10 s + 12 s + 1 s) ends by
    `timeline::LAST_STEP`.
  - Arrival: the first step at which the host is within 3 mm of `stop`.
  - Release or giving up: velocity = cruise, level, the way it faces.
- `drive(run, terrain, water, fish, local_step)`, right after `heart::drive`. Approach: the heart's ease-out aimed at 8 s, capped at 2 x cruise,
  with `step::confine` and `step::turn_to`, turning as the heart's fish do. Hold: velocity zero and position untouched from the
  arrival step to the release; it only finishes a half-done turn, so it never holds squashed.
- `move_fish` skips a fish the run drives, exactly as it skips heart fish.

**`src/sim/residents/baby.rs`** (`pub mod`):
```rust
pub struct Babies { pub parent: usize, pub species: Species, pub count: u8, pub delay: u64, pub trail: VecDeque<(V2, f64)> }
impl Babies { pub fn pose(&self, k: u8, terrain: &Terrain, step: u64) -> Option<(V2, f64)> }   // position, facing
```
- `delay = clamp(round(STEP_HZ x 1.3 x len / cruise), 30, 150)` with the parent's own `len` and `cruise`. Built in `new_scene_picked` from the plan,
  the trail filled with the parent's start position and facing, `count x delay + 1` entries.
- Pushed (and popped) once per step, after both drives. If the parent fails its check, `State::babies` becomes `None`.
- `pose(k)` is the trail `(k + 1) x delay` steps back, plus a slow vertical bob of at most 2 mm, pure in (k, step), dropped when the bobbed
  point is `solid`. `None` for `k >= count` and until that many real steps have passed.

**Hash:** both fields in `State::hash`, each with its own tag, `None` writing nothing (as `heart`); every field, the trail and its length included, in
`every_field_of_the_state_is_in_the_hash`.

**Render wiring** (so tasks 2 and 3 share no file):
- a hook `residents::after_fish(c, e, state)` in `compose`, right after `self.fish(...)` and before the crab, calling `baby::draw` then `wrasse::draw`, both with
  the signature `(c: &mut Canvas, e: &Env, state: &State)`;
- `residents/baby.rs` and `residents/wrasse.rs` as stubs that draw nothing;
- `fish::beat_time` slows the host's tail in `Phase::Hold` from the arrival step, by the same `HOLD_BEAT` rule as the heart.

**CLI:** `fishlock residents` cannot read the real stops from the plan any more. When the scene has a cleaner, `residents()` walks its own sim through the
segment and prints one more line, `cleaner stops 512.3-524.3 ...` (arrival to release, seconds). The existing `visits` line says these are the
times from which it waits.

**Tests must prove:**
- Runs on docked, row3 and mobile, several seeds: the host never enters rock or leaves its home; from arrival to release its position does not change
  at all and its velocity is zero; it holds facing fully left or right; it moves on afterwards; no visit runs twice.
- On docked at least 80% of visits over 10 seeds reach a hold. No run goes past `LAST_STEP`. A host swapped for another species starts no run.
- Baby: for 2 fixtures x 3 seeds x 6000 steps, `pose` equals the parent's recorded position `delay` steps earlier (the bob at most 2 mm, vertical only),
  the same facing, never in solid; the trail's length never changes.
- The tail beat is continuous at arrival and shows the same frame at release, for all four host species (extend the two heart beat tests' pattern).
- `residents_change_nothing_that_moves` now fails by design. Split it, do not weaken it: with every kind but the cleaner forced, everything but `babies`
  matches `Mode::Off` through the segment; with the cleaner, everything but `babies` matches until the first run starts, and `State::rng` matches all the way.
- `walking_across_a_segment_boundary_keeps_the_picks` passes unchanged.

Done also means `cargo test --release --test invariants --test motion --test snapshot --test cross_process` passes with no snapshot blessed: a fish that
stands still is new to the first two, and nothing is drawn yet.

### Task 2: The baby fish
```task
model: opus
review: no
needs: 1
files: src/render/pixel/fish.rs, src/render/pixel/residents/baby.rs
check: cargo test --lib -- residents::baby pixel::fish
```
Draw each baby at `Babies::pose` for k in `0..count`.

- **Sprite:** the parent species' own four frames, built small, not the finished sprite shrunk: let `fish::build` take a scale (about 0.45, at least 7 cells
  nose to tail) for body, tail, height and fin room, and cache the small atlas beside `atlas()`. The full-size sprites must stay bit-identical (snapshots
  and `--sheet` prove it).
- **What to watch at this size** (a baby Tang is about 14 x 7 cells, a Puffer about 9 x 6): the 0.62 edge shade can swallow the body, the Idol's streamer and
  the pectoral fin can turn to noise, and the 2 x 2 eye is large. A large eye suits a baby; a face that is all eye does not. Simplify until each of the five
  parent species (`PARENTS` in `place.rs`) reads as a young one of its kind.
- **Motion:** same turn squash and swim frames as the adults, through the same drawing code, with its own phase, so it does not beat in step with its parent
  or its sibling. It passes in front of the parent when the parent turns back; that is wanted.
- **Tests:** a baby draws only near its pose and only on screens that show it; nothing is drawn while `pose` is `None`; its cells are at least 7 long and
  smaller than the parent's for all five species; incremental equals full redraw over a stretch where the parent turns round
  (`incremental_equals_full_with` in `residents/tests.rs`, sims from `forced_sim`).
- **By eye:** noon and 23:00, docked seeds 1 (Puffer) and 4 (Tang) without forcing, plus forced seeds until you have seen all five species and a scene with
  two babies. Renders in `~/.cache/fishlock-renders/residents-04/baby/`.

### Task 3: The cleaner wrasse
```task
model: opus
review: no
needs: 1
files: src/render/pixel/residents/wrasse.rs, tests/snapshots/pixel.txt
check: cargo test --lib residents::wrasse && cargo test --test snapshot
```
Three cleaner wrasse at the station, a pure function of (plan, step, host's position and facing, `State::cleaning`).

- **Look:** about 6 x 2 cells each: light blue back, a black stripe from nose to tail, white belly. At 2 rows the stripe has to share; 3 rows are fine if that
  is what makes it a cleaner wrasse and not a dash. They must read as living fish against the rock, by day and at night.
- **Idle:** each loops on its own small figure-eight 4-8 mm above the boulder's crown (`props::top_run`), on the 10 Hz tick, facing the way it swims.
- **Visit:** on `Phase::Hold(n)` each darts over `DART_STEPS` to its own spot on the host (fractions of its length and height, mirrored by facing), noses into
  the body and pecks: a cell in and out every 0.3-0.5 s, not in step, moving to another spot now and then. On `Leaving(n)` they swim back over `DART_STEPS`.
  Position is continuous through every change of phase; the way back starts at the host's current position, which is already moving off. Darts run at 30 Hz.
- Spread the three over the host (gill, back, belly) so the picture reads at a glance: big fish still, small fish working on it.
- **Ghost trap:** `Env::sees` checks x only. Draw only on the screen whose canvas holds the boulder's ground row, as `ground_foot` in `residents/mod.rs` does.
- **Tests:** nothing on the other screens; idle wrasse stay near the crown; in a hold all three are within a few cells of the host's body; no jump larger than a
  dart step between consecutive steps through arrival, hold, release and return; incremental equals full redraw through all of it; nothing drawn and no panic
  when the host index is stale.
- **By eye:** `fishlock residents --fixture docked --seed 1 --resident cleaner` gives the stops. Render idle, dart, hold and return at noon and 23:00 on docked,
  and a hold on row3 and mobile. Renders in `~/.cache/fishlock-renders/residents-04/wrasse/`.
- **Snapshot:** docked changes at both hours (seed 7 has a station). Open the renders of that scene first (`--fixture docked --seed 7 --secs 30`), then bless.
  `wide-right` must not change, nor any docked screen without the station.

### Task 4: Cost, speed and agreement between savers
```task
model: sonnet
review: no
needs: 2, 3
files: tests/cost.rs, tests/budget.rs, tests/cross_process.rs
check: cargo test --release --test cost --test budget --test cross_process
```
- **`tests/cost.rs`:** add `Cleaner` and `Baby` to `DRAWN` (not the three floor walkers; say why in the comment). Cases at 12:00 and 23:00: the baby at step 3000;
  the cleaner from 1 s before its first arrival, found by advancing the forced sim until `state.cleaning` has an `arrived` step. Bound that search by the
  segment's end and move to the next seed if none comes. The seeds stay the first of 1..=10 that hold the kind.
- **Room left:** with residents off, docked seeds 1-3 around their first hold are at most 7.38% on an external (seed 3, 23:00, screen 1, the station's own) and
  8.23% on the laptop. The wrasse should add about 0.1 points. `damage_and_draw_time_stay_inside_the_cost_gates` also changes: its seed 5 picks a
  cleaner, seeds 1, 4 and 6 a baby.
- **If a gate fails:** no higher limit, no other seeds. The one allowed cut is the wrasse's idle motion at every second tick (0.2 s); that is a change in
  `wrasse.rs`, so report it with the numbers rather than editing around it here.
- **`tests/budget.rs`:** a segment with the cleaner and two babies forced fast-forwards in under 0.5 s on docked and row3, best of three, like the heart's test.
- **`tests/cross_process.rs`:** `state-hash --resident cleaner --resident baby` at a step inside a hold gives the same hash in two processes, and another one than
  with `--no-residents`. Find the step in the test, as the heart's test does.
- Run `record_resident_cost` once and put its lines for the two kinds in your report; the closing step writes them to FACTS.
