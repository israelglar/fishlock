# Phase 01 — The rarity scheme, manta ray, swordfish, message in a bottle

Spec: `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`, sections 1, 2.1-2.3, 3 (its table and "Across bezels"), 4, 5, 6, 7.
Read the sections of your task; this file wins where they differ.

**Goal:** a slot of the visitor schedule sometimes holds a rare kind instead of its whale or turtle. This phase builds the scheme and the
first three kinds. Boat and dolphins are phase 02, shark and diver phase 03: no enum variants, stubs or hooks for them now.

## Decisions

- **`RARE_LANE` is `0xF15B_0020`, not the spec's `0015`.** With `0015`, seed 7's sixth slot (step 49,908) rolls a bottle. `State::hash`
  covers the whole schedule from step 0, so the state hashes pinned in `tests/cross_process.rs`
  (`no_residents_is_the_old_tank_in_another_process`) would break; the spec only looked at the pixel pins. `0020` is the first free lane
  that keeps all six slots of seed 7 common, so **no pinned hash and no snapshot may change in this phase**. If one does, it is a bug:
  never re-pin or re-bless. `DETAIL_LANE` stays `0xF15B_0016`.
- The spec's seed list (its section 8) belongs to the old lane. With `0020`, segment 0, as seed/slot at start second (roll alone; fit can drop one):
  manta 17/0 at 72.2, 14/1 at 427.7, 18/2 at 611.0; swordfish 12/0 at 29.4, 72/0 at 47.0, 38/1 at 399.6; bottle 11/0 at 38.3,
  9/0 at 43.8, 2/0 at 83.6.
- **Cuts are final** (spec 1): manta 0-0.09, bottle 0.31-0.35, swordfish 0.36-0.37. Every other roll leaves the common visit, including the
  ranges of kinds not built yet.
- A rare crossing uses its slot's own direction and y rolls from the common lane. Only the bottle draws from `DETAIL_LANE` (one roll).
- `forced` has no seed, so it uses the roll 0.5 everywhere: the middle of the band, the middle free slot for the bottle.
- Residents ignore the bottle: a hermit may walk in front of it. Reserving its floor would change which residents a scene holds.
- The bottle is drawn with the turtle: in front of kelp and rocks, behind fish, crab and tufts.

## Interfaces (Task 1 makes them, the others use them; all from `crate::sim`)

```rust
pub enum VisitorKind { Whale, Turtle, Manta, Swordfish, Bottle }   // this order; ALL, name(), parse() like ResidentKind
pub enum Detail { None, Bottle { x: f64 } }
pub struct Visit { /* today's fields */ pub detail: Detail }
impl Visit { pub fn steps(&self, terrain: &Terrain) -> u64; }
pub fn visitor_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<V2>;     // None for a bottle
pub struct BottleAt { pub pos: V2, pub tilt: i8, pub lying: bool }                      // tilt -1, 0, 1
pub fn bottle_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<BottleAt>; // None before the start and for other kinds
pub fn forced_visit(world, terrain, scene: &Scene, kind, progress, min_step) -> Option<(Visit, u64)>;

// src/render/pixel/visitors/: files that Task 1 leaves with empty bodies
manta::draw(c: &mut Canvas, e: &Env, pos: V2, t: f64, left_to_right: bool)
swordfish::draw(c: &mut Canvas, e: &Env, pos: V2, left_to_right: bool)
swordfish::line(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64)     // the bubbles; the terrain is e.terrain
bottle::draw(c: &mut Canvas, e: &Env, at: &BottleAt, left_to_right: bool)
```

`BottleAt::pos` is the bottle's **lowest point**, on its middle column.

## Facts and traps for everyone

- An art cell is about 1.4 mm on the externals and 1.48 mm on the laptop (`e.f.kx`, `e.f.ky`).
- Drawing is a pure function of the arguments, so an incremental frame equals a full redraw.
- `Env::sees` checks x only. Never clamp a row to the canvas: docked's external above the laptop shares its columns and would show a ghost.
- `testrig::Rig::new(ppm, w, h)` gives a canvas and an `Env` for drawing tests (4.288 external, 7.442 laptop); `turtle.rs` shows the usual
  tests: size, exact mirror, never leaves its extent, NaN and far-off positions draw nothing.
