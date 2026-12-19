# Phase 01 — Residents core, starfish, seahorses, ghost light

Spec sections: 1 (modes, picking, windows), 2 (every resident's Needs and Plan; Look only for 2.3, 2.4, 2.9), 3.1 (draw
order), 3.3 (`boulder::top_run`, porthole cells), 3.4 (render rules), 4 (CLI), 5 (cost), 7 (tests), 8 (phase split).
Read `00-index.md` ground rules first. Phase 00 wrote the spec; no resident code exists yet.

Result: every scene picks 2 or 3 of the ten hidden residents from those it can hold (`Scene::residents`, hashed, a pure
function of the world and the scene seed, never the date), with every placement and every behaviour window of all ten
kinds planned. Three of them draw: a starfish that crosses a boulder's crown over the 30-minute segment, a seahorse
pair on a kelp stem, and at night a wreck porthole that glows pale green for 15-30 s and flickers once. The other seven
are planned but invisible until phases 02-04 (an installed tank shows 0-3 residents until then). `render-png` and
`state-hash` take `--resident NAME` (repeatable) and `--no-residents`; `fishlock residents` prints a scene's residents
and their windows. With `Mode::Off` the tank is byte-for-byte the tank of before this phase (state hashes and
framebuffer hashes below, checked by tests forever).

## Measured before writing this plan

- **Hashes of the tank before residents** (HEAD `39cba27`, `~/.cargo/bin/fishlock` = the installed phase-04 binary of
  the calendar plan). `fishlock state-hash --fixture F --seed 7 --step S`:

  | fixture | step 900 | step 30000 |
  |---|---|---|
  | docked | `30a13453905b3b58` | `be989dcbbacf6294` |
  | row3 | `d1eafc27e6ee9d29` | `1d6adf01b8105c52` |
  | mobile | `30962c581397b170` | `769bbe78f5a1baaf` |

  In-process `Framebuffer::hash()` of every screen, seed 7, step 900, built exactly as `tests/snapshot.rs` does (equal
  to `tests/snapshots/pixel.txt` at HEAD): docked 12:00 `85d24614fcb6724d dfff3e69eaebb11d aa0bf92ae9c7c00e`, docked
  23:00 `ad405d01a57cf0fd 33dbc52fe34d779d 554c5befe89fb90e`, wide-right 12:00 `b552706834e0420d ef8e54ce312d620f`.
  Task 2 puts them into `mode_off_is_the_old_tank`, task 5 into `no_residents_is_the_old_tank_in_another_process`.
- **This plan's code, applied task by task to a fresh copy of HEAD before handing it over** (`/tmp/fishlock-plan01/stage`,
  `build.py --check`): after every task `cargo build --all-targets` has no warning and the full `cargo test` is green.
  At the end: 488 lib tests (+1 ignored, about 33 s) and every integration test in debug, 489 lib tests in release; `cargo test --release` green including the new resident cost gate;
  `cargo clippy --all-targets` adds no warning in any touched file; `fishlock smoke --secs 10` 7.6% / 3.1% CPU, RSS flat.
- **Wreck hull** (a copy of `wreck.rs`'s `hull` walk; local cells, x already offset by `-CENTRE`, the anchor row is 2
  under the ground): the hole (`hole < 0.95`) is 234 cells, centroid (-4.7, -12.8), x -16..7, y -19..-7, which gives the
  sim's den point `WRECK_HOLE = (-7 mm, 16 mm above the ground)`. Porthole glass not covered by moss: 0: 4 cells at
  (-75.5, -15); 1: 7 cells at (-42.9, -20.7); **2: 14 cells, a whole disc x 23..26, y -26..-23, centroid (24.3, -24.5)**;
  3: 16 cells at (36.1, -25.7). The chest lid's bottom is 15-17 rows above the ground: `CHEST_DEN_UP = 24 mm`.
- **`GHOST_PORTHOLE = 2`**: whole glass, inside the hull's middle half (no kelp stands in front), about 31 cells from the
  hole's centroid so a radius-5 halo never touches the octopus's eyes. Confirmed on renders at 23:00
  (`render-png --fixture docked --seed 1 --secs 370 --hour 23 --resident ghost`): a pale disc with a soft halo; the other
  portholes stay as they were.
- **Eligibility, docked, 200 seeds, each kind forced alone** (% of scenes that can hold it): flounder 14.5 (with the
  tuning below; 1.5 with the spec's numbers), octopus 100, starfish 100, seahorses 100, lid 100, hermit 16.5, cleaner
  100, baby 100, ghost 68.5 (scenes with a wreck), ring 100. Other fixtures: row3 flounder 91 / hermit 80; wide-right
  flounder 67, starfish ok, ghost 74.5; `small`: no starfish, seahorses, cleaner, ghost, flounder or hermit;
  `lowres`/`mobile`: octopus 32.5/55, ghost 0/22.5.
- **Picked, docked, 200 seeds** (unforced, segment 0): flounder 11, octopus 58, starfish 51, seahorses 74, lid 55,
  hermit 9, cleaner 65, baby 68, ghost 36, ring 55; 118 scenes with 2 residents, 82 with 3. The picker test asks each kind
  to appear in at least 6 of 200 docked scenes.
- **Flounder tuning** (docked, scenes with a 2-spot chain, of 200): the spec's 36 mm spot / 4 mm variation / 50-150 mm
  spacing / roots 12 mm: 3; root rule for kelp only, 8 mm: 7; 36/50/150/var 8/vent 6: 9; 30/40/150/8: 38; 30/40/250/8: 46;
  **32/45/250/8 (chosen): 29 (14.5%)**; spots allowed in front of the temple or arch: 81 (rejected: the arch's opening is
  ~55 mm of stones, the temple has rubble).
- **Starfish**: a rule "no coral root near the crown" left 0% of boulders (corals grow on boulders). Drawn with the piece
  overlays (spec 3.1) it was hidden behind broad-leaves and kelp on 2 of 3 renders; keeping plants 40 mm off the crown
  left 2% of docked scenes. So it draws after the kelp (see Decisions).
- **Cost of picking**: a whole scene build in release, docked, with residents 2.50 ms, without 2.41 ms (mobile 0.33 /
  0.31). Picker test over all 13 fixtures x 200 seeds: 3.6 s in the test profile.
- **Cost of drawing** (`record_resident_cost`, release, docked, 10 s runs; forced kind vs `Mode::Off` on the same
  steps; mean % of the screen changed per frame): starfish (step 3000) noon screen 1 5.861 vs 5.858, others equal;
  seahorses (1 s before their first turn, spec 5) noon screen 1 5.696 vs 5.690, 23:00 screen 1 5.889 vs 5.884, others
  equal; ghost 23:00 screen 0 5.320 vs 5.319, screen 1 5.110 vs 5.111, screen 2 7.863 vs 7.864.
  The gate `drawn_residents_stay_inside_the_cost_gates`: worst externals 7.00% mean (limit 8; seahorses seed 1 at 23:00,
  the tank itself at those steps), laptop 8.34% (limit 14), worst frame 23.3% (fallback at 40), draw p99 at most
  0.91 ms (limit 4).
- **Defaults for seed 7** (the snapshot seed), `fishlock residents --fixture F --seed 7`: docked picks starfish, cleaner,
  ghost (ghost windows 433.1-460.5, 1043.3-1065.0, 1677.4-1705.9 s); wide-right octopus, hermit, ghost; row3 starfish,
  hermit, ghost; mobile starfish, lid, ring. So task 7 changes `pixel.txt`'s docked screen-0 lines (the starfish; seen
  on the render) and nothing else; the ghost is not in a window at step 900.
- **Seed 1 on docked** holds all three drawn kinds when forced: starfish boulder 3 from the left, seahorses plant 7 at
  0.53, ghost piece 1 with glows 357.3-384.5, 919.1-943.6, 1576.4-1604.3 s. The render tests use it.

## Decisions taken in this phase (also in `00-index.md` deviations, task 9)

- **`Picks { mode, force }`** carries `Mode` and the forced kinds; `Sim::with_residents(world, seed, step, clock, picks)`
  is the only constructor that takes it (every other constructor uses `Picks::default()`, the saver's). The scene builder
  is `new_scene_picked(..., picks)`; `new_scene_with` stays as a wrapper so no caller changes.
- **Picking** follows spec 1: `n` (2 or 3) is drawn first from `RESIDENT_LANE`; forced kinds are placed first in
  `ResidentKind` order; then each round lists every unplaced kind that can still be placed against the claims so far and
  takes one uniformly (one draw). Each kind places itself with its own lane, so its choices never depend on the order.
- **Windows** (`timeline::windows`): slots = ceil(span / (min gap + min length)) with span 1750 s (the spec says 1770;
  the segment is 1800 s minus the first 20 and the last 30), two draws per slot whether it fits or not, a window kept
  only if it ends by `LAST_STEP`.
- **`FloorPlan::screen_of`** (the stretch that holds a span, reserved or not) gives "on one screen's shown floor" for
  every kind; tests check it independently per 1 mm column centre (the terrain's `shown` is half-open at its right edge).
- **Flounder numbers** (measured above): spot 32 mm (body 31-33 mm), ground variation up to 8 mm, 20 mm of water, vents
  6 mm off, kelp and giant-kelp roots 8 mm from the spot's middle (broad-leaf and tufts may stand by), spots 45-250 mm
  apart on one screen, up to 64 first spots tried.
- **Starfish**: only "no other boulder overlaps it" (no coral rule); **drawn right after the kelp** (before the
  seahorses and the advent baubles), not with the piece overlays: boulders stand among the plants and a broad-leaf would
  hide it. Fish still pass in front. Sprite 7 x 5 (the backdrop's starfish are squashed the same way: arms 5 wide, 3.4
  high), not the spec's 7 x 7; it stays on the crown (the whole sprite inside `top_run` when the crown is 7+ cells wide).
- **Seahorses**: the stem point at 40-60% must have 9 mm of the screen above and below, and the root `SWAY + 9 mm` from
  the screen's sides; tree key as `calendar::schedule::tree` (largest screen, tallest, lowest index) after excluding the
  tree itself, which this phase makes `pub(crate)`. Each seahorse is rigid, hung from the stem at its tail row, so it
  sways with that point; the bob is one cell every 2.5 s on the 10 Hz tick, the two out of step.
- **Ghost light**: level 1/3, 2/3, 1 over 1.5 s (15 steps each), the same down over the last 1.5 s, one 3-step flicker
  starting 40-70% through (pure: `mix(start_step, FLICKER_KEY)`), so the level changes 8 times per window (spec: about
  7). Glass blended toward `0xc8ffe0` by the level; halo `glow(r 5, 0.45 x level)` at the glass centroid. Nothing when
  `light.night < 0.5` or during an 11:11 window. The porthole cache moves from `elevens` to `wreck::glass()` (shared).
- **Octopus**: den point constants measured from the hull (above), checked against `wreck::hole()` in phase 03. The crawl
  tries both ends of the den's piece and keeps the shortest route to a rock 40-180 mm beyond it; it fits the first gap
  between peeks (or before the first, or after the last) that is 10 s longer than itself, starting 5 s into it; legs:
  den, exit, past the piece's end, the rock's flank, a 10-30 s pause, back the same way; over 150 s means no crawl. Draw
  order inside the lane is fixed (den choice, peeks, crawl roll, pause). The den choice is drawn only when both a wreck
  and a chest are free (spec 1); with one free it is the den and the lane starts at the peeks. Every later draw happens
  whether used or not.
- **Hermit**: its walking zone keeps 16 mm off the spare shell; at most 300 legs (walk + pause pairs to the segment's
  end); `swap_after` is always drawn.
- **Cleaner**: hosts are loners of Parrot/Tang/Idol/Butterfly, longest first (then index); the first host that fits any
  free boulder wins and its boulder is drawn among the ones it fits. The stop box (body + 4 mm each side) must be open
  water inside the boulder's screen and inside the host's home.
- **Ring**: floor vents first, else the chest's vent; the vent's column needs 10 mm of the same stretch each side.
- **Test sizes**: picker over every fixture x 200 seeds (3.6 s); date independence 15 seeds x 13 fixtures x 3 clocks,
  picked and with every kind forced (the spec's 50 would take ~10 s); on vs off every 300 steps from 0 to
  `SEGMENT_STEPS + 300` (2 seeds), and a step-by-step walk across the segment boundary for `Mode::Off` and every kind
  forced. All resident tests together take about 4 s in debug.
- **Resident cost gate covers the drawn kinds only** (starfish, seahorses, ghost); phases 02-04 add theirs to
  `resident_cases`.

## Files

| File | Responsibility |
|---|---|
| Create `src/sim/residents/mod.rs` | `Mode`, `ResidentKind`, `Picks`, the ten plan types, `Residents` (+ hash), `pick` |
| Create `src/sim/residents/timeline.rs` | `FIRST_STEP`, `LAST_STEP`, `windows`, `Leg`, `leg_at` |
| Create `src/sim/residents/place.rs` | lanes, `Ctx`, `Claims`, `Placed`, every kind's placement, `den_point` |
| Create `src/sim/residents/tests.rs` | spec 7 sim tests |
| Modify `src/sim/mod.rs` | module, re-exports, `Sim::picks`, `Sim::with_residents` |
| Modify `src/sim/scene.rs` | `new_scene_picked`, the pick after `bottom::spawn` |
| Modify `src/sim/place.rs` | `Scene::residents`, hashed before `events` |
| Modify `src/sim/floor_plan.rs` | `FloorPlan::screen_of` |
| Modify `src/calendar/schedule.rs` | `tree` becomes `pub(crate)` |
| Modify `src/cli.rs`, `src/main.rs` | `opts`, `parse_picks`, `--resident`, `--no-residents`, `fishlock residents` |
| Create `src/render/pixel/residents/{mod,ghost,starfish,seahorses,tests}.rs` | hooks, the three looks, render tests |
| Modify `src/render/pixel/mod.rs` | `mod residents`, three hooks in `compose` |
| Modify `src/render/pixel/props/{wreck,boulder,mod,tests}.rs`, `elevens.rs` | `wreck::glass`, `boulder::{anchor, top_run}` |
| Modify `tests/{snapshot,cross_process,cost}.rs`, `tests/snapshots/pixel.txt` | Off tests, cost gate, recorder |
| Modify `README.md`, `00-index.md`, progress, `FACTS.md` | docs (task 9) |

## Numbers

```rust
// src/sim/residents/*.rs. Lanes must be unique; no comment after the value (the lane test reads the line).
const RESIDENT_LANE: u64 = 0xF15B_0007;
const FLOUNDER_LANE: u64 = 0xF15B_0008;   // .. RING_LANE 0xF15B_0011, in ResidentKind order
pub const FIRST_STEP: u64 = 20 * STEP_HZ;
pub const LAST_STEP: u64 = SEGMENT_STEPS - 30 * STEP_HZ;
const CLIFF_CLEAR: f64 = 45.0;            // >= terrain::WALL_MAX, asserted
const SPOT: f64 = 32.0; const SPOT_VAR: f64 = 8.0; const SPOT_UP: f64 = 20.0; const VENT_CLEAR: f64 = 6.0;
const ROOT_CLEAR: f64 = 8.0; const SPOT_NEAR: f64 = 45.0; const SPOT_FAR: f64 = 250.0; const SPOT_TRIES: usize = 64;
const HERMIT_W: f64 = 70.0; const HERMIT_VAR: f64 = 6.0; const HERMIT_UP: f64 = 15.0; const HERMIT_SPEED: f64 = 3.0;
const HERMIT_PAUSE: (f64, f64) = (5.0, 25.0); const SPARE_INSET: f64 = 8.0; const SPARE_ROOM: f64 = 16.0;
const SWAP_CHANCE: f64 = 0.6; const SWAP_SECS: f64 = 6.0; const MAX_LEGS: usize = 300;
const WRECK_HOLE: (f64, f64) = (-7.0, 16.0); const CHEST_DEN_UP: f64 = 24.0; const CRAWL_CHANCE: f64 = 0.5;
const CRAWL_SPEED: f64 = 6.0; const CRAWL_REACH: (f64, f64) = (40.0, 180.0); const CRAWL_EDGE: f64 = 20.0;
const CRAWL_PAUSE: (f64, f64) = (10.0, 30.0); const CRAWL_MAX_SECS: f64 = 150.0;
const CRAWL_ROOM_SECS: f64 = 10.0; const CRAWL_LEAD_SECS: f64 = 5.0;
const STAR_ROOM: f64 = 8.0; const AT: (f64, f64) = (0.4, 0.6); const SEAHORSE_HALF_H: f64 = 9.0;
const SEAHORSE_SIDE: f64 = SWAY + 9.0; const CLEAN_LIFT: f64 = 6.0; const CLEAN_PAD: f64 = 4.0; const RING_HALF: f64 = 10.0;
// src/render/pixel/residents/*.rs
pub const GHOST_PORTHOLE: usize = 2;      // whole glass disc, 14 cells
const GHOST: u32 = 0xc8ffe0; const HALO: (i32, f64) = (5, 0.45); const NIGHT_MIN: f32 = 0.5;
const FADE_STEPS: u64 = 45; const LEVELS: u64 = 3; const FLICKER: u64 = 3;
const POSE_SECS: u64 = 90;               // starfish
const BOB_TICKS: u64 = 25;               // seahorses: 2.5 s on the 10 Hz tick
```

Windows (gap s, length s): flounder moves (240-600, 3); octopus peeks (60-180, 40-90); seahorse turns (60-180, 4-8);
lid burps (300-720, 13); cleaner visits (360-720, 20); ghost glows (300-720, 15-30); bubble rings (180-480, 12).

---

### Task 0: Commit this plan

- [ ] `git add docs/superpowers/plans/2026-12-19-hidden-residents/01-core-still.md docs/superpowers/progress/2026-12-19-hidden-residents.md`
  and commit `docs: hidden residents phase 01 plan`. Task 9's gate diffs from this commit
  (`git log -1 --format=%H --grep '^docs: hidden residents phase 01 plan$'`).
- [ ] Before any code, confirm the "before" hashes on this machine: `cargo build --release` then
  `target/release/fishlock state-hash --fixture docked --seed 7 --step 900` must print `30a13453905b3b58` (and the
  other five in the table). If one differs, stop and report: the Off tests below would be wrong.


### Task 1: Resident types, behaviour windows and the hash

**Files:** create `src/sim/residents/{mod,timeline,tests}.rs`; modify `src/sim/mod.rs`, `src/sim/place.rs`.

Nothing is picked yet: `Scene::residents` is always empty, and an empty `Residents` writes nothing into the hash, so
every state hash stays as it is.

- [ ] **Step 1: timeline, with its tests.** Create `src/sim/residents/timeline.rs`:

```rust
//! When residents do their special thing: gap-separated behaviour windows, and walks made of legs. Pure functions of
//! an RNG stream and a step; nothing here reads the scene.
use super::super::{SEGMENT_STEPS, STEP_HZ};
use crate::calendar::Window;
use crate::geom::V2;
use crate::rng::Rng;

/// No behaviour starts in a segment's first 20 s, and every one is over 30 s before the scene changes (spec 1).
pub const FIRST_STEP: u64 = 20 * STEP_HZ;
pub const LAST_STEP: u64 = SEGMENT_STEPS - 30 * STEP_HZ;

/// Seconds to whole steps, rounded.
pub fn steps(secs: f64) -> u64 {
    (secs * STEP_HZ as f64).round().max(0.0) as u64
}

/// Windows of length uniform in `len_s` separated by gaps uniform in `gap_s` (seconds), the first gap measured from
/// `FIRST_STEP`; every window ends by `LAST_STEP`. Draws exactly two numbers per slot (gap, length) whether or not
/// the slot fits; there are ceil(span / (gap_s.0 + len_s.0)) slots, so the cap never ends the list early.
pub fn windows(rng: &mut Rng, gap_s: (f64, f64), len_s: (f64, f64)) -> Vec<Window> {
    let span = (LAST_STEP - FIRST_STEP) as f64 / STEP_HZ as f64;
    let least = (gap_s.0 + len_s.0).max(1.0);
    let slots = (span / least).ceil() as usize;
    let mut out = Vec::new();
    let mut at = FIRST_STEP;
    for _ in 0..slots {
        let gap = steps(rng.range(gap_s.0, gap_s.1));
        let len = steps(rng.range(len_s.0, len_s.1)).max(1);
        let start = at + gap;
        let end = start + len;
        if end <= LAST_STEP {
            out.push(Window { start_step: start, end_step: end });
        }
        at = end;
    }
    out
}

/// One straight move (or a pause, when `from == to`) from `start_step` to `end_step`, end exclusive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub start_step: u64,
    pub end_step: u64,
    pub from: V2,
    pub to: V2,
}

impl Leg {
    /// A walk from `from` to `to` at `speed` mm/s starting at `start_step` (at least one step long).
    pub fn walk(start_step: u64, from: V2, to: V2, speed: f64) -> Leg {
        let n = ((to - from).len() / speed * STEP_HZ as f64).ceil().max(1.0) as u64;
        Leg { start_step, end_step: start_step + n, from, to }
    }

    /// Standing at `at` for `n` steps.
    pub fn pause(start_step: u64, at: V2, n: u64) -> Leg {
        Leg { start_step, end_step: start_step + n.max(1), from: at, to: at }
    }

    /// This leg moved later by `by` steps.
    pub fn shifted(self, by: u64) -> Leg {
        Leg { start_step: self.start_step + by, end_step: self.end_step + by, ..self }
    }
}

/// Where a walk made of contiguous `legs` (ascending by start) is at `step`: None before the first leg, the last
/// leg's end after the last one. Binary search, so a long walk costs nothing per frame.
pub fn leg_at(legs: &[Leg], step: u64) -> Option<V2> {
    let i = legs.partition_point(|l| l.start_step <= step);
    let l = legs.get(i.checked_sub(1)?)?;
    let len = l.end_step.saturating_sub(l.start_step);
    let t = if len == 0 { 1.0 } else { ((step - l.start_step) as f64 / len as f64).min(1.0) };
    Some(l.from + (l.to - l.from) * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::mix;

    #[test]
    fn windows_lie_inside_the_segment_apart_and_draw_two_numbers_a_slot() {
        for seed in 0..200u64 {
            for (gap, len) in [((60.0, 180.0), (40.0, 90.0)), ((240.0, 600.0), (3.0, 3.0)), ((300.0, 720.0), (15.0, 30.0)), ((60.0, 180.0), (4.0, 8.0))] {
                let mut rng = Rng::new(mix(seed, 1));
                let ws = windows(&mut rng, gap, len);
                assert!(!ws.is_empty(), "seed {seed} {gap:?} {len:?}");
                let mut prev = FIRST_STEP;
                for w in &ws {
                    assert!(w.start_step >= prev + steps(gap.0) && w.end_step <= LAST_STEP, "seed {seed}: {w:?}");
                    let l = w.end_step - w.start_step;
                    assert!(l >= steps(len.0) && l <= steps(len.1), "seed {seed}: {w:?}");
                    prev = w.end_step;
                }
                // The stream after the windows is the same whatever was drawn: 2 numbers per slot.
                let slots = (((LAST_STEP - FIRST_STEP) as f64 / STEP_HZ as f64) / (gap.0 + len.0)).ceil() as usize;
                let mut check = Rng::new(mix(seed, 1));
                for _ in 0..2 * slots {
                    check.next_u64();
                }
                assert_eq!(rng.next_u64(), check.next_u64());
            }
        }
    }

    #[test]
    fn a_walk_is_continuous_and_holds_its_end() {
        let a = V2::new(10.0, 5.0);
        let b = V2::new(40.0, 5.0);
        let legs = [Leg::walk(100, a, b, 3.0), Leg::pause(400, b, 30), Leg::walk(430, b, a, 3.0)];
        assert_eq!(legs[0].end_step, 400);
        assert_eq!(leg_at(&legs, 99), None);
        assert_eq!(leg_at(&legs, 100), Some(a));
        assert_eq!(leg_at(&legs, 400), Some(b));
        assert_eq!(leg_at(&legs, 10_000), Some(a));
        let mut prev = a;
        for s in 100..800 {
            let p = leg_at(&legs, s).unwrap();
            assert!((p - prev).len() <= 0.1 + 1e-9, "step {s}");
            prev = p;
        }
    }
}
```
- [ ] **Step 2: the types and the hash.** Create `src/sim/residents/mod.rs`:

```rust
//! Hidden residents (spec `2026-12-19-hidden-residents-design.md`): two or three small creatures per scene, picked
//! once per segment from what the scene can hold, each doing its special thing only now and then. A pure function of
//! the scene and its seed: never the date (it runs before the calendar), never `State::rng` (fish wander and bubbles
//! stay as they are). `Mode::Off` gives nothing and hashes nothing: the old tank.
mod timeline;

pub use timeline::{leg_at, windows, Leg, FIRST_STEP, LAST_STEP};

use super::{fnv, Species};
use crate::calendar::Window;
use crate::geom::V2;

/// On: the saver and every ordinary constructor. Off: no residents at all (tests, cost comparisons, `--no-residents`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    On,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResidentKind {
    Flounder,
    Octopus,
    Starfish,
    Seahorses,
    Lid,
    Hermit,
    Cleaner,
    Baby,
    Ghost,
    Ring,
}

impl ResidentKind {
    pub const ALL: [ResidentKind; 10] = [
        ResidentKind::Flounder,
        ResidentKind::Octopus,
        ResidentKind::Starfish,
        ResidentKind::Seahorses,
        ResidentKind::Lid,
        ResidentKind::Hermit,
        ResidentKind::Cleaner,
        ResidentKind::Baby,
        ResidentKind::Ghost,
        ResidentKind::Ring,
    ];

    /// The CLI name.
    pub fn name(self) -> &'static str {
        match self {
            ResidentKind::Flounder => "flounder",
            ResidentKind::Octopus => "octopus",
            ResidentKind::Starfish => "starfish",
            ResidentKind::Seahorses => "seahorses",
            ResidentKind::Lid => "lid",
            ResidentKind::Hermit => "hermit",
            ResidentKind::Cleaner => "cleaner",
            ResidentKind::Baby => "baby",
            ResidentKind::Ghost => "ghost",
            ResidentKind::Ring => "ring",
        }
    }

    pub fn parse(s: &str) -> Option<ResidentKind> {
        ResidentKind::ALL.into_iter().find(|k| k.name() == s)
    }
}

/// How a scene picks its residents. The default (on, nothing forced) is the saver's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picks {
    pub mode: Mode,
    /// Kinds placed first, in `ResidentKind` order, when the scene can hold them (`--resident`).
    pub force: Vec<ResidentKind>,
}

/// Flounder (spec 2.1): spot centres (mm) on one screen's floor, and its moves between them. Starts on spot 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Flounder {
    pub spots: Vec<f64>,
    pub moves: Vec<Move>,
}

/// A 3 s lift-off from spot `from` to spot `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub start_step: u64,
    pub from: u8,
    pub to: u8,
}

/// Where the octopus lives: the wreck's hole or the chest's lid crack (index into `Scene::pieces`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Den {
    Wreck(usize),
    Chest(usize),
}

/// Octopus (spec 2.2): when it peeks out, and at most one crawl to a rock and back.
#[derive(Clone, Debug, PartialEq)]
pub struct Octopus {
    pub den: Den,
    pub peeks: Vec<Window>,
    pub crawl: Option<Crawl>,
}

/// Den, down to `exit` on the ground, along the ground to the rock's flank at `target_x`, a pause, and back.
#[derive(Clone, Debug, PartialEq)]
pub struct Crawl {
    pub exit: V2,
    pub target_x: f64,
    pub legs: Vec<Leg>,
}

/// Starfish (spec 2.3): crosses the crown of `boulder` (index into `Scene::boulders`) once a segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Starfish {
    pub boulder: usize,
    pub from_left: bool,
}

