# Phase 01 — Layouts

Spec §1. After this phase today's graphics show correctly on any setup. The look does not change; the `docked` snapshot
must stay byte-identical (its fixture has a matching profile).

## Files

- Create `src/layout.rs`, `scripts/install.sh`
- Modify `src/config.rs`, `src/world.rs`, `src/fixtures.rs`, `src/cli.rs`, `src/main.rs`, `src/lib.rs`, `src/saver.rs`

## Interfaces

```rust
// config.rs
pub struct Config { pub screen: Vec<ScreenCfg>, pub layout: Vec<LayoutCfg> }   // both #[serde(default)]
pub struct LayoutCfg { pub name: String, pub screen: Vec<ScreenCfg> }          // deny_unknown_fields
impl Config { /// "default" (top-level [[screen]], if any) first, then [[layout]] in file order.
              pub fn profiles(&self) -> Vec<(&str, &[ScreenCfg])>; }
// layout.rs
pub const AUTO_BEZEL_MM: f64 = 8.0;
pub enum Source { Profile(String), Auto, SharedScale }
pub struct PlacedScreen { pub visible: RectMm, pub bezel: [f64; 4], pub mirror: bool }
pub struct Placement { pub screens: Vec<PlacedScreen>, pub source: Source, pub rejected: Vec<(String, String)> }
/// `ms` sorted by (x, y); result has the same order and length.
pub fn place(ms: &[MonitorInfo], cfg: &Config) -> Placement;
// world.rs
pub struct Screen { pub px: RectPx, pub visible: RectMm, pub outer: RectMm, pub mirror: bool }
pub struct World { /* as now */ pub source: Source }
World::build(&[MonitorInfo], &Config) -> World   // signature unchanged; sorts, calls layout::place
```

`assign_idx`, `mm_per_px`, `size_or` move to `layout.rs`. `layout_warnings` goes away: rejected profiles are normal.
`saver.rs` logs one line with the source; `print_layout` prints the source, each rejected profile with its reason, and a
pasteable `[[layout]]` block. A config that fails to parse still warns and gives automatic placement.

## Task 1: profiles in the config

- [ ] Tests in `config.rs`: old top-level format gives one profile `default`; `[[layout]]` with nested
  `[[layout.screen]]` parses; both together list `default` first; unknown keys inside a layout are rejected; empty → none.
- [ ] Red → implement → green → commit `feat(config): layout profiles`

## Task 2: new fixtures

`fixtures.rs`: add `WIDE` EDID and layouts below, all with `Config::default()`, reachable by name, plus
`pub const ALL: [&str; 7] = ["docked","mobile","tiny","wide-right","wide-left","row3","wide-only"]`.

| Name | Monitors (x, y, w×h px, w×h mm) |
|---|---|
| `wide-right` | wide 0,0 3440×1440 797×333 · laptop 3440,0 2560×1600 344×215 |
| `wide-left` | laptop 0,0 · wide 2560,0 |
| `row3` | laptop 0,0 · EXT 2560,0 · EXT 5120,0 |
| `wide-only` | wide 0,0 |

- [ ] Commit `test: fixtures for side-by-side and wide setups`

## Task 3: automatic placement

Algorithm: spec §1 "Automatic placement", steps 1–5. Touching = the px rects share an edge with at least 1 px of common
range. Queue order = order placed; neighbours of one parent in sorted index order.

- [ ] Tests (visible rects, mm, tolerance 1e-6), config empty:
  - `wide-right`: wide (0,0,797,333); laptop (813,118,344,215)
  - `wide-left`: wide (0,0,797,333); laptop (−360,118,344,215)
  - `row3`: first EXT (0,0,597,336); second (613,0,…); laptop (−360,121,344,215)
  - `docked` monitors with empty config: EXT (0,0), EXT (613,0), laptop (739.5, 352)
  - laptop centred under the seam of two externals (laptop x = 1280 px): centre x = 597 mm, no overlap
  - a detached monitor (200 px gap) is placed, no overlap; mirrored monitors (same rect) get the same mm rect and the
    second has `mirror = true`; no EDID size / zero sizes / empty list don't panic
  - all fixtures: no two non-mirror outer rects overlap by more than 1 mm
  - an arrangement that forces an overlap → `Source::SharedScale` (build one: a monitor touching two others at
    different scales; assert the source and no overlap)
