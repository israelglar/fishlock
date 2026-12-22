# Phase 02 — The boat with its shade and anchor, the dolphin pod

Spec: `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`, sections 2.4, 2.5, 3 (its table, "Across bezels", "The shade"), 4, 5, 7.
Read the sections of your task; this file wins where they differ.

**Goal:** two more rare kinds can take a whale's or turtle's slot. Phase 01 built the scheme (`src/sim/visitors/`: `mod.rs` schedule,
`place.rs` fit, `acts.rs` what a visitor does; `src/render/pixel/visitors/`: a file per kind, three hooks into `compose`). Shark and diver
are phase 03: no variants, stubs or hooks for them now.

## Decisions

- Rolls 0.09-0.18 are dolphins, 0.18-0.27 the boat. `RARE_LANE` (`0xF15B_0020`), `DETAIL_LANE` and the other cuts stay. All of seed 7's
  slots stay common, so **no pinned hash and no snapshot may change in this phase**: if one does, it is a bug.
- A rare visit gets three rolls from its slot's `DETAIL_LANE` stream instead of one, always all three. The bottle uses the first, so no
  bottle moves. Boat: is there an anchor (< 0.4), which column, how long it stays. Dolphins: one per dive.
- `Detail::Dolphins` holds only the three centres: dive `k` always starts `195 * k` steps (6.5 s) into the visit.
- **The boat's run is longer on the left:** its centre goes between `x_min - 210` and `x_max + 80`. The shade leans right by 0.42 mm per mm
  of depth, so with only the hull outside the tank on the left, the shade would pop in (left to right) or vanish (right to left). It is
  gone 300 mm under the surface: 0.42 x 300 = 126, and 80 + 126 < 210.
- The boat does not bob, and its propeller turns with the distance covered (a function of `BoatAt::x`). So with the boat stopped and
  the anchor down nothing of it changes, and it costs nothing.
- The anchor hangs 72 mm ahead of the boat's centre (8 mm behind the bow's tip), at `Anchor::x`.
- A forced boat has an anchor whenever the scene has a column for one (chance roll 0, the other rolls 0.5).

## Interfaces (Task 1 makes them; the types and `*_at` come from `crate::sim`)

```rust
pub enum VisitorKind { Whale, Turtle, Manta, Swordfish, Bottle, Boat, Dolphins }      // this order: `kind as u64` is hashed
pub struct Anchor { pub x: f64, pub stay: u64 }                                       // stay: steps on the floor
pub enum Detail { None, Bottle { x: f64 }, Boat { anchor: Option<Anchor> }, Dolphins { cx: [f64; 3] } }

/// `x`: the hull's centre. `anchor`: its lowest point, from leaving the hull until it is back. `landed`: steps since it touched the
/// floor, Some only while it lies there.
pub struct BoatAt { pub x: f64, pub anchor: Option<V2>, pub landed: Option<u64> }
pub fn boat_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<BoatAt>;

/// `heading`: radians from level in the direction of travel, positive nose down, within -PI..=PI. The drawing mirrors it.
pub struct DolphinAt { pub pos: V2, pub heading: f64 }
pub fn dolphin_at(visit: &Visit, terrain: &Terrain, local_step: u64, i: usize) -> Option<DolphinAt>;   // i 0..3; None when not in a dive

// src/render/pixel/visitors/: Task 1 leaves these with empty bodies, already called from the hooks
boat::draw(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64, scene_seed: u64)  // hull, chain, anchor, sand; behind_fish
dolphins::draw(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64)               // bodies; behind_fish
dolphins::trail(c: &mut Canvas, e: &Env, visit: &Visit, local_step: u64)              // bubbles and splashes; after_bubbles
```

The terrain is `e.terrain`. All of these return at once for a visit of another kind.

## Facts and traps for everyone

- The waterline is the tank's top edge (`terrain.surface`, -8 mm on every fixture). Screens that show it start 8 mm **under** it, so nothing
  at or above the surface is ever seen. The backdrop's foam fills roughly the first 12 rows shown: a splash must be drawn there.
- In `row3`, `wide-left` and `wide-right` the laptop's top is 118-121 mm lower than the wide screen's: it can show the shade and the chain,
  never the hull.
- An art cell is about 1.4 mm on the externals and 1.48 mm on the laptop (`e.f.kx`, `e.f.ky`).
- Drawing is a pure function of its arguments. `Env::sees` checks x only. Never clamp a row to the canvas: docked's right external shares its columns with the laptop.
- `testrig::Rig::new(ppm, w, h)` gives a canvas and an `Env` (ppm 4.288 external, 7.442 laptop). `visitors/swordfish.rs` and
  `bottle.rs` show the usual tests: size, mirror, extent, bad positions draw nothing.
