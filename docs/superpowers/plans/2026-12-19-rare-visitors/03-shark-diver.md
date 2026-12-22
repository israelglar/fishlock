# Phase 03 — The shark with its bait ball and the puffer, the tiny diver

Spec: `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`, sections 2.6, 2.7, 3 (its table, "Across bezels"), 4, 5, 7.
Read the sections of your task; this file wins where they differ.

**Goal:** the last two rare kinds can take a whale's or turtle's slot, and the tank reacts to them: schools bunch up and the pufferfish swells
near the shark, the chest opens for the diver. Phases 01 and 02 built the scheme: `src/sim/visitors/` (`mod.rs` schedule, `place.rs` fit,
`acts.rs` what a visitor does) and `src/render/pixel/visitors/` (a file per kind, hooks into `compose`).

## Decisions

- Rolls 0.27-0.31 are the shark, 0.35-0.36 the diver. `RARE_LANE` (`0xF15B_0020`), `DETAIL_LANE`, the other cuts and "always three detail
  rolls" stay. Seed 7 rolls neither, so **no pinned hash and no snapshot may change in this phase**: if one does, it is a bug.
- **Fear starts before the shark is in the tank.** `shark_at` follows its line on both sides of the visit while its centre is less than 260 mm outside the
  tank (110 steps before the start and after the end). Otherwise a puffer near the edge would go from normal to round in one frame.
- **The diver hovers beside the chest, not over it:** 28 mm to the side he comes from, 45 mm above the chest's ground. Above it he would cover the lid.
  He faces the chest all the time and leaves over it, up the other side.
- The diver's lid wins over 11:11's, the resident lid's and the octopus's. The resident lid's **bubble** does not stop for him: it would vanish half way up.
  The octopus ducks before he opens the chest instead of vanishing.

## Interfaces (Task 1 makes them; all from `crate::sim`)

```rust
pub enum VisitorKind { Whale, Turtle, Manta, Swordfish, Bottle, Boat, Dolphins, Shark, Diver }   // this order: `kind as u64` is hashed
Detail::Diver { piece: usize, enter: V2, hover: V2, leave: V2 }     // the shark has Detail::None

pub fn shark_at(visits: &[Visit], terrain: &Terrain, local_step: u64) -> Option<V2>;   // bob included; equals visitor_at during the visit
pub fn fear(shark: Option<V2>, p: V2) -> f64;                       // ((260 - distance) / 104).clamp(0, 1); 0 for None

/// `pos`: the middle of the body. `heading`: radians from level the way he faces, positive nose down (as `DolphinAt`). `lid`: rows, 0..=4.
pub struct DiverAt { pub pos: V2, pub heading: f64, pub faces_right: bool, pub working: bool, pub lid: i32, pub glint: bool }
pub fn diver_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<DiverAt>;
/// First and last step of the segment at which the diver holds the lid open (`lid` > 0).
pub fn lid_window(visit: &Visit, terrain: &Terrain) -> Option<(u64, u64)>;

// src/render/pixel/visitors/: Task 1 leaves these with empty bodies, already called
shark::draw(c, e, pos: V2, t: f64, left_to_right: bool)             // like whale::draw; from behind_rocks
diver::lid(c, e, state)      // new hook visitors::after_details, right after residents::after_details
diver::draw(c, e, state)     // new hook visitors::after_crab, right after residents::after_crab (before the tufts)
diver::breath(c, e, state)   // visitors::after_bubbles
diver::glints(c, e, state)   // new hook visitors::halos, right after elevens::halos
```

## Facts and traps for everyone

- The waterline is the tank's top edge (`terrain.surface`, -8 mm); screens that show it start 8 mm under it. An art cell is about 1.4 mm on the
  externals, 1.48 mm on the laptop (`e.f.kx`, `e.f.ky`).
- On `docked` the chest is always on the laptop and the shark's band is only on the externals: the laptop never shows the shark. The diver comes
  down the right external, disappears for about 3 s behind the bezels, and works on the laptop.
- Drawing is a pure function of its arguments. `Env::sees` checks x only, and docked's right external shares its columns with the laptop: never clamp
  a row to the canvas, and return when the chest's ground row is past it.
