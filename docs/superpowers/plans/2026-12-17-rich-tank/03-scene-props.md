# Phase 03 — Scene generation and props

Spec §3 (steps 1, 4 and the reservations in 2, 3), §6 files. After this phase the tank has its wreck, temple, arch, chest
and reefs on every layout.

## Files

- Create `src/sim/place.rs` (floor allocator and rules), `src/render/pixel/props.rs`
- Modify `src/sim/{mod,scene}.rs`, `src/render/pixel/{backdrop,mod}.rs`

## Interfaces

```rust
pub enum PieceKind { Wreck, Temple, Arch, Chest }
pub enum CoralKind { Branch, Brain, Tube, Fan, Table }
pub struct Piece { pub kind: PieceKind, pub x: f64 /* footprint centre */, pub flip: bool, pub seed: u64 }
pub struct Boulder { pub x: f64, pub rx: f64, pub ry: f64, pub seed: u64 }
pub struct Coral { pub kind: CoralKind, pub x: f64, pub base_y: f64, pub size: f64, pub palette: u8, pub seed: u64, pub glows: bool }
pub struct Scene { pub pieces: Vec<Piece>, pub boulders: Vec<Boulder>, pub corals: Vec<Coral>,
                   pub anemones: Vec<f64>, pub eels: Vec<f64>, pub crab: Option<(f64, f64)>, pub vents: Vec<f64> }
// State gains `pub scene: Arc<Scene>`. Phase 03 fills everything; anemones/eels/crab are only reserved, drawn in phase 04.
/// Free floor intervals: take(width, filter) picks a seeded position inside one screen's visible x-range.
pub struct FloorPlan { .. }
```

## Task 1: floor plan and set pieces

- [x] Tests, all 7 fixtures × 50 seeds: at most the spec's count, and equal to it in ≥ 90% of seeds on `docked`, `row3`, `wide-right`; footprints per spec; whole footprint (width **and** height above ground)
  visible on one screen; no overlap; ≥ 1 piece; no duplicates; wreck/temple never in a deep zone; docked's laptop gets the
  chest; pieces avoid cliff lips (within 45 mm) and rest on ground that varies ≤ 8 mm under them (flatten the terrain
  LUT under a piece if needed, keeping it visible).
- [x] Commit `feat(scene): set pieces placed by rules`

## Task 2: animals' floor, anemones, reef, vents

- [x] Order and sizes per spec §3 steps 2–4 and 8. Tests: crab and eels present in ≥ 90% of seeds on `docked`, `wide-right`,
  `row3`; ≥ 1 anemone everywhere (on a small floor, if the first anemone
  has no slot, drop the crab, then the eels, and retry); clusters ≤ 60% of the remaining floor; ≤ 6 `glows`; chest has a vent; everything
  inside `x_min..x_max` and on shown floor; scene identical for identical inputs.
- [x] Commit `feat(scene): reefs, anemones and reserved floor`

## Task 3: props renderer

Port `boulder`, `branch`, `brain`, `tubes`, `fan`, `table`, `wreck`, `ruins`, `chest`, starfish. New: the arch, two uneven
rock pillars and a bridging top in `rockC` + `MOSS`, about 100×73 art px, with a passage at least 35 art px wide that is **not**
near-masked, so fish show through. Mockup randomness (`R()`) becomes `Rng::new(item.seed)`, so every item looks the same on
every screen and frame. Draw onto the backdrop with the near mask set. `flip` mirrors wreck and temple.

- [x] Tests: each prop stays inside its spec footprint (±6 mm; the wreck's bowsprit and mast count: scale or crop if the
  port exceeds it); drawn twice → identical; near mask set on props; backdrop build still ≤ 100 ms.
- [x] Commit `feat(render): wreck, temple, arch, chest and corals`

## Task 4: look and bless

- [x] Render all 7 fixtures at 12, 18.5, 23 with seeds 1–4. An **Opus** reviewer looks at every overview and the full-size
  laptop and wide screens, against the mockup: floating or buried props, awkward overlaps, empty stretches, cut-off
  pieces, colours. Fix → repeat until clean. Re-bless snapshots.
- [x] Commit; run `scripts/install.sh`.

## Phase gate

Tests green; smoke passes; installed; Opus review of diff and renders.
