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