- Scheduled on docked, segment 0 (`--secs` = start + seconds into the visit; from the rolls, check with `fishlock residents`): shark seed 85 at 70.8 s
  and 69 at 84.3 s, both right to left, 76 at 415.1 s and 45 at 430.5 s left to right; diver 24 at 59.8 s and 81 at 349.4 s left to right, 60 at 378.0 s right to left.
- Seeds that tests use and that now hold one, docked segment 0: shark in 0 (1401.9 s), 2 (667.5 s), 17 (1282.1 s), 27 (1282.1 s); diver in
  2 (1418.9 s) and 10 (1190.2 s). From 4 s before a shark on, the schools of that scene swim differently for the rest of the segment.
- Renders: `cargo run --release -- render-png --fixture docked --seed 3 --visitor shark --progress 0.3 --hour 12 --out DIR`, a fresh `DIR` under
  `~/.cache/fishlock-renders/visitors-03/<kind>/` each time. Judge `screenN.png`, not the overview, at noon and at 23:00.

### Task 1: Schedule, fit and paths of both kinds, CLI, stubs
```task
model: sonnet
review: yes
needs: none
files: src/sim/mod.rs, src/sim/place.rs, src/sim/visitors/, src/render/pixel/visitors/, src/render/pixel/mod.rs, src/cli.rs
check: cargo test --lib -- visit sim::place cli:: && cargo test --test snapshot && cargo test --no-run
```
Everything but the drawing and the fish's reaction.

**Shark:** a straight crossing (`visitor_at`, `crossing_steps`) at 45 mm/s. Extent (95, 34, 26), bob 6 mm at 0.3 rad/s. Tank at least 500 mm
wide and a real band, as the manta; it swims in the upper half of the band, as the whale (`y_roll * 0.5`).

**Diver, fit:**
- The scene has a chest (`PieceKind::Chest`), and the hover point is at least 60 mm under the surface (this rules out `small`).
- Entry on the visit's side (left to right: from the left), at the surface, `d` mm further out than the hover point; `d` is the first of 160, 120, 80, 40, 0
  whose straight line has water 12 mm to either side and 12 mm below, all along, and stays 15 mm inside the tank. Side blocked: try the other one, and
  set the visit's `left_to_right` to the side really used. None: unfit.
- `leave` by the same rule on the other side of the chest, from the same hover point; blocked: `leave = enter`, and he turns round while upright.
- Measured with these numbers over 200 scenes: every scene with a chest has a side to enter (docked 200, row3 148, mobile 65); both are free in 200, 142 and 56.

**Diver, act** (`acts.rs`): 45 mm/s along the line, starting 20 mm of path above the surface so that he never pops in. He brakes evenly over the last 1 s to
stand exactly on `hover`. Then he works: 45 steps to steady (over the first 36 he turns from nose down through level to upright, heading -PI/2), 18 steps
in which the lid rises to 4 rows, 150 steps open with `glint` true, 18 steps closing. He stands dead still while he works. Then he turns to
his way out over 15 steps, gets up to speed over 1 s, and ends 20 mm above the surface. `Visit::steps` adds 60 steps for his last bubbles; `diver_at` is None in
them. About 38 s on docked, the lid open from 0.42 to 0.57 of it.

**The rest:**
- `visitor_at` is None for the diver. Its `Extent` is (16, 16, 16) round the body, `y` the surface, `bob` 0.
- Hash (`Scene::hash_into`): tag 4 for the diver, then every field.
- `residents` report: the shark's line as the manta's; `visit diver 59.8-98.1 left to right lid 75.6-81.8 at x 1000.0` (the lid's window, the chest's x).
- `USAGE` lists both names after `dolphins`. The CLI test uses `shark` as the wrong visitor name: take another word (`--resident shark` stays wrong).

**Tests:** extend the ones that name kinds (`crosses`, the cuts and shares, the 200-seed fit test, body inside the visible rows, forced to any point, hash
fields, the report). The report test wants every kind among its seeds: add docked 69 and 24. New: `shark_at` equals `visitor_at` during the visit, goes
on without a jump on both sides and is None beyond; `fear` at 0, 156, 208, 260 mm and None; the diver moves at most 1.6 mm a step, both his lines are
clear of rock, the lid is shut outside `lid_window` and moves at most one row a step, and he stands still on `hover` while `working`.