impl Starfish {
    /// How far across the crown it is at segment step `step`: 0 at the end it starts from, 1 at the other.
    pub fn progress(step: u64) -> f64 {
        (step as f64 / (super::SEGMENT_STEPS - 1) as f64).clamp(0.0, 1.0)
    }
}

/// Seahorse pair (spec 2.4) on kelp `plant` (index into `State::plants`) at `at` of its height.
#[derive(Clone, Debug, PartialEq)]
pub struct Seahorses {
    pub plant: usize,
    pub at: f64,
    pub turns: Vec<Window>,
}

/// Chest lid (spec 2.5): `piece` indexes `Scene::pieces`.
#[derive(Clone, Debug, PartialEq)]
pub struct Lid {
    pub piece: usize,
    pub burps: Vec<Window>,
}

/// Hermit crab (spec 2.6): walks inside [x0, x1] by `legs` (they cover the whole segment); the spare shell lies at
/// `spare_x`; `swap` is the step it starts its 6 s shell swap there, if it swaps this segment.
#[derive(Clone, Debug, PartialEq)]
pub struct Hermit {
    pub x0: f64,
    pub x1: f64,
    pub legs: Vec<Leg>,
    pub spare_x: f64,
    pub swap: Option<u64>,
}

/// Cleaner station (spec 2.7): the host (index into `State::fish`, of `species`) stops at `stop` over `boulder`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cleaner {
    pub boulder: usize,
    pub stop: V2,
    pub host: usize,
    pub species: Species,
    pub visits: Vec<Window>,
}

/// Baby fish (spec 2.8): `count` babies follow `parent` (index into `State::fish`, of `species`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BabyPlan {
    pub parent: usize,
    pub species: Species,
    pub count: u8,
}

/// Ghost light (spec 2.9) in the wreck `piece`'s `GHOST_PORTHOLE`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
    pub piece: usize,
    pub glows: Vec<Window>,
}

/// Bubble ring (spec 2.10) from vent `vent` (index into `Scene::vents`).
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    pub vent: usize,
    pub rings: Vec<Window>,
}

/// The residents of one scene: at most one of each kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residents {
    pub flounder: Option<Flounder>,
    pub octopus: Option<Octopus>,
    pub starfish: Option<Starfish>,
    pub seahorses: Option<Seahorses>,
    pub lid: Option<Lid>,
    pub hermit: Option<Hermit>,
    pub cleaner: Option<Cleaner>,
    pub baby: Option<BabyPlan>,
    pub ghost: Option<Ghost>,
    pub ring: Option<Ring>,
}

impl Residents {
    pub fn has(&self, k: ResidentKind) -> bool {
        match k {
            ResidentKind::Flounder => self.flounder.is_some(),
            ResidentKind::Octopus => self.octopus.is_some(),
            ResidentKind::Starfish => self.starfish.is_some(),
            ResidentKind::Seahorses => self.seahorses.is_some(),
            ResidentKind::Lid => self.lid.is_some(),
            ResidentKind::Hermit => self.hermit.is_some(),
            ResidentKind::Cleaner => self.cleaner.is_some(),
            ResidentKind::Baby => self.baby.is_some(),
            ResidentKind::Ghost => self.ghost.is_some(),
            ResidentKind::Ring => self.ring.is_some(),
        }
    }

    /// The kinds present, in `ResidentKind` order.
    pub fn kinds(&self) -> Vec<ResidentKind> {
        ResidentKind::ALL.into_iter().filter(|&k| self.has(k)).collect()
    }

    /// Folds every field into a `State::hash`. Like `Events`, nothing at all when empty, so `Mode::Off` hashes as the
    /// old tank; each present kind writes a tag of its own, then its fields.
    pub fn hash_into(&self, h: &mut u64) {
        let f = |h: &mut u64, v: f64| fnv(h, v.to_bits());
        if let Some(r) = &self.flounder {
            fnv(h, 0x5245_0001);
            fnv(h, r.spots.len() as u64);
            for &s in &r.spots {
                f(h, s);
            }
            fnv(h, r.moves.len() as u64);
            for m in &r.moves {
                fnv(h, m.start_step);
                fnv(h, u64::from(m.from));
                fnv(h, u64::from(m.to));
            }
        }
        if let Some(r) = &self.octopus {
            fnv(h, 0x5245_0002);
            let (tag, i) = match r.den {
                Den::Wreck(i) => (1, i),
                Den::Chest(i) => (2, i),
            };
            fnv(h, tag);
            fnv(h, i as u64);
            hash_windows(h, &r.peeks);
            match &r.crawl {
                Some(c) => {
                    fnv(h, 1);
                    f(h, c.exit.x);
                    f(h, c.exit.y);
                    f(h, c.target_x);
                    hash_legs(h, &c.legs);
                }
                None => fnv(h, 0),
            }
        }
        if let Some(r) = &self.starfish {
            fnv(h, 0x5245_0003);
            fnv(h, r.boulder as u64);
            fnv(h, u64::from(r.from_left));
        }
        if let Some(r) = &self.seahorses {
            fnv(h, 0x5245_0004);
            fnv(h, r.plant as u64);
            f(h, r.at);
            hash_windows(h, &r.turns);
        }
        if let Some(r) = &self.lid {
            fnv(h, 0x5245_0005);
            fnv(h, r.piece as u64);
            hash_windows(h, &r.burps);
        }
        if let Some(r) = &self.hermit {
            fnv(h, 0x5245_0006);
            for v in [r.x0, r.x1, r.spare_x] {
                f(h, v);
            }
            hash_legs(h, &r.legs);
            fnv(h, r.swap.unwrap_or(u64::MAX));
        }
        if let Some(r) = &self.cleaner {
            fnv(h, 0x5245_0007);
            fnv(h, r.boulder as u64);
            f(h, r.stop.x);
            f(h, r.stop.y);
            fnv(h, r.host as u64);
            fnv(h, r.species as u64);
            hash_windows(h, &r.visits);
        }
        if let Some(r) = &self.baby {
            fnv(h, 0x5245_0008);
            fnv(h, r.parent as u64);
            fnv(h, r.species as u64);
            fnv(h, u64::from(r.count));
        }
        if let Some(r) = &self.ghost {
            fnv(h, 0x5245_0009);
            fnv(h, r.piece as u64);
            hash_windows(h, &r.glows);
        }
        if let Some(r) = &self.ring {
            fnv(h, 0x5245_000A);
            fnv(h, r.vent as u64);
            hash_windows(h, &r.rings);
        }
    }
}

fn hash_windows(h: &mut u64, ws: &[Window]) {
    fnv(h, ws.len() as u64);
    for w in ws {
        fnv(h, w.start_step);
        fnv(h, w.end_step);
    }
}

fn hash_legs(h: &mut u64, legs: &[Leg]) {
    fnv(h, legs.len() as u64);
    for l in legs {
        fnv(h, l.start_step);
        fnv(h, l.end_step);
        for v in [l.from.x, l.from.y, l.to.x, l.to.y] {
            fnv(h, v.to_bits());
        }
    }
}

#[cfg(test)]
mod tests;
```
- [ ] **Step 3: the hash test.** Create `src/sim/residents/tests.rs` (it grows in tasks 2-4):

```rust
//! Picker, placement, timeline and hash tests (spec 7).
use super::*;
use crate::sim::testkit::world_of;

/// A full set of residents with made-up values, every vector non-empty.
fn full() -> Residents {
    let w = |a: u64| Window { start_step: a, end_step: a + 30 };
    let leg = Leg { start_step: 5, end_step: 9, from: V2::new(1.0, 2.0), to: V2::new(3.0, 4.0) };
    Residents {
        flounder: Some(Flounder { spots: vec![10.0, 80.0], moves: vec![Move { start_step: 700, from: 0, to: 1 }] }),
        octopus: Some(Octopus { den: Den::Wreck(0), peeks: vec![w(800)], crawl: Some(Crawl { exit: V2::new(5.0, 6.0), target_x: 7.0, legs: vec![leg] }) }),
        starfish: Some(Starfish { boulder: 1, from_left: true }),
        seahorses: Some(Seahorses { plant: 2, at: 0.5, turns: vec![w(900)] }),
        lid: Some(Lid { piece: 1, burps: vec![w(1000)] }),
        hermit: Some(Hermit { x0: 100.0, x1: 170.0, legs: vec![leg], spare_x: 108.0, swap: Some(20) }),
        cleaner: Some(Cleaner { boulder: 3, stop: V2::new(8.0, 9.0), host: 4, species: Species::Tang, visits: vec![w(1100)] }),
        baby: Some(BabyPlan { parent: 5, species: Species::Idol, count: 1 }),
        ghost: Some(Ghost { piece: 0, glows: vec![w(1200)] }),
        ring: Some(Ring { vent: 1, rings: vec![w(1300)] }),
    }
}

fn hash_of(r: &Residents) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325;
    r.hash_into(&mut h);
    h
}

/// Spec 7 "Hash": an empty plan writes nothing, and every field of every resident is in the hash.
#[test]
fn the_hash_covers_every_resident_field() {
    let mut h = 7u64;
    Residents::default().hash_into(&mut h);
    assert_eq!(h, 7, "an empty plan must not touch the hash");
    let base = full();
    let h0 = hash_of(&base);
    type Edit = (&'static str, fn(&mut Residents));
    let edits: Vec<Edit> = vec![
        ("flounder", |r| r.flounder = None),
        ("flounder.spots", |r| r.flounder.as_mut().unwrap().spots[0] += 1.0),
        ("flounder.spots.len", |r| r.flounder.as_mut().unwrap().spots.push(1.0)),
        ("flounder.move.start", |r| r.flounder.as_mut().unwrap().moves[0].start_step += 1),
        ("flounder.move.from", |r| r.flounder.as_mut().unwrap().moves[0].from = 2),
        ("flounder.move.to", |r| r.flounder.as_mut().unwrap().moves[0].to = 2),
        ("flounder.moves.len", |r| r.flounder.as_mut().unwrap().moves.clear()),
        ("octopus", |r| r.octopus = None),
        ("octopus.den kind", |r| r.octopus.as_mut().unwrap().den = Den::Chest(0)),
        ("octopus.den index", |r| r.octopus.as_mut().unwrap().den = Den::Wreck(1)),
        ("octopus.peeks", |r| r.octopus.as_mut().unwrap().peeks[0].end_step += 1),
        ("octopus.peeks.len", |r| r.octopus.as_mut().unwrap().peeks.clear()),
        ("octopus.crawl", |r| r.octopus.as_mut().unwrap().crawl = None),
        ("octopus.crawl.exit.x", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().exit.x += 1.0),
        ("octopus.crawl.exit.y", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().exit.y += 1.0),
        ("octopus.crawl.target_x", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().target_x += 1.0),
        ("octopus.crawl.leg.start", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].start_step += 1),
        ("octopus.crawl.leg.end", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].end_step += 1),
        ("octopus.crawl.leg.from", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].from.x += 1.0),
        ("octopus.crawl.leg.from.y", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].from.y += 1.0),
        ("octopus.crawl.leg.to", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].to.x += 1.0),
        ("octopus.crawl.leg.to.y", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].to.y += 1.0),
        ("octopus.crawl.legs.len", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs.clear()),
        ("starfish", |r| r.starfish = None),
        ("starfish.boulder", |r| r.starfish.as_mut().unwrap().boulder += 1),
        ("starfish.from_left", |r| r.starfish.as_mut().unwrap().from_left = false),
        ("seahorses", |r| r.seahorses = None),
        ("seahorses.plant", |r| r.seahorses.as_mut().unwrap().plant += 1),
        ("seahorses.at", |r| r.seahorses.as_mut().unwrap().at += 0.01),
        ("seahorses.turns", |r| r.seahorses.as_mut().unwrap().turns[0].start_step += 1),
        ("seahorses.turns.len", |r| r.seahorses.as_mut().unwrap().turns.clear()),
        ("lid", |r| r.lid = None),
        ("lid.piece", |r| r.lid.as_mut().unwrap().piece += 1),
        ("lid.burps", |r| r.lid.as_mut().unwrap().burps[0].start_step += 1),
        ("hermit", |r| r.hermit = None),
        ("hermit.x0", |r| r.hermit.as_mut().unwrap().x0 += 1.0),
        ("hermit.x1", |r| r.hermit.as_mut().unwrap().x1 += 1.0),
        ("hermit.spare_x", |r| r.hermit.as_mut().unwrap().spare_x += 1.0),
        ("hermit.swap", |r| r.hermit.as_mut().unwrap().swap = None),
        ("hermit.swap step", |r| r.hermit.as_mut().unwrap().swap = Some(21)),
        ("hermit.legs", |r| r.hermit.as_mut().unwrap().legs[0].to.x += 1.0),
        ("hermit.legs.len", |r| r.hermit.as_mut().unwrap().legs.clear()),
        ("cleaner", |r| r.cleaner = None),
        ("cleaner.boulder", |r| r.cleaner.as_mut().unwrap().boulder += 1),
        ("cleaner.stop.x", |r| r.cleaner.as_mut().unwrap().stop.x += 1.0),
        ("cleaner.stop.y", |r| r.cleaner.as_mut().unwrap().stop.y += 1.0),
        ("cleaner.host", |r| r.cleaner.as_mut().unwrap().host += 1),
        ("cleaner.species", |r| r.cleaner.as_mut().unwrap().species = Species::Parrot),
        ("cleaner.visits", |r| r.cleaner.as_mut().unwrap().visits[0].start_step += 1),
        ("baby", |r| r.baby = None),
        ("baby.parent", |r| r.baby.as_mut().unwrap().parent += 1),
        ("baby.species", |r| r.baby.as_mut().unwrap().species = Species::Tang),
        ("baby.count", |r| r.baby.as_mut().unwrap().count = 2),
        ("ghost", |r| r.ghost = None),
        ("ghost.piece", |r| r.ghost.as_mut().unwrap().piece += 1),
        ("ghost.glows", |r| r.ghost.as_mut().unwrap().glows[0].end_step += 1),
        ("ring", |r| r.ring = None),
        ("ring.vent", |r| r.ring.as_mut().unwrap().vent += 1),
        ("ring.rings", |r| r.ring.as_mut().unwrap().rings[0].start_step += 1),
    ];
    for (what, edit) in edits {
        let mut r = base.clone();
        edit(&mut r);
        assert_ne!(hash_of(&r), h0, "hash ignores {what}");
    }
    // And through the scene into the state.
    let world = world_of("docked");
    let a = crate::sim::new_scene(&world, 1, 0);
    let mut b = a.clone();
    let mut sc = (*b.scene).clone();
    sc.residents.starfish = Some(Starfish { boulder: 99, from_left: false });
    b.scene = std::sync::Arc::new(sc);
    assert_ne!(a.hash(), b.hash());
}
```
- [ ] **Step 4: wire it into the scene.** In `src/sim/mod.rs` add the module after `mod reef;`:
```rust
pub mod residents;
```
and the re-export after `pub use reef::...`:
```rust
pub use residents::{Mode, Picks, ResidentKind, Residents};
```
In `src/sim/place.rs`, add the field to `Scene` before `events`:
Replace:

```rust
    pub visits: Vec<Visit>,
    /// Calendar events of this segment; empty on ordinary days.
```

with:

```rust
    pub visits: Vec<Visit>,
    /// The hidden residents of this segment (empty with `Mode::Off`).
    pub residents: super::residents::Residents,
    /// Calendar events of this segment; empty on ordinary days.
```
and hash it in `Scene::hash_into`, before the events:
Replace:

```rust
        self.events.hash_into(h);
    }
}
```

with:

```rust
        self.residents.hash_into(h);
        self.events.hash_into(h);
    }
}
```

- [ ] **Step 5: run.** `cargo test residents` (the two timeline tests and the hash test). Then the full `cargo test`: green, `tests/snapshots/pixel.txt`
  untouched, `state-hash --fixture docked --seed 7 --step 900` still `30a13453905b3b58`.
- [ ] **Step 6: commit** `feat(sim): hidden resident types, behaviour windows and hash`.


### Task 2: The picker, the residents on pieces, boulders, kelp and vents, and `Mode::Off`

**Files:** create `src/sim/residents/place.rs`; modify `src/sim/residents/{mod,tests}.rs`, `src/sim/mod.rs`,
`src/sim/scene.rs`, `src/sim/floor_plan.rs`, `src/calendar/schedule.rs`, `tests/snapshot.rs`.

This task places starfish, seahorses, lid, ghost and ring; the five other kinds answer "cannot hold" until tasks 3 and
4. Every scene now picks residents, so every state hash changes (on purpose); `Mode::Off` keeps the old ones, which
`mode_off_is_the_old_tank` checks with the framebuffer hashes measured above. Nothing is drawn yet, so `pixel.txt` stays.

- [ ] **Step 1: failing tests.** In `src/sim/residents/tests.rs`, replace the `use` lines:
Replace:

```rust
//! Picker, placement, timeline and hash tests (spec 7).
use super::*;
use crate::sim::testkit::world_of;
```

with:

```rust
//! Picker, placement, timeline and hash tests (spec 7).
use super::place::{self, Ctx};
use super::*;
use crate::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
use crate::fixtures;
use crate::sim::testkit::world_of;
use crate::sim::{new_scene_picked, PieceKind, PlantKind, State, SEGMENT_STEPS, STEP_HZ};
```
and append:
```rust
fn scene(world: &World, seed: u64, picks: &Picks) -> State {
    new_scene_picked(world, seed, 0, None, &LocalClock::none(), picks)
}

fn forced(kinds: &[ResidentKind]) -> Picks {
    Picks { mode: Mode::On, force: kinds.to_vec() }
}

