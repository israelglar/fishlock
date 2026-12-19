# 2026-12-19-hidden-residents — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 00 | 00-spec.md | done | | spec review approved after 2 rounds; no code |
| 01 | 01-core-still.md | done | a4297e0 | installed 2026-12-19; plan bb5a430, code 315b511..a4297e0; gate review approved |
| 02 | 02-lid-ring.md | in-progress | | |
| 03 | 03-floor-walkers.md | todo | | |
| 04 | 04-fish.md | todo | | |

## Handover (newest first)

### Phase 01 (2026-12-19) → phase 02

- What exists: `src/sim/residents/` (modes, picker, every placement and timeline for all ten kinds, `Scene::residents`,
  hashed), `src/render/pixel/residents/` (starfish, seahorses, ghost light), CLI `--resident`, `--no-residents`,
  `fishlock residents`, an Off test that pins the old tank's hashes, and a resident cost gate. Commits: plan bb5a430;
  code 315b511, 01ddecc, fe408c6, 23f68b0, dbed273, a0d27f2, 6c709c4, dcab94a, 6049521, a4297e0.
- Seven kinds (flounder, octopus, lid, hermit, cleaner, baby, ring) are planned but invisible until phases 02-04, so an
  installed tank shows 0-3 residents (often fewer than 2) until then. Say so in each handover.
- Phase 02 starts with the shared chest overlay refactor (spec 3.2) and must `cmp` the 11:11 renders before and after.
- Look changes after the plan (orchestrator): ghost halo (7 cells, 0.7); seahorse sprite 7 x 14; starfish 7 x 5 with arms
  dropping one row at most. Details in `00-index.md` "Phase 01 deviations".
- Gate review (Opus): approved with 3 nits. Fixed: the hermit test asserts its legs cover the segment (a4297e0); wording of
  the cleaner's stop rule. Deferred to phase 03: duplicate x from `FloorPlan::slots`. Clippy per-file counts unchanged.
- Cost (release, `drawn_residents_stay_inside_the_cost_gates`, 9 cases x 3 screens): worst external mean 7.00% (seahorses
  23:00 seed 1 screen 1; limit 8), worst laptop mean 8.34% (limit 14), worst frame 23.3%, p99 at most 0.85 ms. Recorder
  (mean % / worst %, forced vs Off, docked screens 0/1/2): starfish 12h 3.953/8.35 same, 5.866/13.18 vs 5.858/13.11,
  7.647/20.84 same; starfish 23h 4.433/10.38 same, 6.044/14.11 vs 6.035/14.02, 7.927/21.84 same; seahorses 12h 4.168/9.37
  same, 5.705/12.73 vs 5.690/12.73, 7.706/19.24 vs 7.707/19.24; seahorses 23h 4.638/11.60 same, 5.899/13.95 vs
  5.884/13.95, 7.979/23.30 same; ghost 23h 5.321/11.28 vs 5.319/11.28, 5.110/13.55 vs 5.111/13.55, 7.863/20.18 vs
  7.864/20.18. Residents add at most 0.015 points mean. The older gate still passes (worst external 7.49%, laptop 9.07%,
  both hour 23 seed 5).
- Docked seed 7 default pick: starfish, cleaner, ghost (only the starfish shows in the noon snapshot, on screen 0).
  `fishlock state-hash --no-residents` gives the pre-batch hashes (docked seed 7 step 900 `30a13453905b3b58`).
- Renders for Israel: `~/.cache/fishlock-renders/residents-01/` (crops `final2-*-sea.png` seahorses on/off,
  `final-*-star.png` starfish on/off, `ghost-docked-s7-23h-glow.png`, full renders `ghost-docked-s7-23h-full/`,
  `star-sea-docked-s1-noon-full/`, `snapshot-docked-s7-starfish-off-on.png`).

### Phase 00 (2026-12-19) → phase 01

- Spec: `docs/superpowers/specs/2026-12-19-hidden-residents-design.md`. Every default the orchestrator chose is in its
  Decisions table. Opus spec review: round 1 changes requested (2 blockers: sim-side placement must not use render
  geometry; baby follow could not keep up), round 2 one should-fix (wreck octopus crawl), fixed; approved.
- Phase 01 builds the whole picker and every placement/timeline, so its plan is the largest. First task: record the
  pre-change `state-hash` values (docked, row3, mobile; seed 7; steps 900 and 30000) and the in-process
  `Framebuffer::hash()` of docked seed 7 step 900 at 12:00 **before touching code**: they become the permanent Off test.
- Facts from the code reading worth knowing: the sim steps at 30 Hz (forces 10 Hz); `State::rng` feeds fish wander and
  vent bubbles, so residents must use their own lanes; `calendar::schedule::tree` is private (make it `pub(crate)`);
  `heart::clear_line` is private; bubble rise constants in `step.rs` are private; the wreck's hull has a hole (`hole <
  0.95` in `wreck.rs`) that becomes the octopus den; every wreck shares one hull, so porthole indices are fixed.
- Until phase 04, installed tanks show fewer than 2-3 residents (kinds picked before their phase are invisible). Say so
  in each handover.