### Task 2: Schools bunch into a bait ball near the shark
```task
model: sonnet
review: yes
needs: 1
files: src/sim/steer.rs, src/sim/step.rs
check: cargo test --lib sim::steer && cargo test --test motion --test invariants --test snapshot
```
`hold_forces` gets the shark's position (`Option<V2>`), which `step` takes from `shark_at` at the step it computes forces for. In `school`, with `k` the fear at the
school's centre, both `COHESION` numbers are multiplied by `1 + 3k` and `APART` by `1 - 0.5k`. Nothing else changes: speed limits, homes, walls,
loners, the draws from `State::rng`. No new state. Do not pull harder: x8 gave 5-8 mm, a blob instead of a ball (measured in phase 00).

With `k` 0 the forces must be bit for bit today's: seed 7's pinned hashes depend on it.

**Tests:**
- With no shark, and with one 300 mm from every fish, the forces have the same bits.
- `docked`, `row3` and `wide-right`, seeds 1-8, `Sim::with_forced_visit(world, seed, 300, Shark, 0.0)` against the same tank with its visits cleared:
  over the steps in which a school's centre has been within 156 mm of the shark for at least 2 s, the fish's mean distance from their school's centre is under 15 mm
  (prototype: 11.6, against 25 without a reaction). A minute after the shark it is within 25% of the other tank's, both averaged over all tanks.
- In those runs no fish is in rock, outside its home, or hidden for more than 15 s. The hidden rule leaves out clownfish and anglers.
- Two sims reach the same `State::hash` half way through a shark, one stepped and one built at that step.

