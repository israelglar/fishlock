# Phase 02 — Canvas, light, terrain, backdrop

Spec §2, §5, §6. After this phase the tank has the new water, light by clock and shaped ground, with v1 fish and plants.

## Files

- Create `src/noise.rs`, `src/terrain.rs`, `src/daylight.rs` (wall clock → quantised hour),
  `src/render/pixel/{canvas,light}.rs`
- Rewrite `src/render/pixel/{backdrop,mod}.rs`
- Modify `src/render/mod.rs`, `src/render/calibrate.rs`, `src/sim/{mod,scene,step}.rs`, `src/saver.rs`, `src/cli.rs`,
  `tests/{snapshot,invariants}.rs`

## Interfaces

```rust
// noise.rs — ports of the mockup's h2, n1, f1, n2, B/bay
pub fn hash2(x: i32, y: i32) -> f64; pub fn n1(x: f64, seed: i32) -> f64; pub fn f1(x: f64, seed: i32) -> f64;
pub fn n2(x: f64, y: f64, seed: i32) -> f64; pub fn bayer(x: i32, y: i32) -> f64;
// terrain.rs
pub struct Zone { pub x0: f64, pub x1: f64, pub floor_y: f64, pub depth: f64, pub deep: bool }
pub struct Cliff { pub x: f64, pub top_y: f64, pub bottom_y: f64, pub low_side: f64 /* -1 left, 1 right */ }
pub struct Terrain { pub surface: f64, pub x_min: f64, pub x_max: f64, pub depth_span: f64, /* private LUTs */ }
impl Terrain {
  pub fn new(world: &World, seed: u64) -> Terrain;
  pub fn ground(&self, x: f64) -> f64;            // y of the ground line, LUT at 1 mm, linear between
  pub fn solid(&self, x: f64, y: f64) -> bool;    // y >= ground(x) or inside a cliff wall
  pub fn shown(&self, x: f64) -> bool;            // the floor-defining screen shows this column
  pub fn rocky(&self, x: f64, y: f64) -> bool;    // rock instead of sand near cliff lips (mockup `lip`)
  pub fn zones(&self) -> &[Zone]; pub fn cliffs(&self) -> &[Cliff];
}
// State gains `pub terrain: std::sync::Arc<Terrain>` and `pub scene_seed: u64`
// light.rs
pub struct Light { pub top: [f32;3], pub mid: [f32;3], pub deep: [f32;3], pub tint: [f32;3], pub shaft: f32, pub night: f32, /* depth ramp */ }
impl Light { pub fn at(hour: f64) -> Light; pub fn water(&self, t: f64) -> Rgb; pub fn lit(&self, c: Rgb, t: f64, haze: f32) -> Rgb; }
// canvas.rs
pub struct Canvas { pub w: i32, pub h: i32, /* px: Vec<u32>, near: Vec<bool> */ }
impl Canvas { put, blend, glow, poly, line, copy_from(&backdrop); pub fn diff(&self, prev: &Canvas) -> Vec<RectPx /* art px */>;
              pub fn upscale(&self, r: RectPx, art: i32, fb: &mut Framebuffer); }
// render/mod.rs
pub trait Renderer { fn prepare(&mut self, &World, &Viewport); fn invalidate(&mut self);
                     fn draw(&mut self, &State, hour: f64, &mut Framebuffer) -> Vec<RectPx>; }
// daylight.rs
pub const LIGHT_STEP_MIN: u32 = 3;
pub fn hour_at(unix_ns: u64) -> f64;   // FISHLOCK_HOUR override; local time; floor to 3 min; 12.0 on failure
```

`t` (depth, 0..1) = `(y_mm − surface) / depth_span`, `depth_span = max(deepest visible bottom − surface, 420)`. Docked then
matches the mockup's gradient, and shallow tanks stay bright.

## Task 1: noise + light