/// The screen that owns and shows every 1 mm column of [x0, x1] (column centres), from the world's and terrain's
/// public API, not from the floor plan the placement uses.
fn one_screen(w: &World, t: &Terrain, x0: f64, x1: f64) -> Option<usize> {
    let owner = |x: f64| {
        w.screens
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.mirror)
            .find(|(_, s)| s.visible.contains_x(x) && (w.floor(x) - (s.visible.bottom() - crate::world::GROUND_MM)).abs() < 1e-6 && t.shown(x))
            .map(|(i, _)| i)
    };
    if x1 - x0 < 1.0 {
        return owner((x0 + x1) / 2.0);
    }
    let first = owner(x0 + 0.5)?;
    let mut x = x0 + 0.5;
    while x < x1 {
        if owner(x) != Some(first) {
            return None;
        }
        x += 1.0;
    }
    Some(first)
}

/// Every x-range a placed resident lives on, with the kind (for messages).
fn ranges(s: &State) -> Vec<(ResidentKind, f64, f64)> {
    let (r, sc) = (&s.scene.residents, &s.scene);
    let mut v = Vec::new();
    if let Some(st) = &r.starfish {
        let b = sc.boulders[st.boulder];
        v.push((ResidentKind::Starfish, b.x - b.rx, b.x + b.rx));
    }
    if let Some(h) = &r.seahorses {
        let p = &s.plants[h.plant];
        v.push((ResidentKind::Seahorses, p.x, p.x));
    }
    if let Some(l) = &r.lid {
        let (a, b) = sc.pieces[l.piece].span();
        v.push((ResidentKind::Lid, a, b));
    }
    if let Some(g) = &r.ghost {
        let (a, b) = sc.pieces[g.piece].span();
        v.push((ResidentKind::Ghost, a, b));
    }
    if let Some(g) = &r.ring {
        let x = sc.vents[g.vent];
        v.push((ResidentKind::Ring, x - 6.0, x + 6.0));
    }
    v
}

/// What the picker checks for one scene; returns its kinds.
fn check_scene(name: &str, world: &World, seed: u64) -> Vec<ResidentKind> {
    let s = scene(world, seed, &Picks::default());
    let (res, claims, n) = pick_with_claims(Mode::On, &[], world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
    assert_eq!(res, s.scene.residents, "{name} s{seed}: the scene keeps what pick returns");
    let kinds = res.kinds();
    assert!((2..=3).contains(&n) && kinds.len() <= n, "{name} s{seed}: {kinds:?} of {n}");
    if kinds.len() < n {
        let cx = Ctx::new(world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
        for k in ResidentKind::ALL.into_iter().filter(|&k| !res.has(k)) {
            assert!(place::place(k, &cx, &claims).is_none(), "{name} s{seed}: {k:?} was still eligible with {kinds:?}");
        }
    }
    let chest_den = matches!(res.octopus.as_ref().map(|o| o.den), Some(Den::Chest(_)));
    assert!(!(res.lid.is_some() && chest_den), "{name} s{seed}: the chest is both the lid and the octopus's den");
    for list in [&claims.boulders, &claims.kelps, &claims.vents, &claims.fish] {
        let mut l = list.clone();
        l.sort();
        l.dedup();
        assert_eq!(l.len(), list.len(), "{name} s{seed}: a claim used twice: {claims:?}");
    }
    for (i, a) in claims.floor.iter().enumerate() {
        for b in &claims.floor[i + 1..] {
            assert!(a.1 <= b.0 || b.1 <= a.0, "{name} s{seed}: floor claimed twice: {a:?} {b:?}");
        }
    }
    for (k, a, b) in ranges(&s) {
        assert!(one_screen(world, &s.terrain, a, b).is_some(), "{name} s{seed}: {k:?} {a:.1}..{b:.1} is not on one screen's shown floor");
    }
    assert_eq!(pick(Mode::Off, &[], world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed), Residents::default());
    kinds
}

/// Spec 7 "Picker": every fixture x 200 seeds (about 4 s).
#[test]
fn the_picker_follows_the_rules_on_every_fixture() {
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        for seed in 0..200 {
            check_scene(name, &world, seed);
        }
    }
}

#[test]
fn forced_kinds_come_first_and_every_holdable_one_is_kept() {
    let world = world_of("docked");
    for seed in 0..20u64 {
        let s = scene(&world, seed, &forced(&ResidentKind::ALL));
        let cx = Ctx::new(&world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
        let pick_of = |force: &[ResidentKind]| pick_with_claims(Mode::On, force, &world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
        for k in ResidentKind::ALL {
            // Forced alone, a kind is placed exactly when the scene can hold it at all.
            let alone = scene(&world, seed, &forced(&[k]));
            assert_eq!(alone.scene.residents.has(k), place::place(k, &cx, &Claims::default()).is_some(), "seed {seed}: {k:?} alone");
            // And the picker still fills the scene up to its n, unless nothing else fits.
            let (one, claims, n) = pick_of(&[k]);
            assert_eq!(one, alone.scene.residents, "seed {seed}: {k:?}");
            if one.kinds().len() != n {
                for o in ResidentKind::ALL.into_iter().filter(|&o| !one.has(o)) {
                    assert!(place::place(o, &cx, &claims).is_none(), "seed {seed}: {k:?} forced, {:?} of {n}, but {o:?} still fits", one.kinds());
                }
            }
        }
        // Forcing all: a kind left out could not be placed against what the others took.
        let (all, claims, _) = pick_of(&ResidentKind::ALL);
        assert_eq!(all, s.scene.residents, "seed {seed}");
        for k in ResidentKind::ALL.into_iter().filter(|&k| !all.has(k)) {
            assert!(place::place(k, &cx, &claims).is_none(), "seed {seed}: forced {k:?} left out but still fits with {:?}", all.kinds());
        }
        assert!(all.kinds().len() >= 3, "seed {seed}: {:?}", all.kinds());
    }
}

#[test]
fn residents_do_not_depend_on_the_date() {
    let at = |y, m, d, h: i64, mi: i64| LocalClock::at(days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60);
    let clocks = [at(2026, 12, 24, 22, 0), at(2026, 6, 15, 11, 11), at(2026, 3, 14, 12, 0).with_birthdays(vec![MonthDay { m: 3, d: 14 }])];
    let all = forced(&ResidentKind::ALL);
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        let mut held = [0usize; 2];
        for seed in 0..15u64 {
            for (i, picks) in [Picks::default(), all.clone()].iter().enumerate() {
                let plain = scene(&world, seed, picks).scene.residents.clone();
                held[i] += usize::from(plain != Residents::default());
                for c in &clocks {
                    let s = new_scene_picked(&world, seed, 0, None, c, picks);
                    assert_eq!(s.scene.residents, plain, "{name} s{seed} {picks:?}");
                }
            }
        }
        // Not vacuous: every fixture holds some resident in some seed, picked and forced.
        assert!(held.iter().all(|&n| n > 0), "{name}: scenes with residents (picked, forced) {held:?}");
    }
}

/// Every window list of every kind (forced), docked/row3/mobile: inside [FIRST_STEP, LAST_STEP], in order, apart.
#[test]
fn behaviour_windows_lie_inside_the_segment_and_never_overlap() {
    let ok = |name: &str, ws: &[Window]| {
        let mut prev = FIRST_STEP;
        for w in ws {
            assert!(w.start_step >= prev && w.start_step < w.end_step && w.end_step <= LAST_STEP, "{name}: {ws:?}");
            prev = w.end_step;
        }
    };
    for fixture in ["docked", "row3", "mobile"] {
        let world = world_of(fixture);
        for seed in 0..10u64 {
            let s = scene(&world, seed, &forced(&ResidentKind::ALL));
            let r = &s.scene.residents;
            if let Some(f) = &r.flounder {
                let ws: Vec<Window> = f.moves.iter().map(|m| Window { start_step: m.start_step, end_step: m.start_step + 3 * STEP_HZ }).collect();
                ok("flounder", &ws);
            }
            if let Some(o) = &r.octopus {
                ok("octopus", &o.peeks);
            }
            if let Some(h) = &r.seahorses {
                ok("seahorses", &h.turns);
            }
            if let Some(l) = &r.lid {
                ok("lid", &l.burps);
            }
            if let Some(c) = &r.cleaner {
                ok("cleaner", &c.visits);
            }
            if let Some(g) = &r.ghost {
                ok("ghost", &g.glows);
            }
            if let Some(g) = &r.ring {
                ok("ring", &g.rings);
            }
        }
    }
}

/// Scenes (docked and row3, 30 seeds each) where `kind` is forced and placed.
fn with_kind(kind: ResidentKind) -> Vec<(String, World, State)> {
    let mut out = Vec::new();
    for fixture in ["docked", "row3"] {
        let world = world_of(fixture);
        for seed in 0..30u64 {
            let s = scene(&world, seed, &forced(&[kind]));
            if s.scene.residents.has(kind) {
                out.push((format!("{fixture} s{seed}"), world.clone(), s));
            }
        }
    }
    assert!(out.len() >= 5, "{kind:?} placed in only {} of 60 scenes", out.len());
    out
}

#[test]
fn the_starfish_crosses_a_boulder_alone_on_one_screen() {
    for (name, w, s) in with_kind(ResidentKind::Starfish) {
        let st = s.scene.residents.starfish.unwrap();
        let b = s.scene.boulders[st.boulder];
        assert!(one_screen(&w, &s.terrain, b.x - b.rx - 6.0, b.x + b.rx + 6.0).is_some(), "{name}");
        for (k, o) in s.scene.boulders.iter().enumerate() {
            assert!(k == st.boulder || o.x + o.rx <= b.x - b.rx || o.x - o.rx >= b.x + b.rx, "{name}: another boulder leans on it");
        }
    }
    assert_eq!(Starfish::progress(0), 0.0);
    assert_eq!(Starfish::progress(SEGMENT_STEPS - 1), 1.0);
    assert!((1..SEGMENT_STEPS).all(|s| Starfish::progress(s) >= Starfish::progress(s - 1)));
}

#[test]
fn the_seahorses_hold_a_kelp_that_is_not_the_advent_tree() {
    for (name, w, s) in with_kind(ResidentKind::Seahorses) {
        let h = s.scene.residents.seahorses.as_ref().unwrap();
        let p = &s.plants[h.plant];
        assert!(matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp), "{name}");
        assert_ne!(Some(h.plant), crate::calendar::schedule::tree(&w, &s.plants), "{name}: the advent tree");
        assert!((0.4..0.6).contains(&h.at), "{name}");
        let v = w.screens[one_screen(&w, &s.terrain, p.x, p.x).unwrap()].visible;
        let y = p.base_y - h.at * p.height;
        assert!(y - 9.0 >= v.y && y + 9.0 <= v.bottom(), "{name}: the pair is off its screen");
    }
}

#[test]
fn lid_ghost_and_ring_take_the_right_piece_and_vent() {
    for (name, _, s) in with_kind(ResidentKind::Lid) {
        assert_eq!(s.scene.pieces[s.scene.residents.lid.as_ref().unwrap().piece].kind, PieceKind::Chest, "{name}");
    }
    for (name, _, s) in with_kind(ResidentKind::Ghost) {
        assert_eq!(s.scene.pieces[s.scene.residents.ghost.as_ref().unwrap().piece].kind, PieceKind::Wreck, "{name}");
    }
    for (name, _, s) in with_kind(ResidentKind::Ring) {
        let v = s.scene.residents.ring.as_ref().unwrap().vent;
        let floor_vents = (0..s.scene.vents.len()).any(|i| !s.scene.is_chest_vent(i));
        assert!(!floor_vents || !s.scene.is_chest_vent(v), "{name}: the chest's vent while a floor vent was free");
    }
}

/// Residents never draw from `State::rng`: with them on or off, everything the sim moves is the same, every 300
/// steps through the segment and past the next segment's start.
#[test]
fn residents_change_nothing_that_moves() {
    let world = world_of("docked");
    for seed in [3u64, 8] {
        let mut on = crate::sim::Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), forced(&ResidentKind::ALL));
        let mut off = crate::sim::Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), Picks { mode: Mode::Off, force: Vec::new() });
        assert!(!on.state.scene.residents.kinds().is_empty());
        for step in (0..=SEGMENT_STEPS + 300).step_by(300) {
            on.advance_to(step);
            off.advance_to(step);
            assert!(!on.state.scene.residents.kinds().is_empty(), "seed {seed} step {step}");
            let mut same = on.state.clone();
            same.scene = off.state.scene.clone();
            assert_eq!(same.hash(), off.state.hash(), "seed {seed} step {step}");
        }
    }
}

/// Stepping one step at a time across a segment boundary gives the state a sim built at the target has, with the
/// sim's own picks: `advance_to` builds the next scene with them, not with the saver's default.
#[test]
fn walking_across_a_segment_boundary_keeps_the_picks() {
    let world = world_of("docked");
    let target = SEGMENT_STEPS + 300;
    for picks in [Picks { mode: Mode::Off, force: Vec::new() }, forced(&ResidentKind::ALL)] {
        let jumped = crate::sim::Sim::with_residents(world.clone(), 9, target, LocalClock::none(), picks.clone());
        let mut walked = crate::sim::Sim::with_residents(world.clone(), 9, 0, LocalClock::none(), picks.clone());
        for step in 1..=target {
            walked.advance_to(step);
        }
        assert_eq!(walked.state.segment, 1);
        assert_eq!(walked.state.hash(), jumped.state.hash(), "{picks:?}");
        if picks.mode == Mode::Off {
            assert_eq!(walked.state.scene.residents, Residents::default());
        } else {
            assert!(walked.state.scene.residents.kinds().len() >= 3, "{:?}", walked.state.scene.residents.kinds());
        }
    }
}
```
In `tests/snapshot.rs`, import what the Off test needs and share the hashing:
Replace:

```rust
use fishlock::fixtures;
```

with:

```rust
use fishlock::calendar::LocalClock;
use fishlock::fixtures;
```
Replace:

```rust
use fishlock::sim::Sim;
```

with:

```rust
use fishlock::sim::{Mode, Picks, Sim};
```
Replace:

```rust
/// One hash per screen of `fixture` at `hour`, with a header line.
fn section(out: &mut String, fixture: &str, hour: f64) {
    let (m, c) = fixtures::by_name(fixture).unwrap();
    let world = World::build(&m, &c);
    let sim = Sim::new(world.clone(), 7, 900);
    writeln!(out, "# {fixture} hour {hour}").unwrap();
    for s in &world.screens {
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, hour, &mut fb);
        writeln!(out, "{:016x}", fb.hash()).unwrap();
    }
}
```

with:

```rust
/// One hash per screen of `fixture` at `hour`, with a header line.
fn section(out: &mut String, fixture: &str, hour: f64) {
    let (m, c) = fixtures::by_name(fixture).unwrap();
    let world = World::build(&m, &c);
    writeln!(out, "# {fixture} hour {hour}").unwrap();
    for h in hashes(&world, &Sim::new(world.clone(), 7, 900), hour) {
        writeln!(out, "{h:016x}").unwrap();
    }
}

/// Every screen's framebuffer hash of `sim` at `hour`, drawn by a fresh renderer.
fn hashes(world: &World, sim: &Sim, hour: f64) -> Vec<u64> {
    world
        .screens
        .iter()
        .map(|s| {
            let vp = Viewport::new(s, s.px.w, s.px.h);
            let mut r = PixelRenderer::default();
            r.prepare(world, &vp);
            let mut fb = Framebuffer::new(s.px.w, s.px.h);
            r.draw(&sim.state, hour, &mut fb);
            fb.hash()
        })
        .collect()
}

