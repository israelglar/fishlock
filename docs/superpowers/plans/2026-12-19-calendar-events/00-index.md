# Calendar events — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. One phase file at a time.
> Steps use checkbox (`- [ ]`) syntax.

**Goal:** Special things happen in the tank on special days (advent, Christmas, New Year, full moon, birthdays, 11:11),
unannounced, as the spec describes.

**Architecture:** A new pure module `src/calendar/` turns a `LocalClock` (local wall seconds at step 0, built by the saver
from the lock's epoch and the TZ offset) into a per-segment `Events` schedule stored in `Scene::events`, built in
`new_scene` after plants and fish. The renderer draws events from `state.scene.events` and the step. Only the birthday
heart (phase 04) adds sim state.

**Tech stack:** Rust 2021, existing dependencies only.

**Spec:** `docs/superpowers/specs/2026-12-19-calendar-events-design.md`. The spec wins over this plan.

| Phase | File | Spec stage | Target | Installs? |
|---|---|---|---|---|
| 01 | `01-core-advent.md` | 1: clock, schedule, advent, star, Santa hat | 2026-12-22 | yes |
| 02 | `02-new-year.md` (written when 01 is done) | 2: fireworks | 2026-12-30 | yes |
| 03 | `03-moon-eleven.md` (written by the phase 03 orchestrator) | 3: moonlight, coral spawning, 11:11 | — | yes |
| 04 | `04-birthday-heart.md` (written by the phase 04 orchestrator) | 3: `dates.toml`, `--dates`, `FISHLOCK_DATES`, birthday heart | — | yes |

Each phase file is written at the start of its own phase, from the spec and the code as it then is (writing-plans skill,
reviewed by an Opus plan reviewer before any code). Phase 03 needs no sim state; phase 04 adds `State::heart`.
`~/.config/fishlock/dates.toml` is Israel's: never create or edit it; tests and renders use `--dates` with a temp file.

**Deviation from the spec, on purpose:** `dates.toml` parsing moves from stage 1 to phase 04, where birthdays are first
used (keeps phase 01 small for its deadline). `LocalClock` stores `local0` (local wall seconds at step 0, which is
`epoch_secs + utc_offset`) instead of the two separately: same information, one field. Baubles sit in 24 fixed slots
up the stem, filled in the order `(n * 7) % 24` with colours by day, instead of re-spacing all baubles each day: they
then never move from one day to the next. The hat is drawn in `creatures.rs` (with the crab), not `events.rs`. Baubles are 2×2 art pixels (the spec says 1–2) and the star a 14-cell pixel star: smaller ones did not read on renders. Fireworks have 24–36 sparks (the spec says 20–30) that travel 0.35–1.0 of the radius and drag a short tail: 20–30 sparks in a thin ring read as a circle on renders, not as a firework.

About 1 vent in 5 cannot fit even the smallest firework (too close to a screen's edge or in too little water) and never fires (81% fire on docked, 76% on row3); the spec says every vent bursts.

Phase 03 deviations: the full moon uses Meeus's mean lunation plus its 7 largest periodic terms (the spec's mean month
alone misses published full moons by up to 13 h; this is within 4 min). `LocalClock` keeps `utc_offset` again (the moon
needs UTC; `LocalClock::at` and `--now` use 0). `Light::at(hour)` stays and `Light::at_moon(hour, moon)` is added.
`schedule()` takes `&Scene`. Eggs and 11:11 are drawn in `render/pixel/spawning.rs` and `elevens.rs`, not `events.rs`.
11:11 cells are drawn right after the far fish so fish pass in front; halos go with the other glows. The temple doorway is
a dithered `Canvas::glow` pooled on its floor (r 30 cells, 0.7, 0.3 of that by day), not a per-cell fill (that read as a
flat panel); the moss sparkles are plus-shaped (single cells read as plankton).

Phase 04 deviations (decisions of `04-birthday-heart.md`, measured with a scratch probe, 50 seeds per fixture): the gather
keeps the spec's multipliers, not its millimetres: the cap is 4 x cruise (about 138 mm/s for a tetra, silvers 45 mm/s
cruise) and the reach 0.7 x 4 x cruise x 6 s (about 580 mm), because the spec's 54 mm/s and 230 mm came from the
clownfish's 13.5 mm/s cruise (tetras cruise 34.5); the literal 54 mm/s forms hearts in only 31/50 seeds on docked
(`GATHER_SPEED` 2.5 is the fallback: docked 45, row3 exactly 40). A clear-line rule the spec lacks: a fish is in reach
only if the straight line to the heart's centre is water (every 4 mm, and 2 mm under it), and again to its own point (`fit`
drops fish without one and re-spaces, at most 3 rounds, still >= 12); without it 18 of 50 docked hearts (the laptop trench
fish) had under 80% arrive, and docked seed 7 had 4 of 18 fish under a rock lip. Candidates are ranked by the count `fit`
keeps, not the raw within-reach count; then more fish, the larger screen, the least swimming (sum of distances to the
centre; "first in grid order" put every heart on a screen's top row). Even counts only (12, 14, .. 30; the spec says 12-30): an odd
count puts two fish at 0.33-0.48 of the mean gap beside the tip, so the farthest is dropped. Smallest heart 45 mm wide
(the spec has no floor). Points start at the top dip by arc length (a half-step offset put two 3 mm apart), assigned by
angle with the cheapest rotation, then crossing paths are swapped (untangle, at most 4n passes: 10-57 crossing pairs
before, 0 after). The window lies on one birthday's local date. Species ties go to the tetra. `HOLD_BEAT` is exactly 1/3
(the slow clock falls 5 s x 2/3 behind: 20 swim frames at 1x, 28 at 1.4x, whole 4-frame cycles, so no jump after the hold;
0.35 jumped 19.5 / 27.3 frames), not a knob. In the gather's last `SETTLE` a fish too slow to turn finishes its half turn
(`TURN_PER_STEP` 1/6). `--dates` needs `--now` and a path that is not a regular file is an error; files
over 64 KiB are refused with a warning, and a non-regular file (FIFO, directory) is never opened (`metadata` first);
no birthdays without a real UTC offset. `dates.toml` is parsed as a `toml::Table` and read dynamically so one bad entry is
skipped. `LocalClock` gets `birthdays: Vec<MonthDay>` (`with_birthdays`). Measured: worst share of a heart's fish within
3 mm of their point 94% (docked), 96% (under-seam), else 100%; paths mean 360 mm, max 845 mm (before the gate fixes); planning one heart 1.5-3.6 ms
mean, worst 7.2 ms; a segment with a heart fast-forwards in 0.191 s (docked) and 0.134 s (row3), release; small fixtures
(mobile, tiny, small, lowres, wide-only, below-one, mirrored) never reach 12 of a species and show no heart.
Gate changes: the heart is 105 mm wide instead of the spec's 90 (`WIDTH`; `MAX_FISH` stays 30): 26 tetras on 90 mm overlapped at
the top lobes and capping at 22 left the school's other tetras milling through the heart; at 105 mm 26 fish have a 13 mm gap
and 18 fish 18.6 mm (formation: docked 48/50, row3 49/50, under-seam 48/50, wide-right / wide-left / stacked 50/50, small
fixtures 0). The gather aims at the hold's first bob position (no 0.6 mm hop at hold start); `fit` re-checks the set left
after its last drop; the dates file is opened with `O_NONBLOCK` and checked on the handle (bytes read, size checked, then
UTF-8 decoded; non-UTF-8 gets one warning).

**Progress:** `docs/superpowers/progress/2026-12-19-calendar-events.md` (created in phase 01, task 5).

## Ground rules (every task)

- **Displays:** free to run: `cargo build|test`, `render-png`, `state-hash`, `monitors`, `smoke`. **Never** run
  `fishlock preview`, `fishlock calibrate`, `fishlock-lock`, `xsecurelock`, `xset dpms`, or map a window.
- **Live lock path:** never touch `~/.config/i3`, `~/.local/bin/fishlock-lock`, `~/.config/fishlock/*` or xss-lock.
  Install only with `scripts/install.sh`, where a phase says so.
- **Determinism** (`world`, `layout`, `terrain`, `sim/**`, `calendar/**`): no `HashMap`/`HashSet`, threads, clock reads,
  env reads or `rand`; RNG only `crate::rng::Rng` with a unique `*_LANE` constant (a test scans for duplicates).
  `daylight.rs` is the only place that calls `localtime_r` or reads `FISHLOCK_NOW`.
- **No panics, no unbounded loops** in anything the saver runs.
- **No events = today's tank:** with `LocalClock::none()` or a date with no events, state hashes, snapshots and PNGs must
  be byte-identical to before. `tests/snapshot.rs` and the cost gates run without events.
- **TDD:** failing test → run it red → implement → green → commit. `cargo test` green before every commit (about a
  minute). Never weaken a test to pass.
- **Snapshots:** never re-bless in this plan; if a snapshot changes, something leaked into event-free frames. Fix that.
- **Commits:** Conventional Commits, English, on `master`, no `Co-Authored-By`. Push after each phase
  (`GH_TOKEN=$(gh auth token -u israelglar) git push`).
- **Match the code around you:** small files, doc comments that say why, tests in the same file.
