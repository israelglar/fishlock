# Hidden residents (surprises, batch 2) — plan index

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. One phase per orchestrator run
> (`scripts/orchestrator-prompt.md`). Phase 00 is a spec phase: it writes the spec and the phase table below.

**Goal:** small creatures and details that make the tank feel alive and that Israel only notices if he looks, like the
garden eels he found by chance. Batch 2 of the surprises Israel picked on 2026-12-19 (batch 1 = calendar events,
`docs/superpowers/specs/2026-12-19-calendar-events-design.md`; batch 3 = rare visitors).

## What Israel already decided (2026-12-19, in chat; do not ask again)

He picked all of these (numbers from the chat):

| # | Resident | What he was promised |
|---|---|---|
| 13 | Flounder | Hidden in the sand, only its two eyes visible. Now and then it lifts off in a puff of sand and settles elsewhere |
| 14 | Octopus | Lives in the wreck or the chest: eyes peek out. Rarely crawls out across the floor, changing colour to match the rock |
| 15 | Starfish | Crawls across a rock over 30 minutes; noticed only on a second look (static starfish already lie on the sand in the backdrop: this one moves) |
| 16 | Seahorse pair | Tails wrapped on a kelp stem, almost still |
| 17 | Chest lid | Opens a crack, burps one bubble, closes. Must share the chest overlay that phase 03 of the calendar plan builds for 11:11 |
| 18 | Hermit crab | Swaps shells |
| 19 | Cleaner station | A big fish stops dead, small fish pick at it |
| 20 | Baby fish | A tiny fish follows a parent of the same species |
| 21 | Ghost light | The wreck's porthole lights at night and flickers once |
| 22 | Bubble ring | A vent sometimes blows a ring instead of plain bubbles |

**Rarity ("tiered", his choice):** each scene has 2–3 of these 10, never all, chosen by the scene RNG from those the scene
can hold (no wreck → no octopus in the wreck, etc.). Within a scene each one is rare in time too: Israel should catch a
behaviour (flounder lifting off, lid burp, ghost flicker) only sometimes, not every minute.

**Constraints:** everything in `README.md` "Known landmines" and the rich-tank spec: determinism across savers, unique RNG
lanes, `State::hash` for new sim state, damage gates (8% externals / 14% laptop, docked, no visitor) must still pass with
residents present, fast-forward < 0.5 s, nothing hidden behind bezels if it must be seen (docked hides ~124 mm between
screens), small sprites in whole art pixels. Pixel art must match the existing tank (see the mockup
`docs/superpowers/mockups/2026-12-17-rich-tank.html` for the style). No mockup exists for these creatures: design
sprites in the existing style, render them, and judge them yourself by opening the PNGs.

| Phase | File | What | Installs? |
|---|---|---|---|
| 00 | `00-spec.md` | spec + phase table | no |
| 01 | `01-core-still.md` | core (modes, picker, every placement and timeline, CLI, gates, Off-hash test) + starfish, seahorses, ghost light; written at the start of the phase | yes |
| 02 | `02-lid-ring.md` | shared chest overlay refactor, chest lid, bubble ring; written at the start of the phase | yes |
| 03 | `03-floor-walkers.md` | flounder, hermit crab, octopus; written at the start of the phase | yes |
| 04 | `04-fish.md` | baby fish, cleaner station (the only new sim state); written at the start of the phase | yes |

Spec: `docs/superpowers/specs/2026-12-19-hidden-residents-design.md` (§8 has the phase split). Each phase file is written
at the start of its own phase.

**Progress:** `docs/superpowers/progress/2026-12-19-hidden-residents.md`.

## Phase 01 deviations from the spec

Phase 01 (core, starfish, seahorses, ghost light) departs from or adds to the spec in these places. The numbers are in
`01-core-still.md` ("Decisions" and "Numbers").

