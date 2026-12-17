# Phase 05 — Magic

Spec §3 step 7, §4 visitors, §5 night glows.

## Files

Modify `src/sim/{mod,scene,step}.rs`, `src/render/pixel/{creatures,mod}.rs`, `src/cli.rs`, `tests/{cost,invariants,snapshot}.rs`

## Interfaces

```rust
pub struct Jelly { pub pos: V2, pub phase: f64, pub palette: u8, pub deep: bool }
pub enum VisitorKind { Whale, Turtle }
pub struct Visit { pub kind: VisitorKind, pub start_step: u64, pub y: f64, pub left_to_right: bool }
// Scene gains visits: Vec<Visit>, sorted. A visitor's position is a pure function of (visit, local_step): no sim state.
pub fn visitor_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<V2>
```

## Task 1: jellyfish

- [ ] Count: 1 per 250 mm of shown width, at most 6; ones in deep zones are always visible (test both). Rise and drift as in the mockup's `step`, wrap inside their zone, stay out of solid ground (test, 1 h). Port `drawJel`:
  translucent, dithered glow by `night`; non-deep ones fade in with `night` (none at noon). Commit
  `feat: jellyfish that glow at night`

## Task 2: glows and plankton

- [ ] Angler lure light, glowing corals (`scene.corals[].glows`), plankton twinkle by night and faint motes by day, chest glint.
  Glows are drawn last. Commit `feat(render): night glow, plankton and lure light`

## Task 3: visitors

- [ ] Schedule per spec §4. Tests over 200 seeds: first start 20–90 s; gaps 4–8 min; none in the last 60 s; whale only if the
  tank ≥ 800 mm wide; depth rule; off-screen at start and end. Port `drawWhale` (shape from mm, so it lines up across
  bezels and different art sizes; behind the near mask) and `drawTurtle`. Both face their direction.
- [ ] `render-png --visitor whale|turtle --progress 0..1` forces one for inspection. Continuity test: whale outline through art
  6 and 11 viewports within 1 art px.
- [ ] Commit `feat: whale and turtle visits`

## Task 4: cost, look, install

- [ ] Cost gates still pass without a visitor; print numbers with one (no gate, but the whole-frame fallback must not trigger
  on externals: max < 40%). Compose + diff p99 ≤ 4 ms.
- [ ] Renders: 7 fixtures at 12, 18.5, 21, 23; whale at 0.25/0.5/0.75 on `docked`, `row3`, `wide-right`; turtle on `mobile`. Opus
  look review. Re-bless. Commit. `scripts/install.sh`.

## Phase gate

As phase 04.
