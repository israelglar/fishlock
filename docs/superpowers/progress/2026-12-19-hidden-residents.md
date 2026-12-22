# 2026-12-19-hidden-residents — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 00 | 00-spec.md | done | | spec review approved after 2 rounds; no code |
| 01 | 01-core-still.md | done | a4297e0 | installed 2026-12-19; plan bb5a430, code 315b511..a4297e0; gate review approved |
| 02 | 02-lid-ring.md | done | 38ba8f6 | installed 2026-12-19; plan 5c18019, code a32de25..38ba8f6; gate review approved |
| 03 | 03-floor-walkers.md | done | 660a5d0 |  |
| 04 | 04-fish.md | in-progress |  |  |

## Handover (newest first)

### Phase 04 (2026-12-22)

- What exists now: all ten residents draw. Three cleaner wrasse (`src/render/pixel/residents/wrasse.rs`) pick at a big
  fish that holds still for 12 s (`src/sim/residents/cleaner.rs`). One or two babies trail their parent
  (`sim/residents/baby.rs`, `render/pixel/residents/baby.rs`). Both are in the cost gate.
- `fishlock residents` adds a `cleaner stops` line with the real hold times.
- Deviations: `00-index.md` "Phase 04 deviations". The visible ones: wrasse are 7 x 3 cells, not about 6 x 2, and on a
  narrow boulder the outer two swim slightly past its edges.
- Open, needs Israel: the cost gate (unchanged from phase 03). The old tank alone is over 8% in some scenes outside the
  gate (docked seed 10), so flounder, octopus and hermit are not gated. Proposal: judge a resident only on the screen
  where it draws, and treat the tank's own excess as separate work.
- Open, his taste: a crawl nearly always starts 25 s into a scene (phase 03).
- Where to look: `~/.cache/fishlock-renders/residents-04/`, `wrasse/` and `baby/` (start with `baby/scenes.png` and
  `baby/sheet3.png`). Live: `fishlock render-png --fixture docked --seed 1 --resident cleaner --resident baby --secs 518`
  with a binary built from this tree.

### Phase 03 (2026-12-22) → phase 04

- What exists now: the flounder, the hermit crab and the octopus draw (`src/render/pixel/residents/{flounder,hermit,octopus}.rs`,
  tests in `floor_tests.rs`). What each one does at a step is a pure function of its plan in `src/sim/residents/acts.rs`.
  `fishlock residents` prints when glides, swaps and crawls happen.
- Closing fix: the octopus was red on open sand beside the wreck. Its coat now turns where the drawn hull leaves the
  sand (`Crawl::sand_x`, hashed), at the bow and the stern.
- Deviations: `00-index.md` "Phase 03 deviations".
- Open, needs Israel: the cost gate. The three kinds are not in `DRAWN` (`tests/cost.rs`), because docked seed 10 is over the
  8% limit on a screen without any of them: the old tank does that alone (numbers in FACTS). Proposal: judge a resident
  only on the screen where it draws, and treat the tank's own excess as separate work. Not installed until he answers.
- Open, his taste: a crawl nearly always starts 25 s into a scene, which is predictable. Picking one of the fitting gaps
  at random is a few lines in `place::fit_crawl`.
- Still not drawn: cleaner station and baby fish (phase 04), so a tank can show fewer residents than it picked.
- Where to look: `~/.cache/fishlock-renders/residents-03/` (crops per creature, noon and night; the wreck-crawl crops there
  predate the coat fix) and `residents-03-close/` (`c.png` / `e.png`: docked seed 14 before / after the fix; `d.png` /
  `f.png`: the stern, seed 54). Commands to render them: README "Hidden residents".

### Phase 02 (2026-12-19) → phase 03

- What exists now: the chest lid (`src/render/pixel/residents/lid.rs`) and the bubble ring (`ring.rs`) draw; the 11:11
  lid and the burp share `elevens::chest_lid(c, e, p, open, (colour, alpha))` and `elevens::crack(ax, ay, flip, open)`;
  the vent bubbles' sprite is `creatures::bubble_cells` / `bubble_colour`; `sim::{RISE_BASE, RISE_PER_SIZE, POP_DEPTH}`
  are `pub(crate)`; `residents::sway` (±1 cell, 0.7 Hz) and a new hook `after_bubbles` (right after
  `creatures::bubbles`). Render tests in `residents/lid_ring_tests.rs`; `incremental_equals_full_with` takes any sim
  factory (phase 03 can reuse it). Cost gate list `DRAWN` in `tests/cost.rs`: phases 03-04 add their kinds there.
- Commits: plan 5c18019 (+ wall note); a32de25 refactor (11:11 and bubble renders byte-identical: 72 PNGs by the plan's
  script, 240 by the gate reviewer, docked/row3/mobile); 6c3d5c9 lid; ecec878 ring; 07984c4 cost gate; 1a2f4b8 docs;
  38ba8f6 review nits (`lid::bubble_y` tested, late ring sample).
- Still invisible until phases 03-04: flounder, octopus, hermit crab, cleaner, baby. An installed tank shows 0-3
  residents, often fewer than 2.
- Numbers: lib tests 498 (+1 ignored); `pixel.txt` unchanged (seed 7 picks no lid or ring). Cost gate (release) passes:
  worst external mean 7.20% (lid 23:00 seed 3 screen 1, limit 8), laptop 8.46% (limit 14), p99 at most 0.85 ms. Recorder:
  lid and ring add at most +0.08 points mean, only on the screen that shows them (FACTS). Smoke 7.8% / 3.8% CPU, RSS flat.
  Clippy per-file counts unchanged (44).
- Deviations (in `00-index.md` "Phase 02 deviations"): 3-row ring outline; pop height = max(surface + POP_DEPTH, screen
  top + sprite); lid bubble starts on the crack and lies over the lid ~0.2 s (kept after looking); no cliff-wall check;
  ring drawn during 11:11.
- Gate review (Opus): approved, no blocking or should-fix. Nits fixed: `bubble_y` unit test, ring sample at +9 s. Not
  done (judged not worth it): caching the crack's middle cell (one 154-cell `BTreeSet` per frame during a 12 s rise);
  `lid::chest` tests the anchor row (ground + 2) where the ring tests the ground row (only matters within 2 rows of the
  canvas bottom); `chest_lid`'s last parameter is named `light`, the spec says `crack`.
- Phase 03 note (from phase 01): dedup `FloorPlan::slots` x for flounder spots. The octopus's chest peek should reuse
  `elevens::chest_lid` with its own open/crack colour, like the lid.
- Renders for Israel: `~/.cache/fishlock-renders/residents-02/`: `crop-lid-strip.png` (docked seed 1, the lid before,
  +0.1, +0.5, +1.0, +1.6, +3 s), `crop-ring-tight.png` (ring at ~0.5, 3, 6 s; noon on top, 23:00 below),
  `look/` (row3 and mobile seed 5), full renders `lid-T/`, `ring-H-T/`. Try it: `fishlock render-png --fixture docked
  --seed 1 --resident lid --resident ring --secs 384.6` (lid open, bubble out) or `--secs 495.5` (ring).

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