- Window span is 1750 s (the segment is 1800 s minus the first 20 and the last 30), not 1770.
- Flounder: spot 32 mm, ground variation up to 8 mm, 20 mm of water, vents 6 mm off, kelp roots 8 mm from the spot's middle
  (no rule for broad-leaf and tufts), spots 45-250 mm apart, up to 64 first spots tried. The spec's numbers fitted 1.5%
  of docked scenes, these fit 14.5%.
- Starfish: only "no other boulder overlaps it", no coral rule (corals grow on boulders, so none is free). Drawn right
  after the kelp, before the seahorses and the baubles, not with the piece overlays (plants hid it). Sprite 7 x 5, the
  backdrop's own squashed starfish shape, not 7 x 7. The arms drop at most one row where the crown falls away.
- Seahorses: the stem point at 40-60% needs 9 mm of screen above and below and the root `SWAY + 9 mm` from the screen's
  sides. Each is rigid, hung from the stem at its tail row. Sprite 7 x 14 cells (spec 5 x 11): a 3-cell tube snout, crest,
  ridged back, belly toward the stem and a 1-cell tail coiled round it, drawn row by row along the stem's bend. The 5 x 11
  pair read as pods or ducklings.
- Ghost light: 8 level changes per window (1/3, 2/3, 1 over 1.5 s, the same down, one 3-step flicker), spec said about 7.
  Halo is (7 cells, 0.7), not (5, 0.45): with the canvas's quadratic falloff the spec's halo only tinted the porthole rim
  and the light read as a lit square. The porthole cache moved from `elevens` to `wreck::glass()`.
- Octopus crawl: tries both ends of the den's piece, keeps the shortest route to a rock 40-180 mm beyond it; fits the first
  gap between peeks that is 10 s longer than itself, starting 5 s in; over 150 s means no crawl.
- Hermit: walking zone 16 mm off the spare shell, at most 300 legs, `swap_after` always drawn.
- Cleaner: hosts longest first (then index), first host that fits any free boulder wins. The stop rule is "stop point inside
  the host's home" (the code checks the point, not the box; `step::confine` keeps the fish centre in its home, so that
  suffices).
- Ring: floor vents first, else the chest's vent; the vent's column needs 10 mm of the same stretch each side.
- Test sizes: picker over every fixture x 200 seeds; date independence 15 seeds (spec 50) x 13 fixtures x 3 clocks.
- Cost gate covers the drawn kinds only (starfish, seahorses, ghost); phases 02-04 add theirs to `resident_cases`.
- Deferred to phase 03: `FloorPlan::slots` can return the same x twice, which slightly weights flounder spot draws. Dedup
  there (`spots.dedup_by` after a stable sort) when the flounder becomes visible, and re-bless snapshots after looking.

Phase 01 installs (table above: `yes`).

## Phase 02 deviations from the spec

Details in `02-lid-ring.md` "Decisions".

- Ring: a 3-row oval outline (faint far arc, one cell each side, near arc), widths 6, 8, 10 cells stepping at a third
  and two thirds of its rise, not "6 wide, 2 tall" (with 2 rows there is no hole). Its rise is the shorter of "to the pop
  height" and 12 s at 25 mm/s, so on the laptop it pops after about 6-7 s.
- Pop height (ring and lid bubble): `max(surface + POP_DEPTH, the screen's visible top + the sprite)`, so the sprite
  pops whole. Both draw only on the screen whose canvas holds the anchor's ground row (the screen above never shows them).
- Lid bubble: the vent bubbles' 4 x 4 size-3 sprite (`creatures::bubble_cells`, split out of `bubbles`), starting with
  its bottom row on the crack's middle cell, so for about 0.2 s it lies over the raised lid (it squeezes out); kept after
  looking.
- Neither the lid bubble nor the ring checks cliff walls (sim bubbles pop inside one); not measured, judged rare.
- The ring is drawn during 11:11 (it is not a piece detail); the lid and its bubble are not.

## Phase 03 deviations from the spec

Reasons are in `03-floor-walkers.md` "Decisions".

- Repeated x from `FloorPlan::slots` are dropped in the flounder's and the hermit's draws (`place::distinct`), not in
  `slots`: that also feeds the old tank.
