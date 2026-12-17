# Phase 04 — Life

Spec §3 (steps 5, 6, home regions), §4 (except visitors and jellyfish).

## Files

- Create `src/render/pixel/{fish,plants,creatures}.rs`; delete `src/render/pixel/sprites.rs`
- Modify `src/sim/{mod,scene,step}.rs`, `src/render/pixel/mod.rs`, `tests/{budget,invariants,snapshot}.rs`; create `tests/cost.rs`

## Interfaces

```rust
#[repr(u8)] pub enum Species { Tetra, Silver, Clown, Tang, Butterfly, Idol, Parrot, Puffer, Angler }
pub struct Fish { pos, vel, species, school: u16 /* 0 = none */, len, pub facing: f64, pub phase: f64,
                  pub home: RectMm, pub hidden_steps: u32, pub force: V2 }
pub struct Plant { pub kind: PlantKind /* Kelp, GiantKelp, Broad, Tuft */, x, base_y, height, phase, pub palette: u8 }
pub struct Eel { pub x: f64, pub base_y: f64, pub height: f64, pub out: f64, pub phase: f64 }
// State gains eels: Vec<Eel>, crab: Option<Crab>
/// Test hook: same scene with the population forced (67 fish).
pub fn new_scene_with(world, seed, segment, population: Option<usize>) -> State
```

Species length, height and speed come from the mockup's `SP` table and `add(...)` calls (×1.5 to mm). The sim owns the
table; the renderer's frames must match `len` (test).

## Task 1: fish renderer

First, so no later task spawns a species the renderer can't draw. The species table (all nine) goes into the sim now;
`new_scene` keeps v1's population, mapped to Tetra, Clown and Idol.

Port `mk`, `el`, `SP`, `SILV`, `spr`: 4 frames per species built once, turn squash from `facing`, coloured through `lit`.
- [ ] Tests: frame size matches `len`; eye visible in every frame; mirrored and squashed draws stay in bounds.
- [ ] Contact sheet: `render-png --sheet` writes every species × 4 frames × 3 facings at 8× scale. Look at it.
- [ ] Commit `feat(render): nine fish species with swim and turn animation`

## Task 2: population and homes

- [ ] Spec §3 step 6 and the home table. `area_m2` is `world.water_area_mm2() / 1e6`. Tests: counts (docked 49±2, row3 51±2, wide-right 36±2, mobile 10) excluding
  clownfish and angler; two clownfish per anemone; angler only in deep zones; spawn positions shown by a screen and not
  solid; long fish homes span a run of tall screens, bezels included, and exclude the docked laptop.
- [ ] Commit `feat(sim): species, schools and home regions`

## Task 3: motion

- [ ] Facing turn (0.4 s), pair forces every 3rd step and held, home push (30 mm, at most a quarter of the region) and hard
  limit, hidden-water steering after 4 s, eels, crab. Solo fish keep the mockup's personal space. Everything in `hash()`.
- [ ] Tests: determinism and segment tests; 1 h invariants on `docked`, `mobile`, `wide-right`, `row3`: never solid, always
  in home, hidden ≤ 15 s in a row, schools cohesive as today; a fish placed near an eel makes it retract;
  release: 67 fish, one segment < 0.5 s on `row3` **and** `docked`. **Measure this first**; if over, 6 Hz forces, then
  profile (`ground()` LUT, per-school lists) before anything else.
- [ ] Commit `feat(sim): turning, homes, hidden water, eels and crab`

## Task 4: plant generation

- [ ] Spec §3 step 5, replacing v1's random plants. Tests, all fixtures × 50 seeds: counts (kelp + broad-leaf one per 70 mm of shown
  width, tufts one per 45 mm, ±20% where floor is short); none in a set piece's central half, over the chest or the crab path;
  roots on shown ground; giant kelp only in a deep zone under another screen (so only `docked`), top at 40–70% of that
  screen's height. Until Task 5 the old plant drawing may render all kinds.
- [ ] Commit `feat(scene): kelp, broad-leaf and tufts placed by rules`

## Task 5: plants, anemones, small creatures

Port `drawKelp` (stems from mm so giant kelp is continuous across screens), `drawBroad`, `drawTuft`, `drawAnem`, eels, crab,
bubbles (3 sizes, chest bursts), far fish shoals (two per 800 mm of tank, from time and seed only, behind the near mask).
Plants keep the 10 Hz tick. Draw order: spec §6.
- [ ] Tests: incremental = full over 300 frames on `docked` and `wide-right`; kelp centre line matches across art 6 / 11
  within 1 art px; plants rooted in ground.
- [ ] Commit `feat(render): kelp, plants, anemones, eels, crab and bubbles`

## Task 6: cost gates and look

- [ ] `tests/cost.rs` (release-only): spec §8 cost gates on `docked` at 12 and 23; print the numbers. If over: smaller sway
  first, then fewer plants; never bigger tiles or weaker gates.
- [ ] Renders: 7 fixtures × 3 hours × 2 seeds, plus 8 consecutive frames (`--secs` in 0.2 s steps) for motion. Opus look
  review against the mockup. Re-bless snapshots. Commit. `scripts/install.sh`.

## Phase gate

Tests green; smoke CPU per saver recorded in the progress file next to phase 01's number; installed; Opus review.