- Renders: `cargo run --release -- render-png --fixture docked --seed 11 --visitor boat --progress 0.3 --hour 12 --out DIR`, a fresh `DIR`
  under `~/.cache/fishlock-renders/visitors-02/<kind>/` each time. Judge `screenN.png`, not the overview, at noon and at 23:00.
- A forced visit goes left to right. Scheduled on docked, segment 0 (`--secs` = start + seconds into the visit; from the rolls, so check with
  `fishlock residents`): dolphins seed 0 at 40.4 s left to right, 15 at 38.3 s right to left; boat with an anchor roll 16 at 67.2 s left to
  right, 27 at 32.6 s right to left; boat without one 8 at 58.1 s left to right, 21 at 33.0 s right to left.

### Task 1: Schedule, fit and paths of both kinds, CLI, stubs
```task
model: sonnet
review: yes
needs: none
files: src/sim/, src/render/pixel/visitors/, src/render/pixel/mod.rs, src/cli.rs, tests/cost.rs
check: cargo test --lib -- visit sim::place residents cli:: && cargo test --test cross_process --test snapshot && cargo test --no-run
```
Everything but the drawing.

**Fit.** A screen shows the surface when it is no mirror and its `visible.y` is at most 12 mm below `World::surface`.
- Boat: tank at least 320 mm wide (`x_max - x_min`) and a screen that shows the surface.
- Dolphins: the screens that show the surface, are at least 320 mm wide, and whose highest ground over their whole visible width is at
  least 150 mm under the surface; none: unfit.
- Expected: dolphins on every fixture but `tiny`, `small` and `lowres`; the boat on every fixture but `small`.

**Boat** (`acts.rs`): 40 mm/s over the run above. Without an anchor that is all. With one:
- It brakes evenly over 2 s (40 mm) to stand still with the anchor's point exactly over `Anchor::x`. The anchor goes down from the surface at
  60 mm/s to the lowest ground within 10 mm of its column (`Terrain::ground_range`), lies there for `stay` steps (40-70 s), and comes up
  at the same speed. Then the boat pulls away over 2 s. Standing still, `x` is the same number every step.
- Column: 20 mm of free floor, at most 6 mm of variation, open water up to the surface: generalise `place::bottle_column`
  (`FloorPlan::reserve_scene`, `open_ground`, `distinct`). Vents do not matter here. The hull must be wholly in the tank when it stops
  (which side the column needs room on depends on the direction), and the column at least 40 mm from the column of a bottle already placed
  in an **earlier** slot of this scene, so the placing needs the visits so far.
- No column, or the visit would pass `MAX_RARE_STEPS` with the anchor: it passes without one. Docked with an anchor takes at most
  about 135 s.

**Dolphins** (`acts.rs`), one dive round centre `cx`, for left to right (mirror x for the other way):
- A line down at 55°, an arc of radius 45 mm, a line up at 55°, joined as tangents. The arc's centre is 79 mm under the surface. The first
  line meets the surface 110.3 mm before `cx` and is 128 mm long down to the arc, which it meets 36.9 mm before `cx` and 104.8 mm deep.
- The arc turns 470° (369 mm), not 110°: past the bottom, up, back over the top, down, past the bottom again, then out. The heading
  turns nose-up all the way, so at the top the dolphin is upside down.
- It starts and ends 34 mm of path above the surface (693 mm in all) at 150 mm/s, 5 mm a step. Dolphin `i` follows 18 steps after `i - 1`.
- Centres: per screen, `cx` may lie in `visible.x + 138 ..= visible.right() - 138`. Lay these ranges end to end from left to right (length L);
  dive `k` is at `(k + roll) / 3 * L` along them, counted from the side the pod comes from. So no dive is cut by a bezel.
- The visit lasts until the last bubble is gone: `2 * 195 + 2 * 18 +` one dive `+ 75` steps.

**The rest:**
- `visitor_at` is None for both. `Extent`: boat (80, 0, 45) round the surface; dolphins (38, 38, 38) round one body. `y` is the surface, `bob` 0.
- `Visit::steps` and `moving_steps` cover both. `forced`: P runs over `steps()`.
- Hash (`Scene::hash_into`): tag 2 for the boat, then whether there is an anchor and its fields; tag 3 for the dolphins, then the centres.
- `residents` report: `visit boat 67.2-190.4 left to right anchor 95.0-160.3 at x 412.0` (from leaving the hull to being back; nothing after the
  direction without one) and `visit dolphins 40.4-61.7 left to right dives 40.4 46.9 53.4 at x 210.0 480.0 900.0`.