/// With `Mode::Off` the saver draws exactly the tank of before the residents: these are `tests/snapshots/pixel.txt`
/// at HEAD 39cba27 (phase 04 of the calendar plan), seed 7, step 900.
#[test]
fn mode_off_is_the_old_tank() {
    let off = Picks { mode: Mode::Off, force: Vec::new() };
    for (fixture, hour, want) in [
        ("docked", 12.0, vec![0x85d24614fcb6724d, 0xdfff3e69eaebb11d, 0xaa0bf92ae9c7c00e]),
        ("docked", 23.0, vec![0xad405d01a57cf0fd, 0x33dbc52fe34d779d, 0x554c5befe89fb90e]),
        ("wide-right", 12.0, vec![0xb552706834e0420d, 0xef8e54ce312d620f]),
    ] {
        let (m, c) = fixtures::by_name(fixture).unwrap();
        let world = World::build(&m, &c);
        let sim = Sim::with_residents(world.clone(), 7, 900, LocalClock::none(), off.clone());
        let got = hashes(&world, &sim, hour);
        assert_eq!(got, want, "{fixture} hour {hour}: {}", got.iter().map(|h| format!("{h:016x}")).collect::<Vec<_>>().join(" "));
    }
}
```

- [ ] **Step 2: run red.** `cargo test residents` does not compile (`new_scene_picked`, `place`, `pick_with_claims`,
  `Sim::with_residents` missing).
- [ ] **Step 3: helpers outside the module.** `src/sim/floor_plan.rs`, before `pub fn reserve`:
Replace:

```rust
    pub fn reserve(&mut self, x0: f64, x1: f64) {
```

with:

```rust
    /// The screen of the stretch that holds all of [x0, x1], reserved or not; None when no single stretch does.
    pub(super) fn screen_of(&self, x0: f64, x1: f64) -> Option<usize> {
        self.stretches.iter().find(|s| x0 >= s.x0 - 1e-9 && x1 <= s.x1 + 1e-9).map(|s| s.screen)
    }

    pub fn reserve(&mut self, x0: f64, x1: f64) {
```
`src/calendar/schedule.rs`: the seahorses must avoid the advent tree, so `tree` becomes crate-visible:
Replace:

```rust
fn tree(world: &World, plants: &[Plant]) -> Option<usize> {
```

with:

```rust
pub(crate) fn tree(world: &World, plants: &[Plant]) -> Option<usize> {
```
- [ ] **Step 4: placement.** Create `src/sim/residents/place.rs` (tasks 3 and 4 add the other five kinds):
```rust
//! Where each resident lives and what it claims (spec 2, "Needs" and "Plan"). Pure: sim types only (pieces,
//! boulders, corals, vents, plants, fish and the terrain), never the renderer's geometry. Each kind draws from its
//! own lane, so a kind's choices move only when what it competes for moves.
use super::timeline::windows;
use super::{BabyPlan, Cleaner, Flounder, Ghost, Hermit, Lid, Octopus, ResidentKind, Ring, Seahorses, Starfish};
use crate::rng::{mix, Rng};
use crate::sim::floor_plan::FloorPlan;
use crate::sim::reef::SAND_SKIRT;
use crate::sim::{Boulder, Fish, PieceKind, Plant, PlantKind, Scene};
use crate::terrain::Terrain;
use crate::world::World;

const STARFISH_LANE: u64 = 0xF15B_000A;
const SEAHORSE_LANE: u64 = 0xF15B_000B;
const LID_LANE: u64 = 0xF15B_000C;
const GHOST_LANE: u64 = 0xF15B_0010;
const RING_LANE: u64 = 0xF15B_0011;

/// Starfish (spec 2.3): water kept above the boulder's top inside its screen, mm.
const STAR_ROOM: f64 = 8.0;

/// Seahorses (spec 2.4): where on the stem, and how much room a seahorse needs above and below that point and to the
/// side of the root (the stem sways `SWAY`), mm.
const AT: (f64, f64) = (0.4, 0.6);
const SEAHORSE_HALF_H: f64 = 9.0;
const SEAHORSE_SIDE: f64 = crate::sim::SWAY + 9.0;

/// A bubble ring is up to 10 cells wide and wobbles a cell: its vent's column keeps this much shown floor each side, mm.
const RING_HALF: f64 = 10.0;

/// What the picker reads, built once per pick.
pub(super) struct Ctx<'a> {
    pub world: &'a World,
    pub terrain: &'a Terrain,
    pub scene: &'a Scene,
    pub plants: &'a [Plant],
    // Read by the cleaner and the baby (task 4).
    #[allow(dead_code)]
    pub fish: &'a [Fish],
    pub seed: u64,
    /// Shown floor per screen, nothing reserved: which screen a span lies on.
    pub fresh: FloorPlan,
}

impl<'a> Ctx<'a> {
    pub fn new(world: &'a World, terrain: &'a Terrain, scene: &'a Scene, plants: &'a [Plant], fish: &'a [Fish], seed: u64) -> Ctx<'a> {
        let fresh = FloorPlan::new(world, terrain);
        Ctx { world, terrain, scene, plants, fish, seed, fresh }
    }

    fn rng(&self, lane: u64) -> Rng {
        Rng::new(mix(self.seed, lane))
    }

    /// The screen that shows and owns all the floor of [x0, x1], if one does.
    pub fn screen_of(&self, x0: f64, x1: f64) -> Option<usize> {
        self.fresh.screen_of(x0, x1)
    }

    /// The index of the scene's piece of `kind` (a scene has at most one of each).
    fn piece(&self, kind: PieceKind) -> Option<usize> {
        self.scene.pieces.iter().position(|p| p.kind == kind)
    }

    /// The boulder's whole drawing (sand skirt included) lies on one screen's shown floor, with `room` mm of that
    /// screen's water over its top: that screen.
    fn boulder_screen(&self, b: &Boulder, room: f64) -> Option<usize> {
        let s = self.screen_of(b.x - b.rx - SAND_SKIRT, b.x + b.rx + SAND_SKIRT)?;
        let v = self.world.screens.get(s)?.visible;
        (b.base_y(self.terrain) - b.ry - room >= v.y).then_some(s)
    }
}

/// What residents have taken so far (spec 1, step 3).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Claims {
    pub chest: bool,
    pub hole: bool,
    pub porthole: bool,
    pub boulders: Vec<usize>,
    pub kelps: Vec<usize>,
    pub vents: Vec<usize>,
    pub fish: Vec<usize>,
    pub floor: Vec<(f64, f64)>,
}

impl Claims {
    pub fn add(&mut self, o: Claims) {
        self.chest |= o.chest;
        self.hole |= o.hole;
        self.porthole |= o.porthole;
        self.boulders.extend(o.boulders);
        self.kelps.extend(o.kelps);
        self.vents.extend(o.vents);
        self.fish.extend(o.fish);
        self.floor.extend(o.floor);
    }
}

/// One placed resident.
// Tasks 3 and 4 construct the other variants (the attribute goes in task 4).
#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Placed {
    Flounder(Flounder),
    Octopus(Octopus),
    Starfish(Starfish),
    Seahorses(Seahorses),
    Lid(Lid),
    Hermit(Hermit),
    Cleaner(Cleaner),
    Baby(BabyPlan),
    Ghost(Ghost),
    Ring(Ring),
}

/// Places `kind` against `claims`, with what it claims; None when the scene cannot hold it. Deterministic: the same
/// inputs give the same answer, so the picker can ask again after every pick.
pub(super) fn place(kind: ResidentKind, cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    match kind {
        ResidentKind::Starfish => starfish(cx, claims),
        ResidentKind::Seahorses => seahorses(cx, claims),
        ResidentKind::Lid => lid(cx, claims),
        ResidentKind::Ghost => ghost(cx, claims),
        ResidentKind::Ring => ring(cx, claims),
        // Placed by task 3 (flounder, hermit) and task 4 (octopus, cleaner, baby).
        ResidentKind::Flounder | ResidentKind::Hermit | ResidentKind::Octopus | ResidentKind::Cleaner | ResidentKind::Baby => None,
    }
}

/// Uniform index into a list of `len` (> 0) with one draw.
fn index(rng: &mut Rng, len: usize) -> usize {
    ((rng.f64() * len as f64) as usize).min(len.saturating_sub(1))
}

fn starfish(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let bs = &cx.scene.boulders;
    // A boulder alone (no other leaning on it), so its crown is its own drawing.
    let ok = |i: usize, b: &Boulder| {
        !claims.boulders.contains(&i) && cx.boulder_screen(b, STAR_ROOM).is_some() && bs.iter().enumerate().all(|(k, o)| k == i || o.x + o.rx <= b.x - b.rx || o.x - o.rx >= b.x + b.rx)
    };
    let cands: Vec<usize> = bs.iter().enumerate().filter(|(i, b)| ok(*i, b)).map(|(i, _)| i).collect();
    if cands.is_empty() {
        return None;
    }
    let mut rng = cx.rng(STARFISH_LANE);
    let boulder = cands[index(&mut rng, cands.len())];
    let from_left = rng.f64() < 0.5;
    Some((Placed::Starfish(Starfish { boulder, from_left }), Claims { boulders: vec![boulder], ..Claims::default() }))
}

/// Kelp the seahorses can hold: its stem's 40-60% band lies in the visible rows of the screen that shows its root,
/// with room to the side for the sway, and it is not the advent tree.
fn seahorse_kelp(cx: &Ctx, p: &Plant) -> Option<usize> {
    if !matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp) {
        return None;
    }
    let s = cx.screen_of(p.x, p.x)?;
    let v = cx.world.screens.get(s)?.visible;
    let (hi, lo) = (p.base_y - AT.1 * p.height - SEAHORSE_HALF_H, p.base_y - AT.0 * p.height + SEAHORSE_HALF_H);
    let side = p.x - SEAHORSE_SIDE >= v.x && p.x + SEAHORSE_SIDE <= v.right();
    (hi >= v.y && lo <= v.bottom() && side).then_some(s)
}

fn seahorses(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let tree = crate::calendar::schedule::tree(cx.world, cx.plants);
    let big = cx.world.screens.iter().enumerate().filter(|(_, s)| !s.mirror).max_by(|a, b| (a.1.visible.w * a.1.visible.h).total_cmp(&(b.1.visible.w * b.1.visible.h))).map(|(i, _)| i);
    // (index, on the biggest screen, height): the biggest screen first, then the tallest, then the lowest index.
    let mut best: Option<(usize, bool, f64)> = None;
    for (i, p) in cx.plants.iter().enumerate() {
        if Some(i) == tree || claims.kelps.contains(&i) {
            continue;
        }
        let Some(s) = seahorse_kelp(cx, p) else { continue };
        let key = (Some(s) == big, p.height);
        if best.is_none_or(|(_, b, h)| key.0 && !b || key.0 == b && key.1 > h) {
            best = Some((i, key.0, key.1));
        }
    }
    let (plant, _, _) = best?;
    let mut rng = cx.rng(SEAHORSE_LANE);
    let at = rng.range(AT.0, AT.1);
    let turns = windows(&mut rng, (60.0, 180.0), (4.0, 8.0));
    Some((Placed::Seahorses(Seahorses { plant, at, turns }), Claims { kelps: vec![plant], ..Claims::default() }))
}

fn lid(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let piece = cx.piece(PieceKind::Chest).filter(|_| !claims.chest)?;
    let mut rng = cx.rng(LID_LANE);
    let burps = windows(&mut rng, (300.0, 720.0), (13.0, 13.0));
    Some((Placed::Lid(Lid { piece, burps }), Claims { chest: true, ..Claims::default() }))
}

fn ghost(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let piece = cx.piece(PieceKind::Wreck).filter(|_| !claims.porthole)?;
    let mut rng = cx.rng(GHOST_LANE);
    let glows = windows(&mut rng, (300.0, 720.0), (15.0, 30.0));
    Some((Placed::Ghost(Ghost { piece, glows }), Claims { porthole: true, ..Claims::default() }))
}

fn ring(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let free = |i: usize| !claims.vents.contains(&i) && cx.scene.vents.get(i).is_some_and(|&v| cx.screen_of(v - RING_HALF, v + RING_HALF).is_some());
    let floor: Vec<usize> = (0..cx.scene.vents.len()).filter(|&i| free(i) && !cx.scene.is_chest_vent(i)).collect();
    let chest: Vec<usize> = (0..cx.scene.vents.len()).filter(|&i| free(i) && cx.scene.is_chest_vent(i)).collect();
    let cands = if floor.is_empty() { chest } else { floor };
    if cands.is_empty() {
        return None;
    }
    let mut rng = cx.rng(RING_LANE);
    let vent = cands[index(&mut rng, cands.len())];
    let rings = windows(&mut rng, (180.0, 480.0), (12.0, 12.0));
    Some((Placed::Ring(Ring { vent, rings }), Claims { vents: vec![vent], ..Claims::default() }))
}
```
- [ ] **Step 5: the picker.** In `src/sim/residents/mod.rs` declare the module and bring in what the picker uses:
```rust
mod place;
```
(replace the three `use` lines)

```rust
use super::{fnv, Species};
use crate::calendar::Window;
use crate::geom::V2;
```

with:

```rust
use self::place::{Claims, Ctx, Placed};
use super::{fnv, Fish, Plant, Scene, Species};
use crate::calendar::Window;
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::World;

const RESIDENT_LANE: u64 = 0xF15B_0007;
```
Add `set` to `impl Residents`, before `hash_into`:
```rust
    fn set(&mut self, p: Placed) {
        match p {
            Placed::Flounder(r) => self.flounder = Some(r),
            Placed::Octopus(r) => self.octopus = Some(r),
            Placed::Starfish(r) => self.starfish = Some(r),
            Placed::Seahorses(r) => self.seahorses = Some(r),
            Placed::Lid(r) => self.lid = Some(r),
            Placed::Hermit(r) => self.hermit = Some(r),
            Placed::Cleaner(r) => self.cleaner = Some(r),
            Placed::Baby(r) => self.baby = Some(r),
            Placed::Ghost(r) => self.ghost = Some(r),
            Placed::Ring(r) => self.ring = Some(r),
        }
    }
```
and the picker before `#[cfg(test)] mod tests;`:
```rust
/// The residents of a scene (spec 1, "Picking"). Called once per segment from `new_scene`, after plants, fish and
/// bottom animals and before the calendar.
#[allow(clippy::too_many_arguments)]
pub fn pick(mode: Mode, force: &[ResidentKind], world: &World, terrain: &Terrain, scene: &Scene, plants: &[Plant], fish: &[Fish], scene_seed: u64) -> Residents {
    pick_with_claims(mode, force, world, terrain, scene, plants, fish, scene_seed).0
}

/// `pick`, with the claims it ended with and the `n` it drew (for the tests).
#[allow(clippy::too_many_arguments)]
fn pick_with_claims(mode: Mode, force: &[ResidentKind], world: &World, terrain: &Terrain, scene: &Scene, plants: &[Plant], fish: &[Fish], scene_seed: u64) -> (Residents, Claims, usize) {
    let mut res = Residents::default();
    let mut claims = Claims::default();
    if mode == Mode::Off {
        return (res, claims, 0);
    }
    let mut rng = Rng::new(mix(scene_seed, RESIDENT_LANE));
    let n = 2 + usize::from(rng.f64() < 0.5);
    let cx = Ctx::new(world, terrain, scene, plants, fish, scene_seed);
    let mut placed = 0;
    for kind in ResidentKind::ALL.into_iter().filter(|k| force.contains(k)) {
        if let Some((p, c)) = place::place(kind, &cx, &claims) {
            res.set(p);
            claims.add(c);
            placed += 1;
        }
    }
    // Each round places one kind or stops, and a placed kind is never offered again: at most 10 rounds.
    while placed < n {
        let mut options: Vec<(Placed, Claims)> = ResidentKind::ALL.into_iter().filter(|&k| !res.has(k)).filter_map(|k| place::place(k, &cx, &claims)).collect();
        if options.is_empty() {
            break;
        }
        let i = ((rng.f64() * options.len() as f64) as usize).min(options.len() - 1);
        let (p, c) = options.swap_remove(i);
        res.set(p);
        claims.add(c);
        placed += 1;
    }
    (res, claims, n)
}
```
- [ ] **Step 6: wire the picker into the scene and the sim.** `src/sim/scene.rs`:
Replace:

```rust
use super::{population, Scene, State};
```

with:

```rust
use super::{population, residents, Picks, Scene, State};
```
Replace:

```rust
pub fn new_scene_with(world: &World, seed: u64, segment: u64, population: Option<usize>, clock: &LocalClock) -> State {
```

with:

```rust
pub fn new_scene_with(world: &World, seed: u64, segment: u64, population: Option<usize>, clock: &LocalClock) -> State {
    new_scene_picked(world, seed, segment, population, clock, &Picks::default())
}

/// `new_scene_with` whose residents are picked by `picks`.
pub fn new_scene_picked(world: &World, seed: u64, segment: u64, population: Option<usize>, clock: &LocalClock, picks: &Picks) -> State {
```
Replace:

```rust
    let (eels, crab) = bottom::spawn(&terrain, &scene.eels, scene.crab, scene_seed);
```

with:

```rust
    let (eels, crab) = bottom::spawn(&terrain, &scene.eels, scene.crab, scene_seed);
    // After plants, fish and bottom animals; before the calendar, so residents never depend on the date (spec 1).
    scene.residents = residents::pick(picks.mode, &picks.force, world, &terrain, &scene, &plants, &fish, scene_seed);
```
`src/sim/mod.rs`: the scene builder (`new_scene_with` is now only used by tests):
Replace:

```rust
pub use scene::new_scene;
use scene::new_scene_with;
```

with:

```rust
pub use scene::new_scene;
use scene::new_scene_picked;
#[cfg(test)]
use scene::new_scene_with;
```
`Sim` keeps its picks:
Replace:

```rust
    clock: LocalClock,
    pub state: State,
}
```

with:

```rust
    clock: LocalClock,
    /// How every scene of this sim picks its residents (the saver's default: on, nothing forced).
    picks: Picks,
    pub state: State,
}
```
Replace:

```rust
        Sim::build(world, seed, step, population, LocalClock::none())
    }
```

with:

```rust
        Sim::build(world, seed, step, population, LocalClock::none(), Picks::default())
    }
```
Replace:

```rust
        Sim::build(world, seed, step, None, clock)
    }

    fn build(world: World, seed: u64, step: u64, population: Option<usize>, clock: LocalClock) -> Sim {
        let state = new_scene_with(&world, seed, step / SEGMENT_STEPS, population, &clock);
        let mut sim = Sim { world, seed, population, clock, state };
```

with:

```rust
        Sim::build(world, seed, step, None, clock, Picks::default())
    }

    /// A sim whose scenes pick their residents by `picks` (tests, `--resident`, `--no-residents`); the saver never forces.
    pub fn with_residents(world: World, seed: u64, step: u64, clock: LocalClock, picks: Picks) -> Sim {
        Sim::build(world, seed, step, None, clock, picks)
    }

    fn build(world: World, seed: u64, step: u64, population: Option<usize>, clock: LocalClock, picks: Picks) -> Sim {
        let state = new_scene_picked(&world, seed, step / SEGMENT_STEPS, population, &clock, &picks);
        let mut sim = Sim { world, seed, population, clock, picks, state };
```
Replace:

```rust
            self.state = new_scene_with(&self.world, self.seed, seg, self.population, &self.clock);
```

with:

```rust
            self.state = new_scene_picked(&self.world, self.seed, seg, self.population, &self.clock, &self.picks);
```

- [ ] **Step 7: run.** `cargo test residents` green (the picker test takes about 4 s); `cargo test --test snapshot`
  green (`mode_off_is_the_old_tank` and the unchanged `pixel_snapshots`); full `cargo test` green; `cargo build
  --all-targets` without warnings (the two `#[allow(dead_code)]` lines in `place.rs` cover what tasks 3-4 add).
- [ ] **Step 8: commit** `feat(sim): pick hidden residents; starfish, seahorses, lid, ghost and ring placement`.


### Task 3: The floor residents: flounder and hermit crab

**Files:** modify `src/sim/residents/{place,tests}.rs`.

- [ ] **Step 1: failing tests.** In `src/sim/residents/tests.rs` import the constants the tests check:
Replace:

```rust
use super::place::{self, Ctx};
```

with:

```rust
use super::place::{self, Ctx, ROOT_CLEAR, SPARE_ROOM, SPOT, SPOT_FAR, SPOT_NEAR, SPOT_VAR, VENT_CLEAR};
```
let `ranges` cover both kinds (before the starfish block):
Replace:

```rust
    if let Some(st) = &r.starfish {
```

with:

```rust
    if let Some(f) = &r.flounder {
        v.extend(f.spots.iter().map(|&x| (ResidentKind::Flounder, x - SPOT / 2.0, x + SPOT / 2.0)));
        if let (Some(lo), Some(hi)) = (f.spots.iter().copied().reduce(f64::min), f.spots.iter().copied().reduce(f64::max)) {
            v.push((ResidentKind::Flounder, lo, hi));
        }
    }
    if let Some(st) = &r.starfish {
```
and before the ghost block:
Replace:

```rust
    if let Some(g) = &r.ghost {
        let (a, b) = sc.pieces[g.piece].span();
```

with:

```rust
    if let Some(h) = &r.hermit {
        v.push((ResidentKind::Hermit, h.x0, h.x1));
    }
    if let Some(g) = &r.ghost {
        let (a, b) = sc.pieces[g.piece].span();
```
Append:
```rust
#[test]
fn flounder_spots_are_clear_level_and_spaced() {
    for (name, w, s) in with_kind(ResidentKind::Flounder) {
        let f = s.scene.residents.flounder.as_ref().unwrap();
        let (t, sc) = (&s.terrain, &s.scene);
        assert!((2..=3).contains(&f.spots.len()), "{name}");
        let screen = one_screen(&w, t, f.spots[0] - SPOT / 2.0, f.spots[0] + SPOT / 2.0);
        assert!(screen.is_some(), "{name}: the first spot is not on one screen's shown floor");
        for (i, &x) in f.spots.iter().enumerate() {
            let (a, b) = (x - SPOT / 2.0, x + SPOT / 2.0);
            assert_eq!(one_screen(&w, t, a, b), screen, "{name}: spots on different screens");
            let clear = |lo: f64, hi: f64| hi <= a || lo >= b;
            assert!(sc.pieces.iter().all(|p| clear(p.span().0, p.span().1)), "{name}: on a piece");
            assert!(sc.clusters.iter().all(|&(lo, hi)| clear(lo, hi)), "{name}: on a cluster");
            assert!(sc.anemones.iter().all(|&e| clear(e - 12.5, e + 12.5)), "{name}: on an anemone");
            assert!(sc.crab.is_none_or(|(lo, hi)| clear(lo, hi)), "{name}: on the crab's path");
            assert!(sc.eels.iter().all(|&e| clear(e, e)), "{name}: on the eels");
            assert!(sc.vents.iter().all(|&v| clear(v - VENT_CLEAR, v + VENT_CLEAR)), "{name}: by a vent");
            assert!(s.plants.iter().filter(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)).all(|p| (p.x - x).abs() >= ROOT_CLEAR), "{name}: kelp on the eyes");
            assert!(t.cliffs().iter().all(|c| c.x <= a - 45.0 || c.x >= b + 45.0), "{name}: near a cliff");
            let (lo, hi) = t.ground_range(a, b).unwrap();
            assert!(hi - lo <= SPOT_VAR, "{name}: ground varies {:.1}", hi - lo);
            for &y in &f.spots[..i] {
                assert!((x - y).abs() >= SPOT_NEAR, "{name}: spots {x:.1} {y:.1}");
            }
            if i > 0 {
                assert!((x - f.spots[i - 1]).abs() <= SPOT_FAR, "{name}: spots {x:.1} {:.1}", f.spots[i - 1]);
            }
        }
        let mut at = 0u8;
        for m in &f.moves {
            assert!(m.from == at && m.to != m.from && usize::from(m.to) < f.spots.len(), "{name}: {:?}", f.moves);
            at = m.to;
        }
        assert!(!f.moves.is_empty(), "{name}");
    }
}

#[test]
fn the_hermit_walks_continuously_and_swaps_at_the_spare_shell() {
    let mut swaps = 0;
    for (name, _, s) in with_kind(ResidentKind::Hermit) {
        let h = s.scene.residents.hermit.as_ref().unwrap();
        assert!((h.x1 - h.x0 - 70.0).abs() < 1e-9, "{name}");
        assert!((h.spare_x - h.x0 - 8.0).abs() < 1e-9 || (h.x1 - 8.0 - h.spare_x).abs() < 1e-9, "{name}");
        for p in h.legs.windows(2) {
            assert_eq!(p[0].end_step, p[1].start_step, "{name}: legs not contiguous");
            assert_eq!(p[0].to, p[1].from, "{name}: legs jump");
        }
        assert_eq!(h.legs[0].start_step, 0);
        let mut prev = leg_at(&h.legs, 0).unwrap();
        for step in 0..SEGMENT_STEPS {
            let p = leg_at(&h.legs, step).unwrap();
            assert!((p.x - prev.x).abs() <= 0.2 && p.x >= h.x0 && p.x <= h.x1, "{name} step {step}: {:.2} -> {:.2}", prev.x, p.x);
            // Away from the swap (the walk there, 6 s, the walk back), it keeps off the spare shell.
            let near_swap = h.swap.is_some_and(|sw| step + 30 * STEP_HZ >= sw && step < sw + 36 * STEP_HZ);
            assert!(near_swap || (p.x - h.spare_x).abs() >= SPARE_ROOM - 1e-9, "{name} step {step}: walks over the spare shell");
            prev = p;
        }
        if let Some(sw) = h.swap {
            swaps += 1;
            assert!((SEGMENT_STEPS / 4..=3 * SEGMENT_STEPS / 4 + 60 * STEP_HZ).contains(&sw), "{name}: swap at {sw}");
            for step in sw..sw + 6 * STEP_HZ {
                assert!((leg_at(&h.legs, step).unwrap().x - h.spare_x).abs() < 1e-9, "{name}: not at the spare shell while swapping");
            }
        }
    }
    assert!(swaps > 0, "no hermit swapped");
}
```

- [ ] **Step 2: run red.** `cargo test residents` does not compile (the constants are missing); once they are added
  the two tests fail with "Flounder placed in only 0 of 60 scenes".
- [ ] **Step 3: implement.** In `src/sim/residents/place.rs` replace the `use` lines with:
```rust
use super::timeline::{steps, windows, Leg};
use super::{BabyPlan, Cleaner, Flounder, Ghost, Hermit, Lid, Move, Octopus, ResidentKind, Ring, Seahorses, Starfish};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::sim::floor_plan::FloorPlan;
use crate::sim::place::open_ground;
use crate::sim::reef::SAND_SKIRT;
use crate::sim::{Boulder, Fish, PieceKind, Plant, PlantKind, Scene, SEGMENT_STEPS};
use crate::terrain::Terrain;
use crate::world::World;
```
add the lanes and constants after `const RING_LANE ...;`:
```rust
const FLOUNDER_LANE: u64 = 0xF15B_0008;
const HERMIT_LANE: u64 = 0xF15B_000D;

/// Floor residents keep this far from a cliff, mm (a wall never reaches further, `WALL_MAX`).
const CLIFF_CLEAR: f64 = 45.0;
const _: () = assert!(CLIFF_CLEAR >= crate::terrain::WALL_MAX);
/// Floor the scene's things already stand on, grown a little: anemones are 25 mm wide; the eel colony's outer eels
/// lean out a few mm.
const ANEMONE_HALF: f64 = 12.5;
const EEL_PAD: f64 = 4.0;

/// Flounder (spec 2.1, tuned in phase 01: the spec's 36 mm / 4 mm / 50-150 mm fitted 1.5% of docked scenes): a
/// spot's width (the body is 22 cells, 31-33 mm), how even its ground is, how much open water it needs above, how
/// far a vent keeps from the spot and a kelp root from its middle (the eyes), and how far apart spots are (centre to
/// centre), mm.
pub(super) const SPOT: f64 = 32.0;
pub(super) const SPOT_VAR: f64 = 8.0;
const SPOT_UP: f64 = 20.0;
pub(super) const VENT_CLEAR: f64 = 6.0;
pub(super) const ROOT_CLEAR: f64 = 8.0;
pub(super) const SPOT_NEAR: f64 = 45.0;
pub(super) const SPOT_FAR: f64 = 250.0;
/// First spots tried before the flounder gives up (each a fresh chain).
const SPOT_TRIES: usize = 64;

/// Hermit crab (spec 2.6): its range, ground, speed (mm/s), pauses (s); the spare shell's inset from the range's end
/// and the room it keeps from the walking zone; swap chance and length; legs built at most.
const HERMIT_W: f64 = 70.0;
const HERMIT_VAR: f64 = 6.0;
const HERMIT_UP: f64 = 15.0;
const HERMIT_SPEED: f64 = 3.0;
const HERMIT_PAUSE: (f64, f64) = (5.0, 25.0);
const SPARE_INSET: f64 = 8.0;
pub(super) const SPARE_ROOM: f64 = 16.0;
const SWAP_CHANCE: f64 = 0.6;
const SWAP_SECS: f64 = 6.0;
const MAX_LEGS: usize = 300;
```
give `Ctx` the floor with everything standing on it reserved: the field after `fresh`:
```rust
    /// The same with the pieces, reef clusters, anemones, eel colony and crab path reserved.
    pub floor: FloorPlan,
```
and the body of `Ctx::new`:
```rust
        let fresh = FloorPlan::new(world, terrain);
        let mut floor = fresh.clone();
        for p in &scene.pieces {
            let (a, b) = p.span();
            floor.reserve(a, b);
        }
        for &(a, b) in &scene.clusters {
            floor.reserve(a, b);
        }
        for &a in &scene.anemones {
            floor.reserve(a - ANEMONE_HALF, a + ANEMONE_HALF);
        }
        if let (Some(lo), Some(hi)) = (scene.eels.iter().copied().reduce(f64::min), scene.eels.iter().copied().reduce(f64::max)) {
            floor.reserve(lo - EEL_PAD, hi + EEL_PAD);
        }
        if let Some((a, b)) = scene.crab {
            floor.reserve(a, b);
        }
        Ctx { world, terrain, scene, plants, fish, seed, fresh, floor }
```
the dispatcher arms:
Replace:

```rust
        // Placed by task 3 (flounder, hermit) and task 4 (octopus, cleaner, baby).
        ResidentKind::Flounder | ResidentKind::Hermit | ResidentKind::Octopus | ResidentKind::Cleaner | ResidentKind::Baby => None,
```

with:

```rust
        ResidentKind::Flounder => flounder(cx, claims),
        ResidentKind::Hermit => hermit(cx, claims),
        // Placed by task 4.
        ResidentKind::Octopus | ResidentKind::Cleaner | ResidentKind::Baby => None,
```
and append:
```rust
fn clear_of_cliffs(t: &Terrain, x0: f64, x1: f64) -> bool {
    !t.cliffs().iter().any(|c| c.x > x0 - CLIFF_CLEAR && c.x < x1 + CLIFF_CLEAR)
}

/// A point on the ground at `x`.
fn on_ground(t: &Terrain, x: f64) -> V2 {
    V2::new(x, t.ground(x))
}

fn flounder(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let t = cx.terrain;
    let mut plan = cx.floor.clone();
    for &v in &cx.scene.vents {
        plan.reserve(v - VENT_CLEAR, v + VENT_CLEAR);
    }
    for &(a, b) in &claims.floor {
        plan.reserve(a, b);
    }
    // Kelp and giant kelp roots stay clear of the eyes (the spot's middle); broad-leaf and tufts may stand by them.
    let roots: Vec<f64> = cx.plants.iter().filter(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)).map(|p| p.x).collect();
    let ok = |a: f64, b: f64| clear_of_cliffs(t, a, b) && open_ground(t, a, b, SPOT_UP, SPOT_VAR) && roots.iter().all(|&r| (r - (a + b) / 2.0).abs() >= ROOT_CLEAR);
    let spots: Vec<(usize, f64)> = plan.slots(SPOT, 0.0, None, &ok).into_iter().filter_map(|x0| Some((cx.screen_of(x0, x0 + SPOT)?, x0 + SPOT / 2.0))).collect();
    if spots.len() < 2 {
        return None;
    }
    let mut rng = cx.rng(FLOUNDER_LANE);
    let want = 2 + usize::from(rng.f64() < 0.5);
    let first = index(&mut rng, spots.len());
    for k in 0..spots.len().min(SPOT_TRIES) {
        let Some(&(s, x)) = spots.get((first + k) % spots.len()) else { break };
        let mut chain = vec![x];
        while chain.len() < want {
            let last = chain[chain.len() - 1];
            let next: Vec<f64> = spots
                .iter()
                .filter(|&&(o, y)| o == s && (y - last).abs() <= SPOT_FAR && chain.iter().all(|&c| (y - c).abs() >= SPOT_NEAR))
                .map(|&(_, y)| y)
                .collect();
            if next.is_empty() {
                break;
            }
            chain.push(next[index(&mut rng, next.len())]);
        }
        if chain.len() < 2 {
            continue;
        }
        let n = chain.len();
        let mut at = 0usize;
        let mut moves = Vec::new();
        for w in windows(&mut rng, (240.0, 600.0), (3.0, 3.0)) {
            let k = index(&mut rng, n - 1);
            let to = if k >= at { k + 1 } else { k };
            moves.push(Move { start_step: w.start_step, from: at as u8, to: to as u8 });
            at = to;
        }
        let floor = chain.iter().map(|&c| (c - SPOT / 2.0, c + SPOT / 2.0)).collect();
        return Some((Placed::Flounder(Flounder { spots: chain, moves }), Claims { floor, ..Claims::default() }));
    }
    None
}

fn hermit(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let t = cx.terrain;
    let mut plan = cx.floor.clone();
    for &(a, b) in &claims.floor {
        plan.reserve(a, b);
    }
    let ok = |a: f64, b: f64| clear_of_cliffs(t, a, b) && open_ground(t, a, b, HERMIT_UP, HERMIT_VAR);
    let slots = plan.slots(HERMIT_W, 0.0, None, &ok);
    if slots.is_empty() {
        return None;
    }
    let mut rng = cx.rng(HERMIT_LANE);
    let x0 = slots[index(&mut rng, slots.len())];
    let x1 = x0 + HERMIT_W;
    let spare_left = rng.f64() < 0.5;
    let spare_x = if spare_left { x0 + SPARE_INSET } else { x1 - SPARE_INSET };
    let (lo, hi) = if spare_left { (spare_x + SPARE_ROOM, x1 - SPARE_INSET) } else { (x0 + SPARE_INSET, spare_x - SPARE_ROOM) };
    let swaps = rng.f64() < SWAP_CHANCE;
    let swap_after = rng.range(SEGMENT_STEPS as f64 / 4.0, 3.0 * SEGMENT_STEPS as f64 / 4.0) as u64;
    let mut legs: Vec<Leg> = Vec::new();
    let mut swap = None;
    let mut here = on_ground(t, (lo + hi) / 2.0);
    let mut at = 0u64;
    while at < SEGMENT_STEPS && legs.len() + 2 <= MAX_LEGS {
        if swaps && swap.is_none() && at >= swap_after {
            let spare = on_ground(t, spare_x);
            let w = Leg::walk(at, here, spare, HERMIT_SPEED);
            let p = Leg::pause(w.end_step, spare, steps(SWAP_SECS));
            swap = Some(p.start_step);
            (at, here) = (p.end_step, spare);
            legs.extend([w, p]);
            continue;
        }
        let to = on_ground(t, rng.range(lo, hi));
        let w = Leg::walk(at, here, to, HERMIT_SPEED);
        let p = Leg::pause(w.end_step, to, steps(rng.range(HERMIT_PAUSE.0, HERMIT_PAUSE.1)));
        (at, here) = (p.end_step, to);
        legs.extend([w, p]);
    }
    let h = Hermit { x0, x1, legs, spare_x, swap };
    Some((Placed::Hermit(h), Claims { floor: vec![(x0, x1)], ..Claims::default() }))
}
```

- [ ] **Step 4: run.** `cargo test residents` green, then the full `cargo test` (the picker test now also checks the
  floor claims never overlap and every flounder/hermit range is on one screen).
- [ ] **Step 5: commit** `feat(sim): flounder and hermit crab placement`.


### Task 4: Octopus, cleaner station and baby fish

**Files:** modify `src/sim/residents/{mod,place,tests}.rs`.

- [ ] **Step 1: failing tests.** In `src/sim/residents/tests.rs`:
Replace:

```rust
use super::place::{self, Ctx, ROOT_CLEAR, SPARE_ROOM, SPOT, SPOT_FAR, SPOT_NEAR, SPOT_VAR, VENT_CLEAR};
```

with:

```rust
use super::place::{self, Ctx, CRAWL_MAX_SECS, CRAWL_REACH, ROOT_CLEAR, SPARE_ROOM, SPOT, SPOT_FAR, SPOT_NEAR, SPOT_VAR, VENT_CLEAR};
```
`ranges` covers the octopus (before the starfish block) and the cleaner (before the ghost block):
```rust
    if let Some(o) = &r.octopus {
        let i = match o.den {
            Den::Wreck(i) | Den::Chest(i) => i,
        };
        let (a, b) = sc.pieces[i].span();
        v.push((ResidentKind::Octopus, a, b));
        if let Some(c) = &o.crawl {
            let xs = c.legs.iter().flat_map(|l| [l.from.x, l.to.x]);
            let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
            v.push((ResidentKind::Octopus, lo, hi));
        }
    }
```
```rust
    if let Some(c) = &r.cleaner {
        let b = sc.boulders[c.boulder];
        v.push((ResidentKind::Cleaner, b.x - b.rx, b.x + b.rx));
    }
```
Now every kind can be placed, so the picker test also asks each kind to show up on docked:
```rust
/// Spec 7 "Picker": every fixture x 200 seeds (about 4 s); docked also gives each kind's share, which must be >= 3%.
#[test]
fn the_picker_follows_the_rules_on_every_fixture() {
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        let mut count = [0usize; 10];
        for seed in 0..200 {
            for k in check_scene(name, &world, seed) {
                count[k as usize] += 1;
            }
        }
        if name == "docked" {
            println!("docked, 200 seeds: {:?}", ResidentKind::ALL.iter().zip(count).collect::<Vec<_>>());
            for (k, c) in ResidentKind::ALL.iter().zip(count) {
                assert!(c >= 6, "{k:?} in only {c} of 200 docked scenes");
            }
        }
    }
}
```
Append:
```rust
#[test]
fn the_octopus_crawl_fits_its_gap_and_comes_home() {
    let mut crawls = 0;
    for (name, w, s) in with_kind(ResidentKind::Octopus) {
        let o = s.scene.residents.octopus.as_ref().unwrap();
        let (i, kind) = match o.den {
            Den::Wreck(i) => (i, PieceKind::Wreck),
            Den::Chest(i) => (i, PieceKind::Chest),
        };
        assert_eq!(s.scene.pieces[i].kind, kind, "{name}");
        let Some(c) = &o.crawl else { continue };
        crawls += 1;
        let den = den_point(&s.scene, &s.terrain, o.den).unwrap();
        let (first, last) = (c.legs[0], *c.legs.last().unwrap());
        assert!(first.from == den && last.to == den, "{name}: the crawl starts and ends in the den");
        for p in c.legs.windows(2) {
            assert!(p[0].end_step == p[1].start_step && p[0].to == p[1].from, "{name}: legs not contiguous");
        }
        let (a, b) = (first.start_step, last.end_step);
        assert!(b - a <= (CRAWL_MAX_SECS * STEP_HZ as f64) as u64, "{name}: crawl {} s", (b - a) / STEP_HZ);
        assert!(a >= FIRST_STEP && b <= LAST_STEP, "{name}");
        for p in &o.peeks {
            assert!(p.end_step + 5 * STEP_HZ <= a || p.start_step >= b + 5 * STEP_HZ, "{name}: crawl {a}..{b} meets peek {p:?}");
        }
        let (pa, pb) = s.scene.pieces[i].span();
        let d = if c.target_x > pb { c.target_x - pb } else { pa - c.target_x };
        assert!((CRAWL_REACH.0..=CRAWL_REACH.1).contains(&d), "{name}: rock {d:.1} mm beyond the piece");
        let (lo, hi) = (c.target_x.min(c.exit.x), c.target_x.max(c.exit.x));
        assert!(one_screen(&w, &s.terrain, lo, hi).is_some(), "{name}: crawl leaves the screen's floor");
        assert!(s.terrain.cliffs().iter().all(|k| k.x <= lo || k.x >= hi), "{name}: crawl crosses a cliff");
    }
    assert!(crawls >= 3, "only {crawls} crawls");
}

#[test]
fn the_cleaner_host_is_a_loner_that_fits_over_its_boulder() {
    for (name, w, s) in with_kind(ResidentKind::Cleaner) {
        let c = s.scene.residents.cleaner.as_ref().unwrap();
        let f = &s.fish[c.host];
        assert!(f.school == 0 && f.species == c.species && [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly].contains(&f.species), "{name}");
        assert!(f.home.contains(c.stop), "{name}: stop outside the host's home");
        let b = s.scene.boulders[c.boulder];
        assert!((c.stop.x - b.x).abs() < 1e-9 && c.stop.y < b.base_y(&s.terrain) - b.ry, "{name}: stop not over the boulder");
        let v = w.screens[one_screen(&w, &s.terrain, b.x - b.rx, b.x + b.rx).unwrap()].visible;
        assert!(v.contains(c.stop) && !s.terrain.solid(c.stop.x, c.stop.y), "{name}");
        // No longer loner of a host species could stop over a free boulder (the longest first).
        let longer = s.fish.iter().enumerate().any(|(i, o)| i != c.host && o.school == 0 && [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly].contains(&o.species) && o.len > f.len && {
            let cx = Ctx::new(&w, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
            place::fits_any_boulder(&cx, o)
        });
        assert!(!longer, "{name}: a longer host was passed over");
    }
}

#[test]
fn the_baby_parent_is_a_loner_of_a_parent_species() {
    for (name, _, s) in with_kind(ResidentKind::Baby) {
        let b = s.scene.residents.baby.unwrap();
        let f = &s.fish[b.parent];
        assert!(f.school == 0 && f.species == b.species && (1..=2).contains(&b.count), "{name}");
        assert!([Species::Tang, Species::Butterfly, Species::Idol, Species::Parrot, Species::Puffer].contains(&f.species), "{name}");
    }
}
```

- [ ] **Step 2: run red.** Does not compile (`den_point`, `fits_any_boulder`, the constants); then the three tests fail
  with "placed in only 0 of 60 scenes" and the picker test with "Octopus in only 0 of 200 docked scenes".
- [ ] **Step 3: implement.** `src/sim/residents/place.rs`: the final `use` lines:
```rust
use super::timeline::{steps, windows, Leg, FIRST_STEP, LAST_STEP};
use super::{BabyPlan, Cleaner, Crawl, Den, Flounder, Ghost, Hermit, Lid, Move, Octopus, ResidentKind, Ring, Seahorses, Starfish};
use crate::calendar::Window;
use crate::geom::{RectMm, V2};
use crate::rng::{mix, Rng};
use crate::sim::floor_plan::FloorPlan;
use crate::sim::place::open_ground;
use crate::sim::reef::SAND_SKIRT;
use crate::sim::{Boulder, Fish, PieceKind, Plant, PlantKind, Scene, Species, SEGMENT_STEPS};
use crate::terrain::Terrain;
use crate::world::{World, ART_MM};
```
the lanes, after `const STARFISH_LANE ...;`:
```rust
const OCTOPUS_LANE: u64 = 0xF15B_0009;
const CLEANER_LANE: u64 = 0xF15B_000E;
const BABY_LANE: u64 = 0xF15B_000F;
```
the constants, after `MAX_LEGS`:
```rust
/// Octopus (spec 2.2). The wreck's hole: mm from the footprint centre (towards the stern, i.e. left when unflipped)
/// and above the ground at the centre, measured from `wreck.rs`'s hull walk (centroid of the `hole < 0.95` cells at
/// local cell (-4.7, -12.8), the anchor 2 rows under the ground). The chest's crack is this far above the ground.
const WRECK_HOLE: (f64, f64) = (-7.0, 16.0);
const CHEST_DEN_UP: f64 = 24.0;
const CRAWL_CHANCE: f64 = 0.5;
const CRAWL_SPEED: f64 = 6.0;
pub(super) const CRAWL_REACH: (f64, f64) = (40.0, 180.0);
/// The whole route keeps this far inside its screen's visible edges, mm.
const CRAWL_EDGE: f64 = 20.0;
const CRAWL_PAUSE: (f64, f64) = (10.0, 30.0);
pub(super) const CRAWL_MAX_SECS: f64 = 150.0;
/// A crawl needs a gap between peeks this much longer than itself, and starts this far into it, s.
const CRAWL_ROOM_SECS: f64 = 10.0;
const CRAWL_LEAD_SECS: f64 = 5.0;

/// Cleaner station (spec 2.7): the host stops this far over the boulder's top, its box grown this much; who can host.
const CLEAN_LIFT: f64 = 6.0;
const CLEAN_PAD: f64 = 4.0;
const HOSTS: [Species; 4] = [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly];
/// Baby fish (spec 2.8): who can be a parent.
const PARENTS: [Species; 5] = [Species::Tang, Species::Butterfly, Species::Idol, Species::Parrot, Species::Puffer];
```
remove the two temporary attributes (the comment line and `#[allow(dead_code)]` above `pub fish` in `Ctx`, and the
same two lines above `pub(super) enum Placed`):
```rust
    // Read by the cleaner and the baby (task 4).
    #[allow(dead_code)]
```
```rust
// Tasks 3 and 4 construct the other variants (the attribute goes in task 4).
#[allow(dead_code)]
```
the last dispatcher arms:
Replace:

```rust
        // Placed by task 4.
        ResidentKind::Octopus | ResidentKind::Cleaner | ResidentKind::Baby => None,
```

with:

```rust
        ResidentKind::Octopus => octopus(cx, claims),
        ResidentKind::Cleaner => cleaner(cx, claims),
        ResidentKind::Baby => baby(cx, claims),
```
and append:
```rust
/// The octopus's den in mm: the hole's middle or the chest's crack.
pub fn den_point(scene: &Scene, t: &Terrain, den: Den) -> Option<V2> {
    match den {
        Den::Wreck(i) => {
            let p = scene.pieces.get(i)?;
            let side = if p.flip { -1.0 } else { 1.0 };
            let x = p.x + side * WRECK_HOLE.0 * p.scale;
            Some(V2::new(x, t.ground(p.x) - WRECK_HOLE.1 * p.scale))
        }
        Den::Chest(i) => {
            let p = scene.pieces.get(i)?;
            Some(V2::new(p.x, t.ground(p.x) - CHEST_DEN_UP * p.scale))
        }
    }
}

fn octopus(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let wreck = cx.piece(PieceKind::Wreck).filter(|_| !claims.hole);
    let chest = cx.piece(PieceKind::Chest).filter(|_| !claims.chest);
    let mut rng = cx.rng(OCTOPUS_LANE);
    let den = match (wreck, chest) {
        (Some(w), Some(c)) => {
            if rng.f64() < 0.5 {
                Den::Wreck(w)
            } else {
                Den::Chest(c)
            }
        }
        (Some(w), None) => Den::Wreck(w),
        (None, Some(c)) => Den::Chest(c),
        (None, None) => return None,
    };
    let peeks = windows(&mut rng, (60.0, 180.0), (40.0, 90.0));
    let wants = rng.f64() < CRAWL_CHANCE;
    let pause = steps(rng.range(CRAWL_PAUSE.0, CRAWL_PAUSE.1));
    let crawl = if wants { crawl(cx, den, pause).and_then(|c| fit_crawl(c, &peeks)) } else { None };
    let claim = match den {
        Den::Wreck(_) => Claims { hole: true, ..Claims::default() },
        Den::Chest(_) => Claims { chest: true, ..Claims::default() },
    };
    Some((Placed::Octopus(Octopus { den, peeks, crawl }), claim))
}

/// The crawl from the den to the nearest rock 40-180 mm beyond either end of the den's piece and back, its legs
/// starting at step 0; None when no rock qualifies or it would last over 150 s.
fn crawl(cx: &Ctx, den: Den, pause: u64) -> Option<Crawl> {
    let t = cx.terrain;
    let i = match den {
        Den::Wreck(i) | Den::Chest(i) => i,
    };
    let piece = cx.scene.pieces.get(i)?;
    let start = den_point(cx.scene, t, den)?;
    let exit = on_ground(t, start.x);
    let (a, b) = piece.span();
    let s = cx.screen_of(a, b)?;
    let v = cx.world.screens.get(s)?.visible;
    // (route length, edge x, target flank x)
    let mut best: Option<(f64, f64, f64)> = None;
    for dir in [-1.0, 1.0] {
        let edge = if dir < 0.0 { a } else { b };
        let flanks = cx.scene.boulders.iter().map(|r| r.x - dir * r.rx).chain(cx.scene.corals.iter().map(|c| {
            let bd = c.bounds();
            if dir < 0.0 { c.x + bd.right } else { c.x - bd.left }
        }));
        for flank in flanks {
            let d = (flank - edge) * dir;
            if !(CRAWL_REACH.0..=CRAWL_REACH.1).contains(&d) {
                continue;
            }
            let (lo, hi) = (edge.min(flank), edge.max(flank));
            let inside = lo.min(start.x) >= v.x + CRAWL_EDGE && hi.max(start.x) <= v.right() - CRAWL_EDGE;
            let one_floor = cx.screen_of(lo, hi) == Some(s);
            let no_cliff = !t.cliffs().iter().any(|c| c.x > lo && c.x < hi);
            let no_piece = cx.scene.pieces.iter().enumerate().all(|(k, p)| k == i || p.span().1 <= lo || p.span().0 >= hi);
            let len = (start.y - exit.y).abs() + (edge - exit.x).abs() + d;
            if inside && one_floor && no_cliff && no_piece && best.is_none_or(|(l, _, _)| len < l) {
                best = Some((len, edge, flank));
            }
        }
    }
    let (_, edge, flank) = best?;
    let (e, f) = (on_ground(t, edge), on_ground(t, flank));
    let mut legs = Vec::new();
    let mut at = 0u64;
    for (from, to) in [(start, exit), (exit, e), (e, f)] {
        let l = Leg::walk(at, from, to, CRAWL_SPEED);
        at = l.end_step;
        legs.push(l);
    }
    let p = Leg::pause(at, f, pause);
    at = p.end_step;
    legs.push(p);
    for (from, to) in [(f, e), (e, exit), (exit, start)] {
        let l = Leg::walk(at, from, to, CRAWL_SPEED);
        at = l.end_step;
        legs.push(l);
    }
    (at <= steps(CRAWL_MAX_SECS)).then_some(Crawl { exit, target_x: flank, legs })
}

/// Moves a crawl (legs from step 0) into the first gap between peeks (or before the first, or after the last) that is
/// at least its length plus 10 s, starting 5 s into the gap; None when no gap is long enough.
fn fit_crawl(mut c: Crawl, peeks: &[Window]) -> Option<Crawl> {
    let len = c.legs.last()?.end_step;
    let mut gaps = Vec::new();
    let mut from = FIRST_STEP;
    for w in peeks {
        gaps.push((from, w.start_step));
        from = w.end_step;
    }
    gaps.push((from, LAST_STEP));
    let (g0, _) = gaps.into_iter().find(|&(a, b)| b.saturating_sub(a) >= len + steps(CRAWL_ROOM_SECS))?;
    let by = g0 + steps(CRAWL_LEAD_SECS);
    c.legs = c.legs.into_iter().map(|l| l.shifted(by)).collect();
    Some(c)
}

/// Height of a fish's body, mm.
fn body_h(f: &Fish) -> f64 {
    let sp = f.species.spec();
    sp.height * ART_MM * f.len / sp.len()
}

/// Where a host of `f`'s size stops over boulder `b` on screen `s`, if its box is open water inside that screen.
fn stop_point(cx: &Ctx, b: &Boulder, s: usize, f: &Fish) -> Option<V2> {
    let v = cx.world.screens.get(s)?.visible;
    let h = body_h(f);
    let stop = V2::new(b.x, b.base_y(cx.terrain) - b.ry - CLEAN_LIFT - h / 2.0);
    let r = RectMm { x: stop.x - f.len / 2.0 - CLEAN_PAD, y: stop.y - h / 2.0 - CLEAN_PAD, w: f.len + 2.0 * CLEAN_PAD, h: h + 2.0 * CLEAN_PAD };
    let inside = r.x >= v.x && r.right() <= v.right() && r.y >= v.y && r.bottom() <= v.bottom();
    let open = (0..=4).all(|i| (0..=4).all(|j| !cx.terrain.solid(r.x + r.w * f64::from(i) / 4.0, r.y + r.h * f64::from(j) / 4.0)));
    (inside && open && f.home.contains(stop)).then_some(stop)
}

/// Boulders (not claimed) the host `f` could stop over: (boulder, stop point).
fn host_fits(cx: &Ctx, claims: &Claims, f: &Fish) -> Vec<(usize, V2)> {
    let rocks = cx.scene.boulders.iter().enumerate().filter(|(i, _)| !claims.boulders.contains(i));
    rocks.filter_map(|(i, b)| Some((i, stop_point(cx, b, cx.boulder_screen(b, 0.0)?, f)?))).collect()
}

/// Could `f` stop over any boulder of the scene (no claims)? For the longest-first test.
#[cfg(test)]
pub(super) fn fits_any_boulder(cx: &Ctx, f: &Fish) -> bool {
    !host_fits(cx, &Claims::default(), f).is_empty()
}

fn cleaner(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let mut hosts: Vec<usize> = (0..cx.fish.len()).filter(|i| !claims.fish.contains(i)).filter(|&i| cx.fish[i].school == 0 && HOSTS.contains(&cx.fish[i].species)).collect();
    hosts.sort_by(|&a, &b| cx.fish[b].len.total_cmp(&cx.fish[a].len).then(a.cmp(&b)));
    for host in hosts {
        let f = &cx.fish[host];
        let fits = host_fits(cx, claims, f);
        if fits.is_empty() {
            continue;
        }
        let mut rng = cx.rng(CLEANER_LANE);
        let (boulder, stop) = fits[index(&mut rng, fits.len())];
        let visits = windows(&mut rng, (360.0, 720.0), (20.0, 20.0));
        let c = Cleaner { boulder, stop, host, species: f.species, visits };
        return Some((Placed::Cleaner(c), Claims { boulders: vec![boulder], fish: vec![host], ..Claims::default() }));
    }
    None
}

fn baby(cx: &Ctx, claims: &Claims) -> Option<(Placed, Claims)> {
    let cands: Vec<usize> = (0..cx.fish.len()).filter(|i| !claims.fish.contains(i)).filter(|&i| cx.fish[i].school == 0 && PARENTS.contains(&cx.fish[i].species)).collect();
    if cands.is_empty() {
        return None;
    }
    let mut rng = cx.rng(BABY_LANE);
    let parent = cands[index(&mut rng, cands.len())];
    let count = 1 + u8::from(rng.f64() < 0.5);
    let b = BabyPlan { parent, species: cx.fish[parent].species, count };
    Some((Placed::Baby(b), Claims { fish: vec![parent], ..Claims::default() }))
}
```
In `src/sim/residents/mod.rs`, export the den point (phase 03 draws the eyes there):
```rust
pub use place::den_point;
```

- [ ] **Step 4: run.** `cargo test residents` green (it prints the docked counts; expect about flounder 11, octopus 58,
  starfish 51, seahorses 74, lid 55, hermit 9, cleaner 65, baby 68, ghost 36, ring 55), then the full `cargo test`.
- [ ] **Step 5: commit** `feat(sim): octopus, cleaner station and baby fish placement`.


### Task 5: `--resident`, `--no-residents` and `fishlock residents`

**Files:** modify `src/cli.rs`, `src/main.rs`, `tests/cross_process.rs`.

- [ ] **Step 1: failing tests.** In `src/cli.rs`'s tests module, before `fn unknown_fixture_is_an_error`:
```rust
    #[test]
    fn residents_flags_are_checked_and_documented() {
        assert_eq!(parse_picks(&a(&[])).unwrap(), Picks::default());
        let p = parse_picks(&a(&["--resident", "ghost", "--resident", "starfish", "--resident", "ghost"])).unwrap();
        assert_eq!(p, Picks { mode: Mode::On, force: vec![ResidentKind::Starfish, ResidentKind::Ghost] });
        assert_eq!(parse_picks(&a(&["--no-residents"])).unwrap().mode, Mode::Off);
        for bad in [&["--resident", "shark"][..], &["--resident"], &["--resident", "--seed", "1"], &["--no-residents", "--resident", "ghost"]] {
            assert!(parse_picks(&a(bad)).is_err(), "{bad:?}");
        }
        let e = parse_picks(&a(&["--resident", "shark"])).unwrap_err();
        assert!(e.to_string().contains("flounder, octopus, starfish, seahorses, lid, hermit, cleaner, baby, ghost, ring"), "{e}");
        let out = std::env::temp_dir().join(format!("fishlock-cli-res-{}", std::process::id())).display().to_string();
        let run = |extra: &[&str]| {
            let mut v = vec!["--fixture", "tiny", "--secs", "0", "--out", out.as_str()];
            v.extend_from_slice(extra);
            render_png(&a(&v))
        };
        assert!(run(&["--resident", "seahorses"]).is_ok());
        assert!(run(&["--no-residents"]).is_ok());
        assert!(run(&["--resident", "ghost", "--visitor", "whale"]).is_err());
        assert!(run(&["--no-residents", "--visitor", "turtle"]).is_err());
        assert!(state_hash(&a(&["--fixture", "tiny", "--seed", "1", "--step", "0", "--resident", "nope"])).is_err());
        assert!(residents(&a(&["--fixture", "tiny", "--no-residents"])).is_err());
        assert!(residents(&a(&["--fixture", "tiny", "--seed", "3", "--segment", "2", "--resident", "lid"])).is_ok());
        assert!(USAGE.contains("--resident NAME]... [--no-residents]") && USAGE.contains("fishlock residents [--fixture NAME] [--seed N] [--segment K] [--resident NAME]..."));
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn the_residents_report_lists_every_resident_and_its_windows() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let world = World::build(&m, &c);
        let picks = Picks { mode: Mode::On, force: ResidentKind::ALL.to_vec() };
        let sim = (0..20u64).map(|s| Sim::with_residents(world.clone(), s, 0, crate::calendar::LocalClock::none(), picks.clone())).find(|s| s.state.scene.residents.kinds().len() >= 8).expect("a scene with 8 kinds");
        let text = residents_text(&sim.state, 1, 0);
        let picked = text.lines().find_map(|l| l.strip_prefix("picked: ")).expect("a picked line");
        for k in sim.state.scene.residents.kinds() {
            assert!(picked.split(' ').any(|w| w == k.name()), "{text}");
            assert!(text.lines().any(|l| l.starts_with(&format!("{} ", k.name()))), "{k:?} has no line: {text}");
        }
        let g = sim.state.scene.residents.ghost.as_ref().map(|g| g.glows[0]);
        if let Some(w) = g {
            assert!(text.contains(&format!("{:.1}-{:.1}", w.start_step as f64 / 30.0, w.end_step as f64 / 30.0)), "{text}");
        }
        let empty = Sim::with_residents(world, 1, 0, crate::calendar::LocalClock::none(), Picks { mode: Mode::Off, force: Vec::new() });
        assert!(residents_text(&empty.state, 1, 0).contains("picked: (none)"));
    }
```
In `tests/cross_process.rs`, before `two_processes_compute_the_same_state`:
```rust
fn hash_of(fixture: &str, step: &str, extra: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_fishlock"))
        .args(["state-hash", "--fixture", fixture, "--seed", "7", "--step", step])
        .args(extra)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// `--no-residents` is the tank of before the residents in another process: the hashes the installed phase-04
/// binary (HEAD 39cba27) printed for seed 7.
#[test]
fn no_residents_is_the_old_tank_in_another_process() {
    for (fixture, step, want) in [
        ("docked", "900", "30a13453905b3b58"),
        ("docked", "30000", "be989dcbbacf6294"),
        ("row3", "900", "d1eafc27e6ee9d29"),
        ("row3", "30000", "1d6adf01b8105c52"),
        ("mobile", "900", "30962c581397b170"),
        ("mobile", "30000", "769bbe78f5a1baaf"),
    ] {
        assert_eq!(hash_of(fixture, step, &["--no-residents"]), want, "{fixture} step {step}");
    }
    // Seed 7 on docked picks a starfish, a cleaner and a ghost: they are in the state.
    assert_ne!(hash_of("docked", "900", &[]), "30a13453905b3b58");
    let forced = hash_of("docked", "900", &["--resident", "seahorses", "--resident", "octopus"]);
    assert_eq!(forced, hash_of("docked", "900", &["--resident", "seahorses", "--resident", "octopus"]));
    assert_ne!(forced, hash_of("docked", "900", &[]));
}

/// A forced kind the scene cannot hold (`tiny` has no wreck, so no ghost) is named on stderr by render-png and
/// state-hash, as by `fishlock residents`; state-hash's stdout stays just the hash. A kind it holds says nothing.
#[test]
fn a_forced_resident_the_scene_cannot_hold_is_named_on_stderr() {
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_fishlock")).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stderr));
        (String::from_utf8(out.stdout).unwrap(), String::from_utf8(out.stderr).unwrap())
    };
    let line = "residents: this scene cannot hold ghost\n";
    let (stdout, stderr) = run(&["state-hash", "--fixture", "tiny", "--seed", "1", "--step", "0", "--resident", "ghost"]);
    assert_eq!(stderr, line);
    assert!(stdout.len() == 17 && stdout.ends_with('\n') && stdout[..16].chars().all(|c| c.is_ascii_hexdigit()), "{stdout:?}");
    let dir = std::env::temp_dir().join(format!("fishlock-xproc-res-{}", std::process::id()));
    let (_, stderr) = run(&["render-png", "--fixture", "tiny", "--seed", "1", "--secs", "0", "--resident", "ghost", "--out", dir.to_str().unwrap()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(stderr, line);
    let (_, stderr) = run(&["residents", "--fixture", "tiny", "--seed", "1", "--resident", "ghost"]);
    assert_eq!(stderr, line);
    let (_, stderr) = run(&["state-hash", "--fixture", "docked", "--seed", "1", "--step", "0", "--resident", "ghost"]);
    assert_eq!(stderr, "");
}
```

- [ ] **Step 2: run red.** `cargo test cli::` does not compile (`parse_picks`, `residents`, `residents_text`).
- [ ] **Step 3: implement.** `src/cli.rs` imports:
Replace:

```rust
use crate::sim::{Sim, VisitorKind, STEP_HZ};
```

with:

```rust
use crate::sim::{Mode, Picks, ResidentKind, Sim, State, VisitorKind, SEGMENT_STEPS, STEP_HZ};
```
USAGE, the render-png entry:
Replace:

```rust
  fishlock render-png [--fixture NAME] [--seed N] [--secs S] [--hour H] [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--renderer pixel|calibrate] [--visitor whale|turtle [--progress P]] [--out DIR]
      --now sets the local time at step 0: calendar events follow it, and the light unless --hour is given
      --dates reads birthdays from PATH (dates.toml format); without it no dates file is read
      --visitor forces a whale or a turtle across the tank, at P (0..1, default 0.5) of its crossing
```

with:

```rust
  fishlock render-png [--fixture NAME] [--seed N] [--secs S] [--hour H] [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--resident NAME]... [--no-residents] [--renderer pixel|calibrate] [--visitor whale|turtle [--progress P]] [--out DIR]
      --now sets the local time at step 0: calendar events follow it, and the light unless --hour is given
      --dates reads birthdays from PATH (dates.toml format); without it no dates file is read
      --resident puts a hidden resident in the scene when it can hold one (repeatable): flounder, octopus, starfish,
        seahorses, lid, hermit, cleaner, baby, ghost, ring; --no-residents draws the tank without any
      --visitor forces a whale or a turtle across the tank, at P (0..1, default 0.5) of its crossing
```
and the state-hash entry plus the new command:
Replace:

```rust
  fishlock state-hash --fixture NAME --seed N --step S [--now YYYY-MM-DDTHH:MM [--dates PATH]]
```

with:

```rust
  fishlock state-hash --fixture NAME --seed N --step S [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--resident NAME]... [--no-residents]
  fishlock residents [--fixture NAME] [--seed N] [--segment K] [--resident NAME]...   a scene's hidden residents and when each acts (safe to run)
```
A repeatable-flag reader, before `fn parse_opt`:
```rust
/// Every value of a repeatable `--name VALUE`, in order; an error if any occurrence has no value.
pub fn opts(args: &[String], name: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (i, a) in args.iter().enumerate() {
        if a == name {
            match args.get(i + 1) {
                Some(v) if !v.starts_with("--") => out.push(v.clone()),
                _ => return Err(anyhow!("{name} needs a value")),
            }
        }
    }
    Ok(out)
}
```
The picks parser and the one stderr line for a forced kind the scene cannot hold, before `fn layout`:
```rust
/// `--resident NAME` (repeatable) and `--no-residents`: how the scenes pick their hidden residents. They refuse each
/// other; a name given twice counts once.
fn parse_picks(args: &[String]) -> Result<Picks> {
    let off = args.iter().any(|a| a == "--no-residents");
    let mut force = Vec::new();
    for name in opts(args, "--resident")? {
        let k = ResidentKind::parse(&name).ok_or_else(|| anyhow!("--resident {name}: must be one of {}", ResidentKind::ALL.map(|k| k.name()).join(", ")))?;
        force.push(k);
    }
    force.sort();
    force.dedup();
    if off && !force.is_empty() {
        return Err(anyhow!("--resident with --no-residents: use one or the other"));
    }
    Ok(Picks { mode: if off { Mode::Off } else { Mode::On }, force })
}

/// One stderr line per forced kind the scene could not hold (render-png, state-hash and residents say the same).
fn warn_unplaced(picks: &Picks, state: &State) {
    for k in picks.force.iter().filter(|&&k| !state.scene.residents.has(k)) {
        eprintln!("residents: this scene cannot hold {}", k.name());
    }
}
```
`render_png`: refuse the flags with `--visitor`, build the sim with the picks and name what it could not hold:
Replace:

```rust
    if clock.is_some() && visitor.is_some() {
        return Err(anyhow!("--now with --visitor: --visitor draws without the calendar"));
    }
```

with:

```rust
    if clock.is_some() && visitor.is_some() {
        return Err(anyhow!("--now with --visitor: --visitor draws without the calendar"));
    }
    let picks = parse_picks(args)?;
    if visitor.is_some() && picks != Picks::default() {
        return Err(anyhow!("--resident or --no-residents with --visitor: --visitor draws the scene's own residents"));
    }
```
Replace:

```rust
        None => Sim::with_clock(world.clone(), seed, step, clock.unwrap_or_default()),
    };
```

with:

```rust
        None => Sim::with_residents(world.clone(), seed, step, clock.unwrap_or_default(), picks.clone()),
    };
    warn_unplaced(&picks, &sim.state);
```
`state_hash` (the warning goes to stderr, stdout stays just the hash) and the new command after it:
Replace:

```rust
    let clock = parse_clock(args)?.unwrap_or_default();
    println!(
        "{:016x}",
        Sim::with_clock(World::build(&m, &c), seed, step, clock).state.hash()
    );
    Ok(())
}
```

with:

```rust
    let clock = parse_clock(args)?.unwrap_or_default();
    let picks = parse_picks(args)?;
    let sim = Sim::with_residents(World::build(&m, &c), seed, step, clock, picks.clone());
    warn_unplaced(&picks, &sim.state);
    println!("{:016x}", sim.state.hash());
    Ok(())
}

/// `fishlock residents`: the hidden residents a scene picks and every behaviour window, so a by-eye check knows which
/// `--secs` to render. Builds one scene; touches no display when `--fixture` is given.
pub fn residents(args: &[String]) -> Result<()> {
    let seed: u64 = parse_opt(args, "--seed")?.unwrap_or(7);
    let segment: u64 = parse_opt(args, "--segment")?.unwrap_or(0);
    let picks = parse_picks(args)?;
    if picks.mode == Mode::Off {
        return Err(anyhow!("--no-residents: there would be nothing to list"));
    }
    let (monitors, cfg) = layout(args)?;
    let world = World::build(&monitors, &cfg);
    let sim = Sim::with_residents(world, seed, segment.saturating_mul(SEGMENT_STEPS), crate::calendar::LocalClock::none(), picks.clone());
    warn_unplaced(&picks, &sim.state);
    print!("{}", residents_text(&sim.state, seed, segment));
    Ok(())
}

/// The `residents` report: one line per resident, times in seconds from the segment's start.
fn residents_text(state: &State, seed: u64, segment: u64) -> String {
    use crate::calendar::Window;
    use crate::sim::residents::Den;
    use std::fmt::Write as _;
    let secs = |step: u64| step as f64 / STEP_HZ as f64;
    let spans = |ws: &[Window]| ws.iter().map(|w| format!("{:.1}-{:.1}", secs(w.start_step), secs(w.end_step))).collect::<Vec<_>>().join(" ");
    let r = &state.scene.residents;
    let mut o = String::new();
    let _ = writeln!(o, "# seed {seed} segment {segment}: times are seconds from the segment's start (render-png --secs = 1800 x segment + time)");
    let kinds: Vec<&str> = r.kinds().into_iter().map(ResidentKind::name).collect();
    let _ = writeln!(o, "picked: {}", if kinds.is_empty() { "(none)".to_string() } else { kinds.join(" ") });
    if let Some(f) = &r.flounder {
        let spots: Vec<String> = f.spots.iter().map(|x| format!("{x:.1}")).collect();
        let moves: Vec<String> = f.moves.iter().map(|m| format!("{:.1}", secs(m.start_step))).collect();
        let _ = writeln!(o, "flounder spots {} moves {} (3 s each)", spots.join(" "), moves.join(" "));
    }
    if let Some(c) = &r.octopus {
        let den = match c.den {
            Den::Wreck(i) => format!("wreck {i}"),
            Den::Chest(i) => format!("chest {i}"),
        };
        let crawl = match &c.crawl {
            Some(k) => format!(" crawl {:.1}-{:.1} to x {:.1}", secs(k.legs.first().map_or(0, |l| l.start_step)), secs(k.legs.last().map_or(0, |l| l.end_step)), k.target_x),
            None => String::new(),
        };
        let _ = writeln!(o, "octopus den {den} peeks {}{crawl}", spans(&c.peeks));
    }
    if let Some(s) = &r.starfish {
        let _ = writeln!(o, "starfish boulder {} from the {} (crosses its top over the whole segment)", s.boulder, if s.from_left { "left" } else { "right" });
    }
    if let Some(s) = &r.seahorses {
        let _ = writeln!(o, "seahorses plant {} at {:.2} turns {}", s.plant, s.at, spans(&s.turns));
    }
    if let Some(l) = &r.lid {
        let _ = writeln!(o, "lid piece {} burps {}", l.piece, spans(&l.burps));
    }
    if let Some(h) = &r.hermit {
        let swap = h.swap.map_or(String::new(), |s| format!(" swap {:.1}-{:.1}", secs(s), secs(s + 6 * STEP_HZ)));
        let _ = writeln!(o, "hermit range {:.1}-{:.1} spare shell {:.1}{swap}", h.x0, h.x1, h.spare_x);
    }
    if let Some(c) = &r.cleaner {
        let _ = writeln!(o, "cleaner boulder {} host {} ({:?}) visits {}", c.boulder, c.host, c.species, spans(&c.visits));
    }
    if let Some(b) = &r.baby {
        let _ = writeln!(o, "baby parent {} ({:?}) count {}", b.parent, b.species, b.count);
    }
    if let Some(g) = &r.ghost {
        let _ = writeln!(o, "ghost piece {} glows {} (only at night: --hour 23)", g.piece, spans(&g.glows));
    }
    if let Some(g) = &r.ring {
        let _ = writeln!(o, "ring vent {} rings {}", g.vent, spans(&g.rings));
    }
    o
}
```
`src/main.rs`, after the state-hash line:
Replace:

```rust
        Some("state-hash") => cli::state_hash(&args[1..]),
```

with:

```rust
        Some("state-hash") => cli::state_hash(&args[1..]),
        Some("residents") => cli::residents(&args[1..]),
```

- [ ] **Step 4: run.** `cargo test cli::` and `cargo test --test cross_process` green; full `cargo test`. Try it:
  `cargo run --release -- residents --fixture docked --seed 1 --resident starfish --resident seahorses --resident ghost`
  prints `picked: starfish seahorses ghost` and `ghost piece 1 glows 357.3-384.5 919.1-943.6 1576.4-1604.3 ...`;
  `--fixture docked --seed 6 --resident ghost` prints `residents: this scene cannot hold ghost` on stderr, and so do
  `render-png` and `state-hash` with the same flags (`a_forced_resident_the_scene_cannot_hold_is_named_on_stderr`).
- [ ] **Step 5: commit** `feat(cli): --resident, --no-residents and fishlock residents`.


### Task 6: The ghost light

**Files:** create `src/render/pixel/residents/{mod,ghost,tests}.rs`; modify `src/render/pixel/mod.rs`,
`src/render/pixel/props/wreck.rs`, `src/render/pixel/elevens.rs`.

The porthole cells are walked once per process; that cache moves from `elevens.rs` to `wreck::glass()` so the ghost and
11:11 share it. Pixels do not change (seed 7's ghost is not in a window at step 900; `pixel.txt` stays).

- [ ] **Step 1: failing tests.** Create `src/render/pixel/residents/tests.rs`:
```rust
use super::ghost::level;
use super::*;
use crate::calendar::{LocalClock, Window};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::render::pixel::props::wreck;
use crate::render::pixel::PixelRenderer;
use crate::render::{Framebuffer, Renderer};
use crate::sim::{Picks, ResidentKind, Sim, STEP_HZ};
use crate::world::World;
use std::sync::Arc;

/// Seed 1 on `docked` holds all three drawn kinds when they are forced (`fishlock residents --fixture docked --seed 1
/// --resident starfish --resident seahorses --resident ghost`): ghost windows 357.3-384.5 s, 919.1-943.6 s, 1576.4-1604.3 s.
const SEED: u64 = 1;

const NIGHT: f64 = 23.0;

fn drawn_kinds() -> Picks {
    Picks { force: vec![ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost], ..Picks::default() }
}

fn sim_at(world: &World, step: u64) -> Sim {
    Sim::with_residents(world.clone(), SEED, step, LocalClock::none(), drawn_kinds())
}

#[test]
fn the_ghost_light_fades_in_flickers_once_and_fades_out() {
    let w = Window { start_step: 1000, end_step: 1600 };
    let glows = [w];
    assert_eq!(level(&glows, 999), 0.0);
    assert_eq!(level(&glows, 1600), 0.0);
    let thirds = |s: u64| (level(&glows, s) * 3.0).round() as i32;
    assert_eq!([thirds(1000), thirds(1014), thirds(1015), thirds(1029), thirds(1030)], [1, 1, 2, 2, 3]);
    assert_eq!([thirds(1599), thirds(1585), thirds(1584), thirds(1570), thirds(1569)], [1, 1, 2, 2, 3]);
    let dark: Vec<u64> = (1030..1570).filter(|&s| level(&glows, s) == 0.0).collect();
    assert_eq!(dark.len(), 3, "one flicker of 3 steps: {dark:?}");
    assert!(dark.windows(2).all(|p| p[1] == p[0] + 1));
    assert!(dark[0] >= 1000 + 600 * 40 / 100 && dark[2] < 1000 + 600 * 71 / 100, "{dark:?}");
    // Every level is 0, 1/3, 2/3 or 1, and it changes 8 times over the window.
    let changes = (999..1601).collect::<Vec<u64>>().windows(2).filter(|p| level(&glows, p[0]) != level(&glows, p[1])).count();
    assert_eq!(changes, 8);
}

#[test]
fn the_ghost_porthole_is_a_whole_glass_in_the_hulls_middle() {
    let cells = wreck::glass().get(GHOST_PORTHOLE).cloned().unwrap_or_default();
    assert!(cells.len() >= 12, "porthole {GHOST_PORTHOLE} has {} glass cells", cells.len());
    let n = cells.len() as i32;
    let (sx, sy) = cells.iter().fold((0, 0), |a, c| (a.0 + c.0, a.1 + c.1));
    // Local cells: x from the footprint's centre, y up from the anchor row. The hull's middle half, above the sand.
    assert!((sx / n).abs() <= 60 && sy / n < -10, "centroid ({}, {})", sx / n, sy / n);
}

#[test]
fn the_ghost_draws_at_night_and_nothing_by_day_or_during_eleven_eleven() {
    let world = world_of("docked");
    let on = sim_at(&world, 370 * STEP_HZ).state;
    let p = on.scene.pieces[on.scene.residents.ghost.as_ref().expect("a ghost").piece];
    let mut no_ghost = on.clone();
    let mut scene = (*no_ghost.scene).clone();
    scene.residents.ghost = None;
    no_ghost.scene = Arc::new(scene.clone());
    let mut elevens = on.clone();
    scene.residents.ghost = on.scene.residents.ghost.clone();
    scene.events.elevens = vec![Window { start_step: 0, end_step: crate::sim::SEGMENT_STEPS }];
    elevens.scene = Arc::new(scene.clone());
    scene.residents.ghost = None;
    let mut elevens_no_ghost = on.clone();
    elevens_no_ghost.scene = Arc::new(scene);
    let mut wreck_screens = 0;
    for i in 0..world.screens.len() {
        assert!(differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &no_ghost, 12.0)).is_empty(), "screen {i}: a ghost by day");
        assert!(differing(&canvas(&world, i, &elevens, NIGHT), &canvas(&world, i, &elevens_no_ghost, NIGHT)).is_empty(), "screen {i}: a ghost at 11:11");
        // The same step at night, no 11:11: the ghost draws on the wreck's screen (so the two checks above can fail).
        if with_env(&on, &vp_of(&world, i), |_, e| e.sees(p.x, p.footprint().0 / 2.0 + 10.0)) {
            wreck_screens += 1;
            assert!(!differing(&canvas(&world, i, &on, NIGHT), &canvas(&world, i, &no_ghost, NIGHT)).is_empty(), "screen {i}: no ghost at night");
        }
    }
    assert_eq!(wreck_screens, 1, "the wreck is on one screen");
}

