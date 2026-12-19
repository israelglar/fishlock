# 2026-12-19-hidden-residents — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 00 | 00-spec.md | done | | spec review approved after 2 rounds; no code |
| 01 | 01-core-still.md | in-progress | | |
| 02 | 02-lid-ring.md | todo | | |
| 03 | 03-floor-walkers.md | todo | | |
| 04 | 04-fish.md | todo | | |

## Handover (newest first)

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