### Task 3: Draw the shark
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/shark.rs
check: cargo test --lib visitors::shark
```
Spec 2.6. A dark shape far behind the rocks, 190 mm long, facing the way it swims: torpedo body with a pointed snout, tall dorsal fin, long pectoral fin, upright
sickle tail with the longer upper lobe, a lighter belly, one eye. It must say "shark" at a glance, not "whale" or "dolphin": the dorsal fin and the tail do that.

- Draw as `whale.rs` does: per canvas cell from its mm, so it lines up across a bezel and on screens whose art pixels differ; colours are shares of
  `e.light.water(depth)` through `mul`; written with `put_far`, so rock and wreck hide it.
- The tail sweeps slowly (about 0.5 Hz) and the bend dies out towards the head. From the side a sweep makes the tail shorter and longer; it does not go up and down as a whale's.
- It must stay readable at 23:00. `visitors::swordfish::edge` is `pub(super)`: use it for the outline.

**Tests**, as in `whale.rs` and `manta.rs`: it stays inside `Extent` through a whole beat, is mirrored for the other direction, never writes on near cells, has the same
size in mm at both densities, and draws nothing at a position that is not finite or is off the screen.

### Task 4: The pufferfish puffs up
```task
model: opus
review: no
needs: 1
files: src/render/pixel/fish.rs, src/render/pixel/mod.rs
check: cargo test --lib render::pixel::fish && cargo test --test snapshot
```
Three sizes of `Species::Puffer`: normal (today's sprite, not a cell changed), half, and round with spines. The size is `(fear * 2).round()` at the fish's own position,
worked out in `PixelRenderer::fish` from `shark_at`. Only the drawing changes: `Fish::len` and the steering stay, and the sprite stays centred on `pos`. Babies
(`draw_baby`) never puff. Hearts and the cleaner's host never use a puffer.

- Normal is 17 x 13 cells plus a 4-cell tail. Aim at about 17 rows for the half size and a near-circle of about 20 cells plus 1-cell spines for the round one. Tail, pectoral fin and eye
  keep their size, so they look tiny on the ball; more white belly shows. Same palette, four swim frames each, built once like `atlas`.
- `build` takes its measures from `sp.spec()`: let it take them as arguments rather than copying it. `stamp` squashes a turning fish; a ball turning must still look round enough.
- `sheet()` gets two more rows for the puffed sizes (its test counts the rows): that is how to judge them (`render-png --sheet --out DIR`). Then look at one
  in the tank next to a forced shark, at noon and at 23:00.

**Tests:** the other species and the normal puffer have today's cells; each size is larger than the one before and in one piece with its spines; the size follows the fear at its
two thresholds (distances 182 and 234 mm); without a shark a frame is today's; a puffer baby near a shark is drawn as without one.

### Task 5: Draw the diver, and hand him the chest's lid
```task
model: opus
review: no
needs: 1
files: src/render/pixel/visitors/diver.rs, src/render/pixel/elevens.rs, src/render/pixel/residents/
check: cargo test --lib -- visitors::diver elevens residents
```
Spec 2.7. **The diver:** about 20 x 9 cells: dark suit, yellow tank on his back, mask with a light glass, two fins kicking (slowly while he works). He swims nearly straight down on docked,
at 40-60 degrees in shallow tanks, and stands upright at the chest, so draw him like the dolphins: each cell turned into body coordinates, the heading snapped to 16
directions and the centre to a cell (`visitors/dolphins.rs`, `body`). Upright, an arm reaches towards the lid while it is open. At 23:00 the laptop's water is as dark as his
suit: give him light edges there (FACTS, "a dark visitor needs lit edges").

**His breath:** every 60 steps a burst of 3-4 small bubbles from his mask, rising with a sway and fading within 60 steps. Each burst starts where the mask was at that
step (`diver_at` of the past step), and goes on after he has left. `creatures::bubble_cells` and `bubble_colour` exist.

**The lid:** `elevens::chest_lid` with `DiverAt::lid` rows and the warm light of 11:11 (`CRACK`, `CRACK_A`). With 4 rows there is a real gap: light `chest::mouth(open)` too, as the
octopus darkens it. While `glint` is true, glints (`glow::glint_at`) go round `chest::glint_spots()`, a new one every 10-15 steps, late with the halos.

**One lid at a time.** While `DiverAt::lid` > 0 for that piece:
- `elevens::details` and `elevens::halos` skip the chest; the other pieces keep their 11:11.
- `residents::lid::draw` draws nothing, but `lid::bubble` goes on: the two share the helper `chest`, so split its test.
- `octopus::peek` in a chest treats `lid_window` as an end of its peek: `k`, the steps from the nearer end, also counts down to the window's first step and up from
  its last one, so the head sinks before he opens the chest and rises after he has shut it. Inside the window it draws nothing.
- Outside a diver's visit all three draw exactly what they draw today.

**Tests:** he stays inside `Extent` at all 16 headings and is mirrored when he faces left; nothing of him, his lid or his glints is on docked's external above the chest while he works;
the chest shows exactly one lid when his window meets 11:11, a burp and a peek (three hand-made scenes); the lid is shut the step before and after his window; no frame shows
a burst before it was breathed.

### Task 6: Whole frames, cost, start-up and two processes
```task
model: sonnet
review: no
needs: 2, 3, 4, 5
files: src/render/pixel/mod.rs, tests/
check: cargo test --lib render::pixel::tests && cargo test --test cross_process && cargo test --release --test budget --test cost
```
Tests only. A fault they find in the code is reported, not worked around.

- **Whole frames** (`render/pixel/mod.rs`, with `incremental_during_visit` and `incremental_with`): incremental equals full redraw as the shark crosses (left to right at noon, right to
  left at 23:00) and through the diver's lid opening and closing, noon and 23:00. A diver cannot be mirrored with `left_to_right` alone: for right to left take
  the scheduled visit of docked seed 60 and set its `start_step` to 0. The shark shows on both docked externals and never on the laptop (`changed_by`).
- **Cost** (`tests/cost.rs`; phase 04 has just changed it, so read it as it is):
  - The shark moves the fish, so visits must be settled **before** the sim advances: build it at step 0, clear or replace the scene's visits, then `advance_to(start)`. This goes for
    `run_picked`, `quiet_sim` and the sims given to `first_arrival`. The limits are for a tank without visitors, and seed 2 has a shark at 667 s. No number of the quiet and
    resident gates may change from this; check it against a run before your edit. Same seeds, same limits.
  - `crossing_visit`: the shark is right in the general arm. The diver needs his own, made with `forced_visit`: on an external his visit starts with the run; on the laptop the lid starts
    to open 2 s into the run.
  - Gates for both kinds as for the others: no frame over `FULL_FRAME` on an external, draw p99 within `DRAW_P99_MS`. Print mean and worst.
- **Start-up** (`tests/budget.rs`): a whole segment with a shark, `docked` and `row3`, fast-forwards under 0.5 s, best of three.
- **Two processes** (`rare_visitors_are_the_same_in_two_processes`): add docked 69 with the shark and 24 with the diver. Hash the shark 20 s into its visit, when the schools have reacted.