/// Incremental frames equal a full redraw where `range`s start and end, on every screen `sees` says shows the resident.
fn incremental_equals_full(world: &World, hour: f64, ranges: &[(u64, u64)], sees: impl Fn(&Env) -> bool) -> usize {
    let first = sim_at(world, 0);
    let mut checked = 0;
    for i in 0..world.screens.len() {
        let vp = vp_of(world, i);
        if !with_env(&first.state, &vp, |_, e| sees(e)) {
            continue;
        }
        let mut inc = PixelRenderer::default();
        inc.prepare(world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        for &(a, b) in ranges {
            let mut sim = sim_at(world, a);
            for step in a..b {
                sim.advance_to(step);
                inc.draw(&sim.state, hour, &mut fb);
            }
            let mut fresh = PixelRenderer::default();
            fresh.prepare(world, &vp);
            let mut fb2 = Framebuffer::new(vp.w, vp.h);
            fresh.draw(&sim.state, hour, &mut fb2);
            assert!(fb == fb2, "screen {i}: incremental != full at step {}", b - 1);
            checked += 1;
        }
    }
    checked
}

#[test]
fn incremental_equals_full_through_the_ghost_light() {
    let world = world_of("docked");
    let first = sim_at(&world, 0);
    let ghost = first.state.scene.residents.ghost.clone().expect("a ghost");
    let w = ghost.glows[0];
    let flicker = (w.start_step..w.end_step).find(|&s| s > w.start_step + 45 && level(&ghost.glows, s) == 0.0).expect("a flicker");
    let p = first.state.scene.pieces[ghost.piece];
    let ranges = [(w.start_step - 3, w.start_step + 50), (flicker - 3, flicker + 6), (w.end_step - 50, w.end_step + 3)];
    assert_eq!(incremental_equals_full(&world, NIGHT, &ranges, |e| e.sees(p.x, p.footprint().0 / 2.0 + 10.0)), 3, "the wreck is on one screen");
}
```

- [ ] **Step 2: run red** (`cargo test residents` does not compile: no `render::pixel::residents`).
- [ ] **Step 3: shared porthole cells.** `src/render/pixel/props/wreck.rs`, before `pub fn portholes`:
```rust
/// `portholes()`, walked once per process: the hull is the same for every wreck and the walk is costly.
pub fn glass() -> &'static [Vec<(i32, i32)>; 4] {
    static ALL: std::sync::OnceLock<[Vec<(i32, i32)>; 4]> = std::sync::OnceLock::new();
    ALL.get_or_init(portholes)
}
```
`src/render/pixel/elevens.rs` uses it:
Replace:

```rust
    // The hull walk is the same for every wreck and costly: once per process.
    static ALL: OnceLock<[Vec<(i32, i32)>; 4]> = OnceLock::new();
    let all = ALL.get_or_init(wreck::portholes);
