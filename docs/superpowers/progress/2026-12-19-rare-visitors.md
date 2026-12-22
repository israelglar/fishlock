# 2026-12-19-rare-visitors — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 00 | 00-spec.md | done | 54d6fff | orchestrator opus |
| 01 | 01-scheme-manta-swordfish-bottle.md | done | d5390eb |  |
| 02 | 02-boat-dolphins.md | in-progress |  |  |
| 03 | 03-shark-diver.md | todo |  |  |

## Handover (newest first)

### Phase 01 → phase 02

- What exists now: manta ray, swordfish and message in a bottle can take a whale's or turtle's slot. `sim/visitors/` holds
  the roll, `Detail`, fit, schedule and `bottle_at`; `render/pixel/visitors/` has a file per new kind and the three hooks
  into `compose`. `--visitor` takes all five names, `fishlock residents` lists visits, cost and incremental tests cover them.
- Deviations: `RARE_LANE` is `0xF15B_0020`, not the spec's `0015` (no pinned hash or snapshot changed). The bottle has a
  red ribbon the spec does not mention, and an `Extent` of (15, 16, 2) round its lowest point. Its free floor also
  excludes vents, so it is rarer than the spec's figures: a column exists in 189 of 200 docked scenes, 64 on mobile.
- Open points: nothing is installed. Not judged by eye: swordfish right to left, bottle sinking on the laptop, manta
  right to left at night. On many docked seeds tufts hide much of the lying bottle (the spec allows it). At night the
  swordfish's back is close to the water colour; its pale belly carries the shape.
- Where to look: `fishlock render-png --fixture docked --seed 3 --visitor manta --progress 0.4`, the same with
  `swordfish --progress 0.1`, and `--seed 11 --visitor bottle --progress 1`. Builders' renders are in
  `~/.cache/fishlock-renders/visitors-01/`. Scheduled ones: docked seeds 17 (manta, 72 s), 12 (swordfish, 29 s),
  11 (bottle, 38 s).

### Phase 00 (2026-12-22) → phase 01

- What exists now: the spec, `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`, and three phases. No code.
- The idea: today's visitor lane keeps its stream; a second lane sometimes swaps a slot's whale or turtle for a rare kind.
  Ordinary visits stay as they are, and no new sim state is needed.
- `RARE_LANE` must be `0xF15B_0015`: `0014` changes seed 7's first visit, which the pinned old-tank hashes show.
- The bait ball's numbers come from a throwaway prototype (FACTS); looks and costs of the visitors are not measured yet.
- Phase 01 also moves `src/sim/visitors.rs` into a folder and adds `&Scene` to `schedule` and `forced`; the callers are
  `sim/scene.rs`, `sim/mod.rs`, `tests/cost.rs` and the tests in `render/pixel/mod.rs`.