- `USAGE` lists both names after `bottle`.
- `tests/cost.rs` and `render/pixel/mod.rs` only need to compile and pass; Task 5 adds the real cases.

**Tests** (extend `visitors/tests.rs`; its helpers that filter `kind != Bottle` mean "crosses the tank", so give that a name):
- The cuts and shares; every rare visit on every fixture x 200 seeds meets its fit, written in the test independently of the code; both kinds
  occur on `docked`, `row3`, `wide-right` and `mobile`; boats with and without an anchor occur; every existing schedule rule still holds.
- The boat moves one way, at most 40 mm/s, with no jump. At its first and last step hull **and** shade (its right edge at 300 mm deep) are
  outside the tank. It stops only with an anchor, which lands on free floor, never moves over 2 mm a step, and is back before the boat moves.
- Anchor columns keep 40 mm from an earlier bottle: put the bottle in by hand (no docked seed below 45 rolls an anchor after one).
- Dolphins: at most 5 mm a step; the heading matches the direction of movement through the arc; first and last step wholly above the surface;
  the body (38 mm round the centre) out of rock and sand; while under water inside one screen's x-range; the centres run in the visit's
  direction; the deepest point is 124 mm under the surface; the mirror holds.
- Hash: each new field changes it. Forced: both kinds at P 0, 0.5 and 1; None on `small`. CLI: the report's lines on a seed of each kind.

Done when the check passes and no pinned hash or snapshot was edited.

### Task 2: The boat's hull, chain and anchor
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/boat.rs, src/render/pixel/residents/flounder.rs, src/render/pixel/residents/mod.rs
check: cargo test --lib -- visitors::boat residents::
```
The look is in spec 2.4. The shade is Task 3's.

- **Hull:** 160 mm long, 45 mm deep at its lowest, of which about 26 rows are shown on an external. Drawn like the whale, per canvas cell
  from its mm (`Frame::col_x`, `row_y`), with `put`: it swims in front of rocks and crosses the bezel between the externals. It must read as a small
  boat's underside: keel line, rudder and propeller at the stern, bow and stern clearly different. Nearly black-blue, but
  a tone or two for the planks or the turn of the hull, and foam breaking along the waterline.
- **Propeller:** its phase comes from `at.x`, slow enough not to flicker at 40 mm/s.
- **Chain and anchor** are drawn before the hull, so they come out from behind it. The chain is 2 cells wide and runs from the hull to the
  anchor's ring in every canvas row between them, so it goes on across the bezel from the external to the laptop. Its links alternate by the
  distance from the anchor, so they travel with it and stand still when it lies.
- The anchor is a whole-cell sprite, 11 x 13 cells, hung above its lowest point (`Frame::first_row`, as `bottle.rs` does), its flukes a cell
  or two in the sand when it lies. Iron grey with a lit edge: on the laptop at 23:00 the water is as dark as the iron.
- **Sand puff** at landing: use the flounder's. Move the grain loop of `flounder::gliding` into a function that both call (column, step
  `k < PUFF_STEPS` from `landed`, and a key), keyed for the boat by the visit's start step plus something of its own. The flounder's
  pixels must not change. `residents::ground_foot` keeps it off the external above the laptop.

Tests: size and extent, mirrored for the other direction, the same mm outline at both densities within a cell, two steps at anchor after the
puff give the same canvas, chain without a gap from hull to anchor on a canvas showing both, on a canvas that ends above the floor
chain but no anchor and no sand, no chain without an anchor, bad positions draw nothing.

Done when it reads as a boat overhead at a glance, both ways, and the anchor as an anchor, hanging and lying, on an external and on the laptop.

### Task 3: The boat's shade
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/shade.rs, src/render/pixel/visitors/mod.rs, src/render/pixel/mod.rs, src/render/pixel/canvas.rs
check: cargo test --lib -- visitors::shade render::pixel::canvas render::pixel::tests::the_shade
```
Under the hull the light shafts go out (spec 2.4 "Shafts", spec 3 "The shade").

- **Second backdrop:** `backdrop::build_with(.., Paint { shafts: false, ..Paint::ALL })`, kept in `PixelRenderer`. Built on the first frame a boat is
  out and dropped on every rebuild and in `prepare`; a tank without a boat never builds it. A build takes 7-15 ms:
  fine once per boat, not once per frame. The light changes every 3 minutes at most, so a rebuild under a boat is rare.
- **Hook:** right after the backdrop is copied, before `visitors::behind_rocks`.
- **Band:** at depth `ry = y - f.surface` it covers the hull's 160 mm shifted right by `0.42 * ry`, whichever way the boat goes: the same
  lean as the shafts in `backdrop::water`.