```

with:

```rust
    let all = wreck::glass();
```
Replace:

```rust
use std::sync::{Mutex, OnceLock};
```

with:

```rust
use std::sync::Mutex;
```
- [ ] **Step 4: the ghost.** Create `src/render/pixel/residents/ghost.rs`:
```rust
//! Ghost light (spec 2.9): at night one porthole of the wreck glows pale green-white for 15-30 s now and
//! then, fading in and out in three levels with one flicker, self-lit (not by depth).
use super::{elevens_on, hex, Canvas, Env, State};
use crate::calendar::Window;
use crate::render::pixel::props::{anchor, place, wreck};
use crate::rng::mix;
use crate::sim::{Piece, PieceKind};

/// The porthole that glows, an index into `wreck::portholes()`: number 2 is a whole disc of glass (14 cells), inside
/// the hull's middle (no kelp in front) and about 31 cells from the centroid of the hole the octopus peeks from, so
/// the radius-5 halo never reaches its eyes (measured, phase 01).
pub(in crate::render::pixel) const GHOST_PORTHOLE: usize = 2;
const GHOST: u32 = 0xc8ffe0;
/// Halo radius in cells and strength at full level.
const HALO: (i32, f64) = (5, 0.45);
/// Below this night amount nothing is drawn.
const NIGHT_MIN: f32 = 0.5;
/// Fade in and out over 1.5 s each, in this many levels.
const FADE_STEPS: u64 = 45;
const LEVELS: u64 = 3;
/// The flicker: off for 3 steps, starting 40-70% through the window.
const FLICKER: u64 = 3;
const FLICKER_KEY: u64 = 0x6057_F11C;