- Renders: `cargo run --release -- render-png --fixture docked --seed 3 --visitor manta --progress 0.4 --hour 12 --out DIR`, with a fresh `DIR`
  under `~/.cache/fishlock-renders/visitors-01/<kind>/` each time. Judge `screenN.png`, not the downscaled overview, at noon and at 23:00.

### Task 1: The scheme, the forced visit and the wiring
```task
model: sonnet
review: yes
needs: none
files: src/sim/, src/render/pixel/mod.rs, src/render/pixel/visitors/, src/cli.rs, tests/cost.rs
check: cargo test --lib visit && cargo test --lib sim::place && cargo test --lib residents && cargo test --test cross_process --test snapshot && cargo test --no-run
```
Everything except the three drawings.

**Folder:** `git mv src/sim/visitors.rs src/sim/visitors/mod.rs`; add `place.rs` (where the bottle fits), `acts.rs` (`bottle_at`), `tests.rs`.

**Schedule** (`schedule(world, terrain, scene, scene_seed)`, called at the same place in `sim/scene.rs`):
- The common lane's draws stay exactly as they are. `RARE_LANE` gives one `f64` per loop turn, used or not.
- A slot takes the rare kind when it is built, not used yet in this scene, fits, starts by `last_start` and ends before the segment does.
  Otherwise it takes the common visit by today's rules. A kind counts as used only once it is really placed.
- Detail roll: `Rng::new(mix(mix(scene_seed, DETAIL_LANE), slot))`, `slot` being the loop index.
- **Rare crossings** need `band(kind, t, rule screens, true)` with room (`lo <= hi`), never `place`'s fallbacks, and use the whole band and
  the same bob rule. Width = `x_max - x_min`: manta at least 320 mm, swordfish 320 to 2500 mm. Over 200 s of crossing or sinking: unfit.
- **Per kind:** manta 26 mm/s, bob 10 mm at 0.4 rad/s, `Extent` (75, 42, 42). Swordfish no bob, `Extent` (75, 14, 12), `crossing_steps` the
  constant 27 with x from `k / 27`: going through a speed and `ceil` can give 28. Its `steps()` is 27 + 45, for the bubble line;
  `visitor_at` is None after 27.
- **Hash** (`Scene::hash_into` in `sim/place.rs`): after a visit's fields, `Detail::Bottle` writes a tag and `x`; `Detail::None` writes nothing.

**Bottle:**
- Free floor: move the reserving code of `residents::place::Ctx::new` (with `ANEMONE_HALF`, `EEL_PAD`) to
  `FloorPlan::reserve_scene(&mut self, scene: &Scene)` and `distinct` to `floor_plan.rs`; the residents use both from there, unchanged.
- Slots: 30 mm wide, no vent within 10 mm of the span, `open_ground(terrain, x0, x1, height up to the surface, 6.0)`, through
  `distinct`, one picked by the roll. `open_ground` is the costly test, so check vents first, and only search when the roll is a bottle.
- It rests at `y = terrain.ground_range(x - 15, x + 15)`'s larger value (the lowest ground under it), so it never floats on a slope.
- It sinks from `terrain.surface` at 14 mm/s, swaying ±5 mm at 0.25 Hz, the sway fading to 0 over the last 20 mm. `tilt` follows the
  sway's direction in three levels and is 0 when `lying`. It must land before the segment ends.
- Its `steps()` runs to the segment's end. Set `y` to the surface and `bob` to 0.

**Forced visit:**
- `forced` returns None when the tank cannot hold the kind, never for whale and turtle. `P` runs over `steps()`; for the bottle over
  its sinking plus 10 s.
- `Sim::with_forced_visit` returns `Option<Sim>` and puts the visit in the scene **before** `advance_to`. Keep the returned step below
  `SEGMENT_STEPS`: crossing into the next segment would rebuild the scene and lose the visit.
- CLI: `--visitor NAME` through `VisitorKind::parse`; a wrong name lists the valid ones. A tank that cannot hold it: an error that names the
  kind, before the output folder is created. Update `USAGE` and its test (`shark` stays the wrong name).