- [ ] Tests: noise in [0,1), fixed values for a few inputs (compute them by running the mockup's functions in `node`);
  negative coordinates work; `Light::at` at each `TOD` keyframe equals the table; continuous across midnight; `hour_at`
  floors to 3 min, honours the override, rejects junk values (→ real clock).
- [ ] Port `TOD`, `setTod`, `waterF`, `lit`. Commit `feat(render): clock light and noise`

## Task 2: terrain

Follow spec §2 exactly. Noise inputs in mm, offset by a seed-derived shift. Cliff wall thickness from the mockup's `wl`/`wr`
(×1.5) as a function of y between `top_y` and `bottom_y`. LUTs for ground and for wall thickness, built once.

- [ ] Tests on all fixtures × 20 seeds: in shown columns `floor(x) − 20 − slope ≤ ground(x) ≤ floor(x) − 3`, so ground is
  visible on the defining screen; `docked` has 3 zones, only the laptop's is deep, 2 cliffs; `row3`, `wide-right`,
  `wide-left` have 1 zone, not deep, no cliff, and no trough: |ground(x) − ground(x+1)| ≤ 3 mm everywhere; a 40 mm step
  (custom profile) gives a slope and one zone; `solid` is true in walls and below ground, false in open water; empty
  world and a 10 mm tall screen don't panic; same inputs → same LUT.
- [ ] Commit `feat: shaped terrain with slopes, cliffs and zones`

## Task 3: sim on terrain

- [ ] `State.terrain` built in `new_scene` from `mix(seed, segment)`. `avoid`, `confine`, bubbles and plant roots use
  `ground`/`solid`. Port the cliff-teleport test. Invariants test: no fish where `solid`, 1 h, on `docked`, `mobile`,
  `wide-right`. The v1 backdrop still draws `world.floor`, so in this task also build it from `state.terrain` (in `draw`,
  since `prepare` has no `State`) and re-bless the docked snapshot; otherwise plants float and the tree is red. Fast-forward still far below 0.5 s (`tests/budget.rs`). Commit `feat(sim): terrain is the solid boundary`

## Task 4: canvas and diff

- [ ] Tests: `diff` of equal canvases is empty; random single-pixel edits are always covered; rects don't overlap, stay in
  bounds, and horizontal runs with equal x/w on adjacent tile rows are joined; `upscale` at art 6 and 11 with a width that
  isn't a multiple (2560/6) clips the last column; `near` mask blocks `put_far`.
- [ ] Commit `feat(render): art-resolution canvas with exact tile diff`

## Task 5: backdrop and renderer

Port from `build()`: dithered water, waterline, light shafts, far ridges (spec §6 "Far ridges follow the zones"), far kelp,
then terrain with sand, pebbles, moss and rock (`rockC`, `SAND`, `ROCK`, `MOSS`). Everything here is computed from the mm
centre of each art pixel; only the dither uses art coordinates. Terrain pixels set the near mask.

`PixelRenderer::draw`: rebuild backdrop if segment, light step or scene seed changed → compose → diff → upscale → device
rects; `invalidate` and the first draw return the full frame. A light step with identical colours (steady day/night) must
not rebuild. v1 fish, plants and bubbles keep their looks, drawn on the canvas through `lit`.

- [ ] Tests: the old incremental = full, damage-covers-changes and segment tests ported, plus a light step in the middle of
  a run; unchanged state → empty damage; unchanged state after `invalidate()` → full frame; continuity test from spec §8
  (same mm area through two `Viewport`s with art 6 and 11: ridge heights within 1 art px, undithered colours equal);
  release-only: backdrop build ≤ 100 ms on every fixture screen.
- [ ] `render-png --hour H` (default 12). Saver passes `hour_at(now_ns())`. Calibrate ignores the hour.
- [ ] **Look** at `render-png` for `docked`, `wide-right`, `row3`, `mobile` at 12, 18.5 and 23 next to mockup screenshots
  (`FACTS.md` says how to take them). Fix what is off. Re-bless the snapshots: docked at 12 and 23, `wide-right` at 12.
- [ ] Commit `feat(render): dithered water, light shafts, ridges and terrain`

## Phase gate

All tests green in debug and release; smoke passes; Opus review of diff **and renders**. No install.
