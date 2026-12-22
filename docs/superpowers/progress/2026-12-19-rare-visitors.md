# 2026-12-19-rare-visitors — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 00 | 00-spec.md | done | 54d6fff | orchestrator opus |
| 01 | 01-scheme-manta-swordfish-bottle.md | in-progress |  |  |
| 02 | 02-boat-dolphins.md | todo |  |  |
| 03 | 03-shark-diver.md | todo |  |  |

## Handover (newest first)

### Phase 00 (2026-12-22) → phase 01

- What exists now: the spec, `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`, and three phases. No code.
- The idea: today's visitor lane keeps its stream; a second lane sometimes swaps a slot's whale or turtle for a rare kind.
  Ordinary visits stay as they are, and no new sim state is needed.
- `RARE_LANE` must be `0xF15B_0015`: `0014` changes seed 7's first visit, which the pinned old-tank hashes show.
- The bait ball's numbers come from a throwaway prototype (FACTS); looks and costs of the visitors are not measured yet.
- Phase 01 also moves `src/sim/visitors.rs` into a folder and adds `&Scene` to `schedule` and `forced`; the callers are
  `sim/scene.rs`, `sim/mod.rs`, `tests/cost.rs` and the tests in `render/pixel/mod.rs`.