**Render wiring:** `render/pixel/visitors/mod.rs` takes over the `visit` dispatcher with three hooks for `compose`: `behind_rocks` (the
whale, same place as now), `behind_fish` (turtle, manta, swordfish, bottle, where the turtle is now) and `after_bubbles` (the swordfish's line,
right after `residents::after_bubbles`). `whale.rs` and `turtle.rs` stay where they are.

**Callers to adapt:** `with_visit`, `visitors_appear_on_both_docked_externals` and `a_jelly_is_drawn_over_the_whale` in
`render/pixel/mod.rs`, `run_picked` in `tests/cost.rs`, `sim/scene.rs`.

**Tests:**
- Over `fixtures::scene_worlds()` x 200 seeds, with real scenes (`new_scene`; 200 docked scenes take 0.6 s):
  - every slot without a rare visit equals today's visit field for field (rebuild the common lane in the test);
  - at most one of each rare kind, no overlap except with a lying bottle, starts, gaps and the segment's end as today;
  - every rare visit meets its fit rule, written in the test independently of the code.
- All of seed 7's visits in segment 0 are common on every fixture. Over 3,000 docked seeds the roll's share per kind is near its weight
  (test the roll, not whole scenes).
- Manta and swordfish occur on `docked`, `row3` and `wide-right`; the bottle also on `mobile`. `small` holds neither manta nor swordfish.
- The existing visitor tests hold for whale and turtle; "starts and ends outside the tank", "moves one way at its speed" and "stays inside the
  visible rows" also cover the new crossings. The absurd-tank test stays bounded.
- Bottle: starts at the surface, moves at most 1 mm a step, stays within 5 mm of its column, lands on free floor and then never changes until
  the segment's last step.
- Hash: the detail's tag and `x` each change it (extend the list in `sim/place.rs` that holds "visit kind").
- Forced: every kind at P 0, 0.5 and 1, at `min_step` 0 and at the segment's last step; None for the manta on `small`; the CLI error writes no
  files.

Done when the check passes with no pinned hash edited, and a whale and a turtle render as before (`cmp` the PNGs of docked seed 3,
`--progress 0.4`, against the ones from before your change).

### Task 2: The manta ray
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/manta.rs
check: cargo test --lib visitors::manta
```
The look is in spec 2.1.

- It crosses bezels and screens with different art pixels, so draw it like the whale: per canvas cell, from that cell's mm (`Frame::col_x`,
  `row_y`, `first_row`), never as a sprite round an anchor cell. Unlike the whale it swims in front of rocks: `put`, not `put_far`.
- The flap is the promise ("a slow glide, wingtips flapping"): one beat takes about 3 s, near and far wing rise and fall together, and the
  tips lag behind the roots so the bend runs out along the wing. The nearer wing must read as nearer.
- It must stay inside `VisitorKind::Manta.extent()` at every phase, tail included.
- It must stand out from the water by day and at night; `e.pl` lights a cell for its depth.

Tests: size, mirrored for the other direction, inside its extent over a whole beat, the tips move more than the body and later than the
roots, the same mm silhouette at both pixel densities (within a cell), drawn over rock, bad positions draw nothing.

Done when it reads as a manta at a glance at five points of the beat, both ways, on an external and on the laptop (`--fixture row3`).

### Task 3: The swordfish and its line of bubbles
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/swordfish.rs
check: cargo test --lib visitors::swordfish
```
The look is in spec 2.2. It moves about 50 mm a step on docked and is seen for under half a second per external: a clear silhouette matters
more than detail.

- Draw it per canvas cell from its mm, like the whale, in front of rocks, inside its extent (75 each way, 14 up, 12 down): bill and fin included.
- **The line** (`swordfish::line`) is a pure function of the visit and the step. Along the track there are bubbles of one cell with gaps, at
  positions fixed in mm so they line up across screens. Each appears when the tail has passed it, rises a little and is gone 45 steps later, so
  the last is gone at step 27 + 45. Vary gaps and rise with `crate::noise` or a formula; no new RNG lane is needed.