- Flounder glide: 90 mm/s on average, at least 2 s, 18 mm high (spec: 3 s flat). A puff at lift-off and one at landing.
- Hermit: the new shell lies `SPARE_SIDE` (11.8 mm) beyond `spare_x`, away from the walking zone; the old one stays at
  `spare_x`. `SPARE_INSET` is 17.5 mm (was 8), so the walking zone is 28.5 mm wide.
- Octopus coat: its own while against the den's piece, sand from where the piece leaves the sand (`Crawl::sand_x`: the
  chest's edge; the wreck 40 mm from its centre at the bow, 110 mm at the stern, times its scale), rock from 10 mm
  before the flank.
- Octopus out of the den: arms first over 1.5 s, and back the same way. The spec had no entrance.
- Eyes are 2 x 2 for the flounder and the peeking octopus; the chest's lid is raised two rows over a peek, not one.
- During 11:11 the chest peek is not drawn; the wreck peek and the crawl are.
- A crawl may pass in front of the hermit, a buried flounder or the crab. It nearly always starts 25 s into the scene.
- Cost gate: `DRAWN` in `tests/cost.rs` does not hold the three kinds yet; waits for Israel (phase file, "Open").

## Ground rules (every task)

- **Displays:** free to run: `cargo build|test`, `render-png`, `state-hash`, `monitors`, `smoke`. **Never** run
  `fishlock preview`, `fishlock calibrate`, `fishlock-lock`, `xsecurelock`, `xset dpms`, or map a window.
- **Live lock path:** never touch `~/.config/i3`, `~/.local/bin/fishlock-lock`, `~/.config/fishlock/*` or xss-lock.
  Install only with `scripts/install.sh`, where a phase says so.
- **Determinism** (`world`, `layout`, `terrain`, `sim/**`, `calendar/**`): no `HashMap`/`HashSet`, threads, clock reads,
  env reads or `rand`; RNG only `crate::rng::Rng` with a unique `*_LANE` constant (a test scans for duplicates).
  `daylight.rs` is the only place that calls `localtime_r` or reads `FISHLOCK_NOW`.
- **No panics, no unbounded loops** in anything the saver runs.
- **Calendar events stay as they are:** with `LocalClock::none()` the calendar adds nothing; the calendar tests and
  hashes from the calendar plan keep passing. This batch changes ordinary scenes on purpose.
- **TDD:** failing test → run it red → implement → green → commit. `cargo test` green before every commit (about a
  minute). Never weaken a test to pass.
- **Snapshots:** re-bless (`UPDATE_SNAPSHOTS=1 cargo test --test snapshot`) only in a task that changes pixels on
  purpose, after opening the renders yourself, in the same commit. Never bless unseen.
- **Commits:** Conventional Commits, English, on `master`, no `Co-Authored-By`. Push after each phase
  (`GH_TOKEN=$(gh auth token -u israelglar) git push`).
- **Match the code around you:** small files, doc comments that say why, tests in the same file.

## Phase 04 deviations from the spec

Reasons are in `04-fish.md` "Decisions".

- A cleaner visit waits up to 120 s for its host to come in reach (spec: one check at the window's start). The window's
  `end_step` is unused.
- The 12 s hold starts when the host arrives; a host not there 10 s after setting off gives up.
- The finished run stays in `State::cleaning` until the next one replaces it.
- Babies are one struct, `State::babies`, not a `Vec<Baby>` beside a trail.
- Wrasse always draw right after the fish, idle or not.
- Wrasse sprite 7 x 3 cells (7 x 4 tilted while picking), not about 6 x 2: without the third row and forked tail it read
  as a dash. Their idle loops are 13 mm apart around the crown's middle, so on a narrow boulder the outer two swim
  slightly past its edges.
- The cost gate has the cleaner and the baby, not the three floor walkers, so also not the spec's combined worst-seed
  cases (hermit + cleaner, baby + hermit).

