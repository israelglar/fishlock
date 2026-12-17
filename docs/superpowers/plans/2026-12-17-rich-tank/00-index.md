# Rich tank — implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. One phase file per
> orchestrator run (`scripts/orchestrator-prompt.md`). Steps use checkbox (`- [ ]`) syntax.

**Goal:** Turn fishlock into the approved rich pixel-art tank, generated automatically for any set of screens.

**Architecture:** `layout` places screens in mm → `World` → `Terrain` (shaped solid ground) → `scene` (what stands and
lives where, from the seed) → `sim` (30 Hz, deterministic) → `render::pixel` composes at art-pixel resolution, diffs
against the last frame in 4×4 tiles and upscales only changed rects → `present` (unchanged).

**Tech stack:** Rust 2021, existing dependencies only. No new crates (`libc` already covers `localtime_r`).

**Spec:** `docs/superpowers/specs/2026-12-17-rich-tank-design.md`. The spec wins over this plan.
**Visual reference:** `docs/superpowers/mockups/2026-12-17-rich-tank.html`: working JS for every visual. Port it; don't
reinvent the look. Pixel-exact equality with the mockup is **not** a goal, the same character is.

| Phase | File | Spec stage | Installs? |
|---|---|---|---|
| 01 | `01-layouts.md` | 1 | yes |
| 02 | `02-canvas-light-terrain.md` | 2, first half | no |
| 03 | `03-scene-props.md` | 2, second half | yes |
| 04 | `04-life.md` | 3 | yes |
| 05 | `05-magic.md` | 4 | yes |
| 06 | `06-finish.md` | docs, whole-branch review | yes |

Each phase depends on the one before it.

## Ground rules (every task)

- **Displays:** free to run: `cargo build|test`, `render-png`, `state-hash`, `monitors`, `smoke` (phase 01: unmapped,
  invisible windows). **Never** run `fishlock preview`, `fishlock calibrate`, `fishlock-lock`, `xsecurelock`, `xset dpms`,
  or map a window. Those need Israel.
- **Live lock path:** the only allowed change outside the repo is `scripts/install.sh` (phase 01), run where a phase says
  so. Never touch `~/.config/i3`, `~/.local/bin/fishlock-lock`, `~/.config/fishlock/layout.toml`, or xss-lock.
- **Determinism** (`world`, `layout`, `terrain`, `sim/**`): no `HashMap`/`HashSet`, threads, clock reads or `rand`; RNG
  only `crate::rng::Rng`. Decorative noise uses `crate::noise` (phase 02), pure functions of integer/mm inputs.
- **No panics, no unbounded loops** in anything the saver runs.
- **TDD:** failing test → run it red → implement → green → commit. `cargo test` must be green before every commit
  (takes about a minute; release-only tests: `cargo test --release`). Never weaken a test to pass; a test that asserts
  behaviour the spec replaces is rewritten to the new behaviour, and the progress file says so.
- **Snapshots:** a task that changes pixels on purpose opens the renders, then re-blesses
  (`UPDATE_SNAPSHOTS=1 cargo test --test snapshot`) **in the same commit**. Never bless unseen.
- **Commits:** Conventional Commits, English, on `master`, **no `Co-Authored-By`**, no push (no remote).
- **Match the code around you:** small files, doc comments that say why, tests in the same file.

## Units

Mockup units are art pixels of 1.5 mm with the tank's top-left at (−7, −7) mm. All Rust geometry is **mm**: multiply
mockup lengths and speeds by 1.5. Sprite bitmaps stay in art pixels. Never hard-code a mockup position; positions come
from the scene.