/// The light's level at `step` (0, 1/3, 2/3 or 1): a pure function of the windows.
pub(super) fn level(glows: &[Window], step: u64) -> f64 {
    let Some(w) = glows.iter().find(|w| w.contains(step)) else { return 0.0 };
    let len = w.end_step - w.start_step;
    let flicker = w.start_step + len * (40 + mix(w.start_step, FLICKER_KEY) % 31) / 100;
    if (flicker..flicker + FLICKER).contains(&step) {
        return 0.0;
    }
    let up = ((step - w.start_step) * LEVELS / FADE_STEPS + 1).min(LEVELS);
    let down = ((w.end_step - 1 - step) * LEVELS / FADE_STEPS + 1).min(LEVELS);
    up.min(down) as f64 / LEVELS as f64
}

/// The wreck and the level, when the light is on and this screen sees it.
fn lit<'a>(e: &Env, state: &'a State) -> Option<(&'a Piece, f64)> {
    let g = state.scene.residents.ghost.as_ref()?;
    if e.light.night < NIGHT_MIN || elevens_on(state) {
        return None;
    }
    let p = state.scene.pieces.get(g.piece).filter(|p| p.kind == PieceKind::Wreck)?;
    if !e.sees(p.x, p.footprint().0 / 2.0 + 10.0) {
        return None;
    }
    let k = level(&g.glows, state.local_step);
    (k > 0.0).then_some((p, k))
}

fn cells<'a>(e: &Env, p: &'a Piece) -> impl Iterator<Item = (i32, i32)> + 'a {
    let (ax, ay) = anchor(e.f, e.terrain, p);
    wreck::glass().get(GHOST_PORTHOLE).into_iter().flatten().map(move |&cell| place(ax, ay, p.flip, cell))
}

/// The glass, blended towards the ghost's colour by the level.
pub(super) fn glass(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, k)) = lit(e, state) else { return };
    for (x, y) in cells(e, p) {
        c.blend(x, y, hex(GHOST), k as f32);
    }
}

/// The halo round the glass's centre.
pub(super) fn halo(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, k)) = lit(e, state) else { return };
    let v: Vec<(i32, i32)> = cells(e, p).collect();
    if v.is_empty() {
        return;
    }
    let n = v.len() as i32;
    let (sx, sy) = v.iter().fold((0, 0), |a, &(x, y)| (a.0 + x, a.1 + y));
    c.glow(sx.div_euclid(n), sy.div_euclid(n), HALO.0, hex(GHOST), HALO.1 * k);
}
```
and `src/render/pixel/residents/mod.rs` (task 7 replaces it with the full version):
```rust
//! The hidden residents on the canvas (spec 2026-12-19-hidden-residents). Every position comes from the
//! scene's plan and the step, so an incremental frame equals a full redraw. Hooks slot into `compose`'s order
//! (spec 3.1); later tasks and phases add the others.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::Env;
use crate::sim::State;

mod ghost;

#[cfg(test)]
use ghost::GHOST_PORTHOLE;

/// Right after `elevens::details`: the ghost's glass (fish and plants pass in front of it).
pub(super) fn after_details(c: &mut Canvas, e: &Env, state: &State) {
    ghost::glass(c, e, state);
}

/// With the other halos, last: the ghost light's halo.
pub(super) fn after_halos(c: &mut Canvas, e: &Env, state: &State) {
    ghost::halo(c, e, state);
}

/// Is an 11:11 window on? The calendar's detail wins on its piece for that minute (spec 3.1).
fn elevens_on(state: &State) -> bool {
    state.scene.events.elevens.iter().any(|w| w.contains(state.local_step))
}

#[cfg(test)]
mod tests;
```
`src/render/pixel/mod.rs`: the module after `pub mod props;`, and two hooks in `compose`:
```rust
mod residents;
```
Replace:

```rust
            elevens::details(&mut cur, &env, state);
```

with:

```rust
            elevens::details(&mut cur, &env, state);
            residents::after_details(&mut cur, &env, state);
```
Replace:

```rust
            elevens::halos(&mut cur, &env, state);
```

with:

```rust
            elevens::halos(&mut cur, &env, state);
            residents::after_halos(&mut cur, &env, state);
```

- [ ] **Step 5: run.** `cargo test residents` green; `cargo test elevens` green (11:11 unchanged); full `cargo test`
  with `pixel.txt` untouched. Look: `target/release/fishlock render-png --fixture docked --seed 1 --secs 370 --hour 23
  --resident ghost --out /tmp/fishlock-renders/residents-01/ghost` and crop the wreck on `screen0.png`
  (`convert screen0.png -crop 200x200+2040+1080 +repage -scale 300% ghost.png`): one pale green-white disc with a soft
  halo; `--hour 12` shows nothing there.
- [ ] **Step 6: commit** `feat(render): ghost light in the wreck's porthole`.


### Task 7: The starfish and the seahorse pair

**Files:** create `src/render/pixel/residents/{starfish,seahorses}.rs`; modify `src/render/pixel/residents/{mod,tests}.rs`,
`src/render/pixel/mod.rs`, `src/render/pixel/props/{boulder,mod,tests}.rs`, `tests/snapshots/pixel.txt`.

- [ ] **Step 1: failing tests.** In `src/render/pixel/props/tests.rs`, before `fn boulders_fill_their_ellipse_and_stay_inside_it`:
```rust
#[test]
fn a_boulders_top_run_is_its_top_rock_cell_in_each_crown_column() {
    let r = rig("docked", 3);
    let x = r.spot(0, 80.0, 60.0).unwrap();
    let t = r.level(x, 80.0);
    for (i, (rx, ry)) in [(11.0, 8.0), (16.0, 14.0), (22.0, 24.0)].into_iter().enumerate() {
        let b = Boulder { x, rx: rx * PX, ry: ry * PX, seed: 1000 + i as u64 };
        let sc = Scene { boulders: vec![b], ..Scene::default() };
        let Shot { frame: f, .. } = shot(&r, &t, 0, &sc, NO_PROPS);
        let light = Light::at(12.0);
        let mut alone = Canvas::new(f.w, f.h);
        paint(&mut alone, &f, &light, &t, &sc);
        let run = top_run(&f, &t, &b);
        // 0.6 rx each side, in this screen's cells.
        let want = 2 * (0.6 * (b.rx / f.kx).ceil()).floor() as usize + 1;
        assert_eq!(run.len(), want, "boulder {i}");
        assert!(run.windows(2).all(|p| p[1].0 == p[0].0 + 1), "boulder {i}: columns not consecutive");
        for &(cx, cy) in &run {
            assert_ne!(alone.get(cx, cy), 0, "boulder {i}: crown cell ({cx},{cy}) is not drawn");
            assert_eq!(alone.get(cx, cy - 1), 0, "boulder {i}: ({cx},{}) above the crown is drawn", cy - 1);
        }
    }
}
```
In `src/render/pixel/residents/tests.rs` replace the `use` lines with:
```rust
use super::ghost::level;
use super::seahorses::rows;
use super::starfish::spot;
use super::*;
use crate::calendar::{LocalClock, Window};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::render::pixel::plants::{stem, KELP_REACH};
use crate::render::pixel::props::{anchor, place, top_run, wreck};
use crate::render::pixel::PixelRenderer;
use crate::render::{Framebuffer, Renderer};
use crate::sim::{Picks, ResidentKind, Residents, Sim, STEP_HZ};
use crate::world::World;
use std::sync::Arc;
```
and append:
```rust
fn without_residents(state: &State) -> State {
    let mut s = state.clone();
    let mut scene = (*s.scene).clone();
    scene.residents = Residents::default();
    s.scene = Arc::new(scene);
    s
}

#[test]
fn the_starfish_spot_stays_on_the_crown_and_crosses_it_once() {
    for n in 1..40usize {
        let run: Vec<(i32, i32)> = (0..n as i32).map(|x| (x, 0)).collect();
        for from_left in [false, true] {
            let ks: Vec<usize> = (0..=100).map(|p| spot(&run, f64::from(p) / 100.0, from_left).unwrap()).collect();
            let (lo, hi) = if n >= 7 { (3, n - 4) } else { (n / 2, n / 2) };
            assert!(ks.iter().all(|&k| (lo..=hi).contains(&k)), "n {n}: {ks:?}");
            assert_eq!((ks[0], ks[100]), if from_left { (lo, hi) } else { (hi, lo) }, "n {n}");
            assert!(ks.windows(2).all(|p| if from_left { p[1] >= p[0] } else { p[1] <= p[0] }), "n {n}");
        }
    }
    assert_eq!(spot(&[], 0.5, true), None);
}

#[test]
fn seahorse_heads_turn_one_at_a_time() {
    let turns = [Window { start_step: 10, end_step: 20 }, Window { start_step: 40, end_step: 50 }];
    let turned = |step, k| rows(&turns, step, k)[1] != rows(&[], step, k)[1];
    assert!(turned(10, 0) && !turned(10, 1));
    assert!(!turned(45, 0) && turned(45, 1));
    assert!(!turned(25, 0) && !turned(25, 1) && !turned(20, 0));
}

#[test]
fn residents_draw_only_near_themselves_and_on_their_own_screen() {
    let world = world_of("docked");
    // 370 s: inside the first ghost window.
    let on = sim_at(&world, 370 * STEP_HZ).state;
    let off = without_residents(&on);
    let r = &on.scene.residents;
    let (Some(star), Some(sea), Some(ghost)) = (r.starfish, r.seahorses.as_ref(), r.ghost.as_ref()) else { panic!("seed {SEED}: {:?}", r.kinds()) };
    assert!(super::ghost::level(&ghost.glows, on.local_step) > 0.0);
    let mut seen = [0usize; 3];
    for i in 0..world.screens.len() {
        let diff = differing(&canvas(&world, i, &on, NIGHT), &canvas(&world, i, &off, NIGHT));
        // Where each resident may draw on this screen, in canvas cells.
        let boxes = with_env(&on, &vp_of(&world, i), |_, e| {
            let mut out = Vec::new();
            if let Some(b) = on.scene.boulders.get(star.boulder).filter(|b| e.sees(b.x, b.rx + 10.0)) {
                let run = top_run(e.f, e.terrain, b);
                let (x0, x1) = (run.iter().map(|c| c.0).min().unwrap_or(0), run.iter().map(|c| c.0).max().unwrap_or(0));
                let top = run.iter().map(|c| c.1).min().unwrap_or(0);
                let bottom = run.iter().map(|c| c.1).max().unwrap_or(0);
                out.push((0, x0 - 4, x1 + 4, top - 6, bottom + 1));
            }
            if let Some(p) = on.plants.get(sea.plant).filter(|p| e.sees(p.x, KELP_REACH)) {
                let s = stem(e, p);
                let mid = s.base - (sea.at * p.height / e.f.ky).round() as i32;
                let reach = (KELP_REACH / e.f.kx).ceil() as i32 + 6;
                out.push((1, e.col_round(p.x) - reach, e.col_round(p.x) + reach, mid - 8, mid + 8));
            }
            if let Some(p) = on.scene.pieces.get(ghost.piece).filter(|p| e.sees(p.x, p.footprint().0 / 2.0 + 10.0)) {
                let (ax, ay) = anchor(e.f, e.terrain, p);
                let cells: Vec<(i32, i32)> = wreck::glass()[GHOST_PORTHOLE].iter().map(|&c| place(ax, ay, p.flip, c)).collect();
                let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap_or(0), cells.iter().map(|c| c.0).max().unwrap_or(0));
                let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap_or(0), cells.iter().map(|c| c.1).max().unwrap_or(0));
                out.push((2, x0 - 6, x1 + 6, y0 - 6, y1 + 6));
            }
            out
        });
        for &(x, y) in &diff {
            let in_box: Vec<usize> = boxes.iter().filter(|b| (b.1..=b.2).contains(&x) && (b.3..=b.4).contains(&y)).map(|b| b.0).collect();
            assert!(!in_box.is_empty(), "screen {i}: ({x},{y}) changed away from every resident; boxes {boxes:?}");
            for k in in_box {
                seen[k] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n >= 5), "starfish, seahorses, ghost changed {seen:?} cells");
}

#[test]
fn incremental_equals_full_through_a_seahorse_turn_and_a_starfish_pose() {
    let world = world_of("docked");
    let first = sim_at(&world, 0).state;
    let r = &first.scene.residents;
    let (Some(star), Some(sea)) = (r.starfish, r.seahorses.clone()) else { panic!("seed {SEED}: {:?}", r.kinds()) };
    // The whole first turn window: a head turns, the pair bobs (every 2.5 s), the head turns back.
    let w = sea.turns[0];
    let px = first.plants[sea.plant].x;
    let turns = [(w.start_step - 3, w.end_step + 3)];
    let n = incremental_equals_full(&world, 12.0, &turns, |e| e.sees(px, KELP_REACH));
    assert!(n >= turns.len(), "no screen shows the kelp");
    // The starfish raises its arm at 90 s and lowers it at 180 s.
    let pose = super::starfish::POSE_SECS * STEP_HZ;
    let b = first.scene.boulders[star.boulder];
    let poses = [(pose - 3, pose + 3), (2 * pose - 3, 2 * pose + 3)];
    let n = incremental_equals_full(&world, 12.0, &poses, |e| e.sees(b.x, b.rx + 10.0));
    assert!(n >= poses.len(), "no screen shows the boulder");
}
```

- [ ] **Step 2: run red** (does not compile: `top_run`, `starfish`, `seahorses`).
- [ ] **Step 3: the crown.** `src/render/pixel/props/boulder.rs`: imports
Replace:

```rust
use crate::render::pixel::frame::PX;
```

with:

```rust
use crate::render::pixel::frame::{Frame, PX};
```
Replace:

```rust
use crate::sim::Boulder;
```

with:

```rust
use crate::sim::Boulder;
use crate::terrain::Terrain;
```
`Outline` from a frame (so the crown needs no pen):
Replace:

```rust
    fn new(p: &Pen, b: &Boulder) -> Outline {
        // In this screen's own cell size (1.39-1.48 mm), rounded up: a cell is half a pixel off its centre line, and the placement counts on `holds`.
        Outline { rx: (b.rx / p.f.kx).ceil().max(1.0) as i32, ry: (b.ry / p.f.ky).ceil().max(1.0) as i32 + 1, s: (b.seed % 997) as i32 }
    }
```

with:

```rust
    fn new(p: &Pen, b: &Boulder) -> Outline {
        Outline::of(p.f, b)
    }

    fn of(f: &Frame, b: &Boulder) -> Outline {
        // In this screen's own cell size (1.39-1.48 mm), rounded up: a cell is half a pixel off its centre line, and the placement counts on `holds`.
        Outline { rx: (b.rx / f.kx).ceil().max(1.0) as i32, ry: (b.ry / f.ky).ceil().max(1.0) as i32 + 1, s: (b.seed % 997) as i32 }
    }
```
the anchor and the crown, before `/// The sand heaped against the boulder.`:
```rust
/// The canvas cell a boulder's local cells hang from: its centre column, on its base row.
pub fn anchor(f: &Frame, terrain: &Terrain, b: &Boulder) -> (i32, i32) {
    (f.u(b.x).floor() as i32, f.first_row(b.base_y(terrain)))
}

/// The boulder's crown on this canvas: the top rock cell of each column within 0.6 rx of its centre, left to right,
/// in canvas cells (the steep flanks left out). `draw` puts moss on each of them; a neighbour or a coral may cover some.
pub fn top_run(f: &Frame, terrain: &Terrain, b: &Boulder) -> Vec<(i32, i32)> {
    let o = Outline::of(f, b);
    let (ax, ay) = anchor(f, terrain, b);
    let reach = (0.6 * f64::from(o.rx)).floor() as i32;
    (-reach..=reach).filter_map(|x| (-o.ry..0).find(|&y| o.inside(x, f64::from(y))).map(|y| (ax + x, ay + y))).collect()
}
```
`src/render/pixel/props/mod.rs`: `paint` uses the shared anchor (same cells as before):
Replace:

```rust
                let (ax, ay) = (f.u(b.x).floor() as i32, f.first_row(b.base_y(terrain)));
```

with:

```rust
                let (ax, ay) = boulder::anchor(f, terrain, b);
```
and re-exports the crown after `const SINK: i32 = 2;`:
```rust
pub(in crate::render::pixel) use boulder::top_run;
```
- [ ] **Step 4: the sprites.** Create `src/render/pixel/residents/starfish.rs`:
```rust
//! The wandering starfish (spec 2.3): one of the backdrop's starfish, on a boulder's crown, crossing it once over
//! the whole segment (about a cell a minute) and raising an arm every other 90 s.
use super::{put, tone, Canvas, Env, State};
use crate::render::pixel::props::top_run;
use crate::sim::STEP_HZ;

/// (dark, base, light) of the backdrop's three starfish colours (`corals::starfish`: 0xf0704e, 0xe85c8a, 0xf0a040).
const TONES: [[u32; 3]; 3] = [[0xa8442c, 0xf0704e, 0xffa880], [0x9c2f5a, 0xe85c8a, 0xff9cbc], [0xa8641c, 0xf0a040, 0xffd080]];
/// The backdrop starfish's centre.
const CENTRE: u32 = 0xffe0b0;
/// Five arms, 7 x 5 cells (the backdrop's starfish are squashed the same way: arms 5 wide, 3.4 high); the second
/// pose raises the right upper arm. Each column's bottom row rests on that column's crown cell.
const POSES: [[&str; 5]; 2] = [
    ["...l...", "lbbbbbd", ".bbcbd.", ".bd.dd.", "bd...dd"],
    ["...l..d", "lbbbbd.", ".bbcbd.", ".bd.dd.", "bd...dd"],
];
const W: i32 = 7;
/// Seconds per pose.
pub(super) const POSE_SECS: u64 = 90;

/// The crown cell under the starfish's centre at `progress` (0..1) of its crossing, and the crown itself.
pub(super) fn spot(run: &[(i32, i32)], progress: f64, from_left: bool) -> Option<usize> {
    let n = run.len();
    if n == 0 {
        return None;
    }
    // The whole sprite stays on the crown when it is wide enough.
    let half = (W / 2) as usize;
    let (lo, hi) = if n >= W as usize { (half, n - 1 - half) } else { (n / 2, n / 2) };
    let k = lo + ((progress.clamp(0.0, 1.0) * (hi - lo) as f64).round() as usize).min(hi - lo);
    Some(if from_left { k } else { hi + lo - k })
}

pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(s) = state.scene.residents.starfish.as_ref() else { return };
    let Some(b) = state.scene.boulders.get(s.boulder) else { return };
    if !e.sees(b.x, b.rx + 10.0) {
        return;
    }
    let run = top_run(e.f, e.terrain, b);
    let Some(i) = spot(&run, crate::sim::residents::Starfish::progress(state.local_step), s.from_left) else { return };
    let Some(&(cx, _)) = run.get(i) else { return };
    let tones = TONES[(b.seed % 3) as usize];
    let pose = POSES[((state.local_step / (POSE_SECS * STEP_HZ)) % 2) as usize];
    let x0 = run[0].0;
    for col in 0..W {
        let x = cx + col - W / 2;
        let k = (x - x0).clamp(0, run.len() as i32 - 1) as usize;
        let Some(&(_, top)) = run.get(k) else { continue };
        for (row, line) in pose.iter().enumerate() {
            if let Some(col_hex) = line.as_bytes().get(col as usize).and_then(|&ch| tone(ch, tones, CENTRE, CENTRE)) {
                put(c, e, x, top - (pose.len() as i32 - 1 - row as i32), col_hex);
            }
        }
    }
}
```
Create `src/render/pixel/residents/seahorses.rs`:
```rust
//! The seahorse pair (spec 2.4): one each side of a kelp stem, facing each other, tails on the stem, swaying with it
//! and bobbing a cell every 2.5 s out of step; now and then one turns its head away.
use super::{put, tone, Canvas, Env, State};
use crate::render::pixel::plants::{stem, stem_left, KELP_REACH};
use crate::sim::PLANT_DIV;

/// (dark, base, light): golden yellow and coral orange.
const GOLD: [u32; 3] = [0x8a5a10, 0xe8b030, 0xfff0a0];
const CORAL: [u32; 3] = [0xa8431f, 0xe0702e, 0xf9a24e];
const EYE: u32 = 0x1a1410;
/// A seahorse facing right, 5 x 11: crown, snout, neck, belly, the tail curling right at the bottom (column 4 holds the stem).
const BODY: [&str; 11] = [".lb..", ".bebb", ".bb..", "lbd..", "lbbd.", "lbbd.", ".bbd.", "..bd.", "..b..", "..db.", "...dd"];
/// The first three rows with the head turned away (snout to the left).
const TURNED: [&str; 3] = ["..bl.", "bbeb.", "..bb."];
const W: i32 = 5;
const H: i32 = 11;
/// The tail's column, which sits on the stem's edge.
const TAIL: i32 = 4;
/// Plant ticks (10 Hz) per bob: 2.5 s.
const BOB_TICKS: u64 = 25;

/// The rows of seahorse `k` (0 left, 1 right) at `step`: turned during every other turn window.
pub(super) fn rows(turns: &[crate::calendar::Window], step: u64, k: usize) -> [&'static str; 11] {
    let mut r = BODY;
    if turns.iter().position(|w| w.contains(step)).is_some_and(|i| i % 2 == k) {
        r[..3].copy_from_slice(&TURNED);
    }
    r
}

pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(s) = state.scene.residents.seahorses.as_ref() else { return };
    let Some(p) = state.plants.get(s.plant) else { return };
    if !e.sees(p.x, KELP_REACH) || e.ground_row(e.col_round(p.x)) >= c.h {
        return;
    }
    let st = stem(e, p);
    let mid = st.base - (s.at * p.height / e.f.ky).round().clamp(0.0, 4000.0) as i32;
    if mid + H < 0 || mid - H >= c.h {
        return;
    }
    let tick = state.local_step / PLANT_DIV;
    for (k, tones) in [GOLD, CORAL].into_iter().enumerate() {
        let bob = ((tick / BOB_TICKS + k as u64) % 2) as i32;
        let top = mid - H / 2 + bob;
        // The stem where the tail holds it, so the whole seahorse moves with that point.
        let left = stem_left(e, p, &st, top + H - 2);
        for (row, line) in rows(&s.turns, state.local_step, k).iter().enumerate() {
            for (col, &ch) in line.as_bytes().iter().enumerate().take(W as usize) {
                let Some(hex) = tone(ch, tones, EYE, EYE) else { continue };
                let col = col as i32;
                // Left one: its tail column on the stem's left cell; right one mirrored onto the stem's right cell.
                let x = if k == 0 { left - TAIL + col } else { left + st.w + TAIL - col };
                put(c, e, x, top + row as i32, hex);
            }
        }
    }
}
```
Replace `src/render/pixel/residents/mod.rs` with:
```rust
//! The hidden residents on the canvas (spec 2026-12-19-hidden-residents). Every position comes from the
//! scene's plan and the step, so an incremental frame equals a full redraw. Three hooks slot into
//! `compose`'s order (spec 3.1); later phases add the others.
use super::canvas::Canvas;
use super::light::hex;
use super::plants::Env;
use crate::sim::State;

mod ghost;
mod seahorses;
mod starfish;

#[cfg(test)]
use ghost::GHOST_PORTHOLE;

/// Right after `elevens::details`: the ghost's glass (fish and plants pass in front of it).
pub(super) fn after_details(c: &mut Canvas, e: &Env, state: &State) {
    ghost::glass(c, e, state);
}

/// Right after the kelp, before the advent baubles: the starfish (drawn here, not with the piece overlays, because
/// boulders stand among the plants and a broad-leaf or kelp would hide it), then the seahorses on their stem.
pub(super) fn after_kelps(c: &mut Canvas, e: &Env, state: &State) {
    starfish::draw(c, e, state);
    seahorses::draw(c, e, state);
}

/// With the other halos, last: the ghost light's halo.
pub(super) fn after_halos(c: &mut Canvas, e: &Env, state: &State) {
    ghost::halo(c, e, state);
}

/// Is an 11:11 window on? The calendar's detail wins on its piece for that minute (spec 3.1).
fn elevens_on(state: &State) -> bool {
    state.scene.events.elevens.iter().any(|w| w.contains(state.local_step))
}

/// A 3-tone sprite cell: `d`ark, `b`ase, `l`ight of `tones`, `e` the eye, `c` the extra colour; anything else is empty.
fn tone(ch: u8, tones: [u32; 3], eye: u32, extra: u32) -> Option<u32> {
    match ch {
        b'd' => Some(tones[0]),
        b'b' => Some(tones[1]),
        b'l' => Some(tones[2]),
        b'e' => Some(eye),
        b'c' => Some(extra),
        _ => None,
    }
}

/// Puts one sprite cell lit by its row's depth, as the plants are (off-canvas cells are skipped).
fn put(c: &mut Canvas, e: &Env, x: i32, y: i32, col: u32) {
    e.pl(c, f64::from(x), f64::from(y), hex(col));
}

#[cfg(test)]
mod tests;
```
`src/render/pixel/mod.rs`, after `plants::kelps`:
Replace:

```rust
            plants::kelps(&mut cur, &env, &state.plants);
```

with:

```rust
            plants::kelps(&mut cur, &env, &state.plants);
            residents::after_kelps(&mut cur, &env, state);
```

- [ ] **Step 5: run.** `cargo test residents` and `cargo test props::` green. `cargo test --test snapshot` fails on
  exactly two lines, docked screen 0 at 12:00 and 23:00 (seed 7's starfish; screens 1-2 and wide-right unchanged).
- [ ] **Step 6: look before blessing.** `target/release/fishlock render-png --fixture docked --seed 7 --secs 30 --hour 12
  --out /tmp/fishlock-renders/residents-01/s7` and the same with `--no-residents` into `s7-off`; the two `screen0.png`
  differ only in a small box (about `2280,1120` to `2440,1280` on the 2560 x 1440 screen): crop both, enlarge 300%, open
  them. A small amber five-armed star sits on the boulder's crown, partly over the corals there. Also
  `--seed 1 --secs 370 --hour 12 --resident starfish --resident seahorses` (screen 1: the pair at about `2120,880`, the
  starfish at about `2160,1080`): two seahorses, gold and coral, eyes visible, tails on the stem. If one looks wrong,
  change only the sprite rows or colours (keep the sizes the tests use: 7 x 5 and 5 x 11), re-run, re-look. Then
  `UPDATE_SNAPSHOTS=1 cargo test --test snapshot` and check `git diff tests/snapshots/pixel.txt` is those two lines
  (with this plan's sprites: docked 12:00 screen 0 `2572b7ae03f0c875`, 23:00 screen 0 `522ca11170030845`).
- [ ] **Step 7: full `cargo test`; commit** `feat(render): wandering starfish and seahorse pair` (with `pixel.txt`).


### Task 8: Resident cost gate and recorder

**Files:** modify `tests/cost.rs`.

The existing gates already run with residents on (every constructor uses `Picks::default()`), so seeds 1-6 carry
their scenes' 2-3 residents. This task adds a gate that forces each drawn kind into its scene, and a recorder.

- [ ] **Step 1: the runner takes picks.** `tests/cost.rs` imports:
Replace:

```rust
use fishlock::sim::{forced_visit, Sim, VisitorKind};
```

with:

```rust
use fishlock::sim::{forced_visit, Mode, Picks, ResidentKind, Sim, VisitorKind};
```
and `run_with` becomes a wrapper:
Replace:

```rust
/// `run` with a calendar clock (events draw only when it has a date).
fn run_with(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing, clock: LocalClock) -> Run {
    let s = &world.screens[i];
    let vp = Viewport::new(s, s.px.w, s.px.h);
    let area = (s.px.w * s.px.h) as f64;
    let mut sim = Sim::with_clock(world.clone(), seed, start, clock);
```

with:

```rust
/// `run` with a calendar clock (events draw only when it has a date).
fn run_with(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing, clock: LocalClock) -> Run {
    run_picked(world, i, seed, start, hour, crossing, clock, Picks::default())
}

/// `run_with` with the scenes' residents picked by `picks`.
#[allow(clippy::too_many_arguments)]
fn run_picked(world: &World, i: usize, seed: u64, start: u64, hour: f64, crossing: Crossing, clock: LocalClock, picks: Picks) -> Run {
    let s = &world.screens[i];
    let vp = Viewport::new(s, s.px.w, s.px.h);
    let area = (s.px.w * s.px.h) as f64;
    let mut sim = Sim::with_residents(world.clone(), seed, start, clock, picks);
```
- [ ] **Step 2: the gate and the recorder.** Append:
```rust
/// The drawn residents' cases: (kind, hour, seed, start step). Seeds are the first three of 1..=10 whose segment 0 holds
/// the kind when it is forced. Spec 5: the 10 s run starts one second before the kind's first behaviour window: the
/// ghost's first glow at 23:00, the seahorses' first turn at noon and at 23:00; the starfish (no window) at step 3000
/// at noon and at 23:00. Later phases add their kinds here.
fn resident_cases(world: &World) -> Vec<(ResidentKind, f64, u64, u64)> {
    let mut out = Vec::new();
    for kind in [ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost] {
        let forced = Picks { force: vec![kind], ..Picks::default() };
        let seeds: Vec<(u64, Sim)> = (1..=10u64)
            .map(|seed| (seed, Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), forced.clone())))
            .filter(|(_, sim)| sim.state.scene.residents.has(kind))
            .take(3)
            .collect();
        assert_eq!(seeds.len(), 3, "{kind:?}: fewer than three of seeds 1-10 hold it");
        for (seed, sim) in seeds {
            let r = &sim.state.scene.residents;
            match kind {
                ResidentKind::Ghost => out.push((kind, 23.0, seed, r.ghost.as_ref().unwrap().glows[0].start_step - 30)),
                _ => {
                    let start = if kind == ResidentKind::Seahorses { r.seahorses.as_ref().unwrap().turns[0].start_step - 30 } else { 3_000 };
                    out.push((kind, 12.0, seed, start));
                    out.push((kind, 23.0, seed, start));
                }
            }
        }
    }
    out
}

/// The residents drawn so far, each forced into its scene, stay inside the same gates as the quiet tank.
#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn drawn_residents_stay_inside_the_cost_gates() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    println!("kind       hour seed screen |  mean%  worst%  rects | median ms   p99 ms");
    let mut failures = Vec::new();
    for (kind, hour, seed, start) in resident_cases(&world) {
        let picks = Picks { force: vec![kind], ..Picks::default() };
        for (i, s) in world.screens.iter().enumerate() {
            let external = s.px.w == 2560 && s.px.h == 1440;
            let limit = if external { EXTERNAL_MAX } else { LAPTOP_MAX };
            let mut best: Option<Run> = None;
            for _ in 0..REPEATS {
                let r = run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), picks.clone());
                let p99 = |r: &Run| r.ms[r.ms.len() * 99 / 100];
                if best.as_ref().is_none_or(|b| p99(&r) < p99(b)) {
                    best = Some(r);
                }
            }
            let r = best.unwrap();
            let (med, p99) = (r.ms[r.ms.len() / 2], r.ms[r.ms.len() * 99 / 100]);
            println!("{:10} {hour:4} {seed:4} {i:6} | {:6.2} {:7.1} {:6} | {med:9.2} {p99:8.2}", kind.name(), r.mean * 100.0, r.worst * 100.0, r.rects);
            if r.mean > limit {
                failures.push(format!("{kind:?} hour {hour} seed {seed} screen {i}: mean damage {:.2}% over {:.0}%", r.mean * 100.0, limit * 100.0));
            }
            if r.worst >= FULL_FRAME {
                failures.push(format!("{kind:?} hour {hour} seed {seed} screen {i}: a frame changed {:.0}% (full-frame fallback)", r.worst * 100.0));
            }
            if p99 > DRAW_P99_MS {
                failures.push(format!("{kind:?} hour {hour} seed {seed} screen {i}: draw p99 {p99:.2} ms over {DRAW_P99_MS}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Records (does not gate) what each drawn resident costs: the cases of `drawn_residents_stay_inside_the_cost_gates`,
/// the kind forced against the same steps with `Mode::Off`.
/// `cargo test --release --test cost -- --ignored --nocapture record_resident`
#[test]
#[ignore = "records numbers, gates nothing"]
fn record_resident_cost() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let off = Picks { mode: Mode::Off, force: Vec::new() };
    println!("case            screen | forced mean%  worst% | off mean%  worst%");
    let cases = resident_cases(&world);
    for kind in [ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost] {
        for hour in [12.0, 23.0] {
            let mine: Vec<(u64, u64)> = cases.iter().filter(|c| c.0 == kind && c.1 == hour).map(|c| (c.2, c.3)).collect();
            if mine.is_empty() {
                continue;
            }
            let forced = Picks { force: vec![kind], ..Picks::default() };
            for i in 0..world.screens.len() {
                let (mut a, mut b, n) = ((0.0, 0.0f64), (0.0, 0.0f64), mine.len() as f64);
                for &(seed, start) in &mine {
                    let r = run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), forced.clone());
                    a = (a.0 + r.mean, a.1.max(r.worst));
                    let r = run_picked(&world, i, seed, start, hour, Crossing::None, LocalClock::none(), off.clone());
                    b = (b.0 + r.mean, b.1.max(r.worst));
                }
                println!("{:10} {hour:4} {i:4} | {:11.3} {:7.2} | {:8.3} {:7.2}", kind.name(), a.0 / n * 100.0, a.1 * 100.0, b.0 / n * 100.0, b.1 * 100.0);
            }
        }
    }
}
```

- [ ] **Step 3: run.** `cargo test --release --test cost -- drawn_residents --nocapture` passes (about 30 s; this
  plan measured externals at most 7.00% mean, laptop 8.34%, worst frame 23.3%, p99 0.91 ms). Then
  `cargo test --release --test cost -- --ignored --nocapture record_resident` and keep the table for task 9.
  Full `cargo test` (debug: the gate is ignored there) green.
- [ ] **Step 4: commit** `test: resident cost gate and recorder`.


### Task 9: Look, docs, install

- [ ] **Renders for Israel** into `/tmp/fishlock-renders/residents-01/` (copy the chosen ones to
  `~/.cache/fishlock-renders/residents-01/` for the handover). Find the times with
  `target/release/fishlock residents --fixture F --seed N --resident starfish --resident seahorses --resident ghost`
  (a ghost window's start + 10 s for `--secs`; seeds 1-5 and 7-8 hold all three on docked; seed 6 has no wreck).
  For docked, row3 and mobile, at noon and 23:00: `render-png --fixture F --seed N --secs S --hour H --resident
  starfish --resident seahorses --resident ghost --out ...` and the same with `--no-residents`; crop each difference
  (a small script with PIL that boxes the differing pixels is enough) and open every crop. Check: the starfish reads as
  one of the backdrop's starfish on a rock, never floating in open water and never on the sand; the seahorses are two
  small upright shapes either side of a stem, not a blob; the ghost glows only at 23:00 and only in the porthole, never
  during an 11:11 render (`--now 2026-06-15T11:10 --secs 60` with `--resident ghost` shows 11:11's warm porthole, not
  the green one). Mobile may hold none of them (its wreck is rare): say so. Any sprite change re-runs task 7's checks
  and re-blesses after looking.
- [ ] **Gate:** clippy adds nothing: `cargo clippy --all-targets 2>&1 | grep -E '^ +--> ' | sed -E 's/:[0-9]+:[0-9]+$//' | sort | uniq -c`
  gives the same per-file counts as the same command at the Task 0 commit, and no line in a new file. Then an Opus
  review of `git diff $(git log -1 --format=%H --grep '^docs: hidden residents phase 01 plan$')..HEAD`, this file and
  the spec sections, plus the renders; fix what is real (each fix: test, suite, commit).
- [ ] **Docs.** README: a "Hidden residents" section after "Calendar events" (two or three per scene from ten kinds,
  which ones draw so far: starfish, seahorses, ghost light at night; `fishlock residents` to find the times;
  `--resident` / `--no-residents`); Commands table: the two flags on render-png and state-hash, and the `residents`
  row; Known landmines: "a render shows a resident only if the scene can hold it: `fishlock residents` says which ones
  it picked; a forced kind it cannot hold is named on stderr", "`--no-residents` is the tank of before the residents
  (tests pin its hashes); every other render now has 2-3 residents, so old renders of the same seed differ", and "the
  ghost light needs `--hour` at night (21-04) and is suppressed during 11:11". `00-index.md`: a "Phase 01 deviations"
  paragraph with every Decision above that departs from or adds to the spec (window span 1750 s, flounder numbers,
  starfish rules + draw order + 7 x 5, seahorse room rules, ghost level count 8, crawl both ends + shortest + gap rules,
  hermit zone and leg cap, cleaner longest-first, ring vent column, test sizes, cost gate kinds) and set phase 01's
  Installs to `yes`. Progress file: phase 01 row (`done`, last code commit) and a handover (what exists; that seven
  kinds are planned but invisible until phases 02-04; the cost table; the render folder; phase 02 starts with the chest
  overlay refactor, spec 3.2). FACTS.md: the wreck hull numbers (hole centroid, porthole cells), the eligibility table,
  the flounder tuning table, "corals grow on boulders: no boulder is free of coral roots", "seed 1 on docked holds all
  three drawn kinds; ghost windows 357.3-384.5 s ...". Commit `docs: hidden residents core, starfish, seahorses, ghost`.
- [ ] **Install:** `scripts/install.sh`, commit what it leaves (nothing, normally), progress row "installed <date>",
  `GH_TOKEN=$(gh auth token -u israelglar) git push`.