- [ ] Red → implement → green → commit `feat(layout): automatic placement from the X arrangement`

## Task 4: profile selection

Spec §1 "Profiles". Relation set of a pair: `LeftOf | RightOf | Above | Below` from ranges that don't overlap (mm:
visible rects, 1 mm tolerance). Rejection reasons are short sentences, e.g. `no monitor for DUS-2700-00000001`,
`monitor SAM-… is not in it`, `arrangement differs: DUS-… #0 and CSO-…`.

- [ ] Tests: docked profile accepted for `docked`; rejected for the `row3` monitors (arrangement) and `wide-right` and
  `mobile` (monitor set); with two profiles the matching one wins even if listed second; `x_order` still respected;
  Israel's real `~/.config/fishlock/layout.toml` content (copy it into the test as a string, with EDIDs as they are)
  against [SAM 3440×1440 at 0,0 · CSO laptop at 3440,0] gives `Auto` with the laptop at x ≥ 797.
- [ ] Red → implement → green → commit `feat(layout): pick a profile by monitors and arrangement`

## Task 5: wire into World, CLI, saver

- [ ] Replace placement in `World::build`. Rewrite the `world.rs` tests that covered the old mixing of configured and
  fallback screens and the warnings; keep every floor/seabed test that still applies. `shown_width` in `sim/scene.rs`
  skips mirrors. Expect to rewrite `mobile_fallback_uses_edid_size` and `mobile_floor_and_area` (8 mm bezels now).
  `no_water_makes_empty_scene` would break, because hidden bezel columns now hold "water": make the empty-scene guard in
  `new_scene` require at least one **shown** column with water; leave `water_area_mm2` alone (docked keeps 12 fish). `mobile`, `docked` and `tiny` tests elsewhere stay green; **`tests/snapshots/pixel_docked.txt`
  unchanged**.
- [ ] `fishlock monitors` on the live X server prints sensible output (read-only).
- [ ] `render-png` every fixture, look at each `overview.png`.
- [ ] Commit `feat: place screens through layout profiles or automatically`

## Task 6: `smoke` and `install.sh`

- [ ] `fishlock smoke [--secs N]` (default 10): like `preview` but the windows are **never mapped** (extract the shared
  part of `preview`; a `map: bool` parameter is enough). Sets `FISHLOCK_SEED`/`EPOCH` as preview does. At the end it
  prints, per saver, CPU seconds used / wall seconds (from `/proc/<pid>/stat` before SIGTERM), and fails if any saver
  exited early **or used no CPU time**. It sets `FISHLOCK_FORCE_FULL=1`, which makes `PowerWatch` report `Mode::Full`;
  otherwise a blanked display or battery would pause the savers and smoke would pass without drawing (test the override).
  Update `USAGE` with "invisible; safe to run".
- [ ] `scripts/install.sh` (`set -eu`): `cargo test` → `cargo build --release` → `cargo test --release` →
  `target/release/fishlock smoke --secs 10` → if `~/.cargo/bin/fishlock.v1` doesn't exist, copy the
  current binary there (the pre-project version, never overwritten) → copy current `~/.cargo/bin/fishlock` to `fishlock.prev` → copy the new one
  to `~/.cargo/bin/.fishlock.new` and `mv -f` it into place (atomic, safe if the screen is locking right now) → print both
  sizes and the rollback command.
- [ ] Run `smoke` on the live X server; run `scripts/install.sh`; commit `feat: invisible smoke run and atomic install`

## Phase gate

`cargo test` and `cargo test --release` green; snapshot unchanged; smoke passes; installed; Opus review of the phase diff.