- `creatures::bubble_colour` mixes from the row's water colour, which is wrong over rock and sand when faint: fade with `Canvas::blend`.
- `--progress` runs over all 72 steps: the fish is in the tank for 0 to 0.375, the line alone after that.

Tests: size and extent, mirrored, no bubble ahead of the tail, bubbles appear in the order of travel, the line thins out and is empty at step
72 and before the start, both directions, bad positions draw nothing.

Done when a still at `--progress 0.1` reads as a swordfish at a glance (0.18 puts it behind docked's middle bezel), and one at 0.5 shows only a
broken, fading line.

### Task 4: The message in a bottle
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/bottle.rs
check: cargo test --lib visitors::bottle
```
The look is in spec 2.3. It lies there for up to 30 minutes, so the lying sprite is the one to polish.

- A whole-cell sprite round an anchor cell, like the turtle. `at.pos` is its lowest point: hang the sprite above it. Use the same row
  rounding sinking and lying (`Frame::first_row`), so it does not jump when it lands.
- Lying, the bottom row is one cell under `pos.y`. `pos.y` is the lowest ground under the bottle and the ground there varies up to 6 mm, so
  it lies in front of the higher sand and never has a gap below it. The sand must read as lapping at it, not as cut by a rectangle.
- `left_to_right` picks which way the cork points.

Tests: size, the three tilts differ, mirrored, paper and cork colours present in every pose, two steps while lying give the same canvas, no
more than one row of jump at landing, nothing on a canvas whose rows end above it (the ghost trap), bad positions draw nothing.

Done when it reads as a bottle with a message at a glance, sinking and lying, on an external and on the laptop, at noon and at 23:00.
`--visitor bottle` uses the middle free slot; other seeds put it on other screens. `--progress 1` is 10 s after landing.

### Task 5: Listing, whole-frame tests and cost gates
```task
model: sonnet
review: no
needs: 2, 3, 4
files: src/cli.rs, src/render/pixel/mod.rs, src/render/pixel/visitors/, tests/cost.rs, tests/cross_process.rs, docs/superpowers/progress/FACTS.md
check: cargo test --lib visit && cargo test --lib cli:: && cargo test --test cross_process && cargo test --release --test cost -- --nocapture a_visitor_crossing
```
- **`fishlock residents`:** after the residents, one line per visit, in seconds from the segment's start: `visit whale 27.9-76.1 left to
  right`; for the bottle `visit bottle 38.3-1800.0 lands 61.0 at x 412.0`. Update its `USAGE` text. Test the lines against the scene's
  visits.
- **Incremental equals full** (`render/pixel/mod.rs`): beside the whale and turtle test, new `#[test]`s (they then run in parallel) for the
  manta both ways at 12 and 23 h, the swordfish through all 72 steps and a few after, and the bottle from 60 steps before it lands to 60
  after, on every docked screen.
- **Seen where it should be:** the manta and the swordfish on both docked externals, with pixel counts that a missing half would fail; the
  bottle on the screen that owns its floor and, once it lies, on no other.
- **Cost** (`a_visitor_crossing_stays_inside_the_frame_and_time_gates`): add the three kinds. Same gates: no frame over 40% of an external,
  p99 draw 4 ms; never raise them.
  - Manta: as the turtle.
  - Swordfish: `forced_visit` at P 0, so the run holds the whole visit. The 10%-inside-the-edge formula would skip its start.
  - Bottle: per screen, set `Detail::Bottle { x }` to the middle of that screen and `start_step` so that it enters the screen's top as the run
    starts (14 mm/s from the surface). Without this the laptop would never see it.
  - A gate that fails is fixed in the drawing (you may edit that kind's file), never in the limit.
- **Cross-process:** two `state-hash` runs agree on docked seeds 17 (manta), 12 (swordfish) and 11 (bottle) at a step inside each visit.
  Check with `Sim` that each scene really holds its kind; if fit dropped one, take the next seed from the list above.
- Append each kind's mean and worst damage per screen, one bullet per kind, to `FACTS.md`.

Done when the check passes and the `residents` report on docked seed 11 matches what `render-png --secs` shows at those times.
