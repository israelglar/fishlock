# Phase 00 — spec and phase table (spec phase)

No code in this phase. Israel's decisions are in `00-index.md`; do not ask him anything.

1. Read `00-index.md`, `README.md`, both specs in `docs/superpowers/specs/` from 2026-12-17 and 2026-12-19, and
   `docs/superpowers/progress/FACTS.md`. Delegate reading the code to Explore/general subagents: how scenes, the sim
   (`src/sim/`), bottom animals (eels, crab), vents/bubbles, pieces (wreck, chest), fish species and the renderer
   (`src/render/pixel/`) work, and what the cost tests measure.
2. Write `docs/superpowers/specs/2026-12-19-hidden-residents-design.md` in the style of the calendar-events spec: Goal,
   Decisions table (every default you chose, marked "default chosen by the orchestrator"), the rarity scheme (how the
   2–3 residents are picked per scene, how often each behaviour fires, all from the scene RNG with new unique lanes), one
   section per resident (where it lives, what it does, sizes in mm/art px, sim state or pure function of the step, what
   it needs from the scene and what happens when the scene lacks it), rendering (draw order, sprites), cost (which ones
   may touch the damage gates and how they stay under them), failure behaviour, testing, delivery in phases.
3. Spec review: an Opus reviewer that reads the code (names, interfaces, determinism, "no residents = old tank" for
   hashes is NOT required here: residents change every scene, so instead require the existing invariants and tests to
   hold, and snapshots to be re-blessed only in the phase that adds the first resident, after looking at them). Fix and
   re-review until approved (max 3 rounds).
4. Split delivery into 3–4 phases of 2–4 residents each, cheapest and most certain first; each phase installs. Add them
   to the phase table in `00-index.md` (file names `01-....md` etc., "written at the start of the phase") and as `todo`
   rows in the progress file.
5. Commit `docs: hidden residents spec and phases`, push, mark phase 00 done.