- **Level:** inside the band each cell with a clear near mask is mixed towards the second backdrop and darkened by up to 12%, by a level that
  depends **only on its row**, full at the surface and 0 from 300 mm down. So between frames only the two edges change. A soft or
  dithered edge is fine if it is a few cells wide and fixed to the band or the canvas.
- `Canvas::get` and `is_near` exist only in tests. Add one `Canvas` method that does the whole cell operation against another canvas.

Tests, in `shade.rs`: rows deeper than 300 mm and near cells never change; the band leans right for both directions; inside it a shaft is gone near the
surface; a one-step move changes only columns near the edges. In `render/pixel/mod.rs`, names starting with `the_shade`: the second backdrop
is absent without a boat, built once, dropped by a light change; an incremental run equals a fresh draw across a light change under a boat.

Done when at noon the shafts visibly go out under the hull and come back behind it, with no hard box, on both externals; at 23:00 it may be faint.

### Task 4: The dolphin pod
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/dolphins.rs
check: cargo test --lib visitors::dolphins
```
The look is in spec 2.5.

- **Body:** 68 mm long, about 48 cells. For each canvas cell near `pos`, turn its offset into body coordinates (along, across) with the heading
  snapped to 16 directions, and look up the colour there. Mirror by the visit's direction. In the loop it turns over: the back faces the
  loop's centre.
- It moves 5 mm a step, so silhouette first: beak, curved dorsal fin, flukes; grey back, pale belly. The three beat out of phase. Check every
  one of the 16 headings for holes and stray cells; thin parts (beak, fin, flukes) break up first.
- **Trail:** each dolphin leaves a bubble every 4 steps while it is under water. A bubble born at step `b` starts at `dolphin_at(.., b, i)`,
  rises, wobbles, and is gone 75 steps later or when it reaches the surface. Walk only the last 75 steps. A pure function: vary with
  `crate::noise`, no RNG lane. Fade with `Canvas::blend`, not `creatures::bubble_colour`, which assumes open water behind.
- **Splash:** a few white cells for some steps where each dolphin passes the surface, in the foam rows (see the facts).

Tests: length at level, inside 38 mm of `pos` at every heading, no holes in the body at every heading, exact mirror, belly and back swap sides at the
top of the loop, bubbles only behind their dolphin and none after the visit's last step, splash only near a crossing of the surface, bad input
draws nothing.

Done when stills of a dive (going in, bottom, top of the loop, going out) read as dolphins at a glance, both ways, by day and at 23:00, on an
external and on `--fixture mobile`. The first dive is over by about 0.27 of the visit.

### Task 5: Whole-frame tests, cost gates, cross-process
```task
model: sonnet
review: no
needs: 2, 3, 4
files: src/render/pixel/mod.rs, src/render/pixel/visitors/, tests/cost.rs, tests/cross_process.rs, docs/superpowers/progress/FACTS.md
check: cargo test --lib -- render::pixel::tests::incremental render::pixel::tests::the_ && cargo test --test cross_process && cargo test --release --test cost -- --nocapture a_visitor_crossing
```
- **Incremental equals full**, on every docked screen, in separate `#[test]`s (they run in parallel) with `incremental_during_visit`: the boat passing right to left at 12 h; the anchor's landing and the boat pulling away at 12 and 23 h; the first dive with its trail,
  one direction at each hour. Pick windows of 300 steps or fewer round the event, found by scanning `boat_at`.
- **Seen where it should be** (names starting with `the_`): the hull on both docked externals and never on the laptop; an anchor over the laptop's floor
  on the laptop, with its chain on the external above and no sand there; the pod on both externals over a visit and never on the laptop.
- **Cost** (`a_visitor_crossing_stays_inside_the_frame_and_time_gates`): the formula with `half_w` in `run_picked` does not fit these kinds.
  Boat: one run with the hull 10% inside each external, and one per screen with `Detail::Boat` set by hand so that the anchor goes down over that
  screen's middle as the run starts. Dolphins: 10 s from the start of a dive, with centres set by hand on that external; on the laptop any part of the
  visit will do. Same gates: no frame over 40% of an external, p99 draw 4 ms. A gate that fails is fixed in the drawing, never in
  the limit.
- **Cross-process:** add docked seeds 16 (boat) and 0 (dolphins) at a step inside each visit to `rare_visitors_are_the_same_in_two_processes`.
- Append each kind's mean and worst damage per screen and the p99 to `FACTS.md`, one bullet per kind.

Done when the check passes and `fishlock residents` on docked seeds 0 and 16 matches what `render-png --secs` shows at those times.
