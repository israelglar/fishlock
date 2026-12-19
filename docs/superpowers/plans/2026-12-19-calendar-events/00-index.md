# Calendar events — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. One phase file at a time.
> Steps use checkbox (`- [ ]`) syntax.

**Goal:** Special things happen in the tank on special days (advent, Christmas, New Year, full moon, birthdays, 11:11),
unannounced, as the spec describes.

**Architecture:** A new pure module `src/calendar/` turns a `LocalClock` (local wall seconds at step 0, built by the saver
from the lock's epoch and the TZ offset) into a per-segment `Events` schedule stored in `Scene::events`, built in
`new_scene` after plants and fish. The renderer draws events from `state.scene.events` and the step. Only the birthday
heart (phase 03) adds sim state.

**Tech stack:** Rust 2021, existing dependencies only.

**Spec:** `docs/superpowers/specs/2026-12-19-calendar-events-design.md`. The spec wins over this plan.

| Phase | File | Spec stage | Target | Installs? |
|---|---|---|---|---|
| 01 | `01-core-advent.md` | 1: clock, schedule, advent, star, Santa hat | 2026-12-22 | yes |
| 02 | `02-new-year.md` (written when 01 is done) | 2: fireworks | 2026-12-30 | yes |
| 03 | `03-moon-heart-eleven.md` (written when 02 is done) | 3: moon, spawning, `dates.toml`, heart, 11:11 | — | yes |

Phases 02 and 03 are written after the phase before them lands, from the code as it then is.

**Deviation from the spec, on purpose:** `dates.toml` parsing moves from stage 1 to phase 03, where birthdays are first
used (keeps phase 01 small for its deadline). `LocalClock` stores `local0` (local wall seconds at step 0, which is
`epoch_secs + utc_offset`) instead of the two separately: same information, one field. Baubles sit in 24 fixed slots
up the stem, filled in the order `(n * 7) % 24` with colours by day, instead of re-spacing all baubles each day: they
then never move from one day to the next. The hat is drawn in `creatures.rs` (with the crab), not `events.rs`. Baubles are 2×2 art pixels (the spec says 1–2) and the star a 14-cell pixel star: smaller ones did not read on renders. Fireworks have 24–36 sparks (the spec says 20–30) that travel 0.35–1.0 of the radius and drag a short tail: 20–30 sparks in a thin ring read as a circle on renders, not as a firework.

About 1 vent in 5 cannot fit even the smallest firework (too close to a screen's edge or in too little water) and never fires (81% fire on docked, 76% on row3); the spec says every vent bursts.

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
