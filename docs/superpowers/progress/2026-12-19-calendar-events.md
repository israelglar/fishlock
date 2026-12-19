# 2026-12-19-calendar-events — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 01 | 01-core-advent.md | done | 69cda0b | commit of the cost-recording step; docs commit follows it. installed 2026-12-19 |
| 02 | | todo | | |
| 03 | | todo | | |

## Handover (newest first)

### Phase 01 (2026-12-19) → controller

- What exists: `src/calendar/` (`LocalClock`, the schedule with advent baubles, the star and the Santa hat), drawing in
  `src/render/pixel/events.rs` (baubles, star) and `creatures.rs` (the hat, with the crab), `FISHLOCK_NOW` in `src/daylight.rs`
  (`pick_hour` is the pure hour choice), `--now` on `render-png` and `state-hash` in `src/cli.rs`.
- Deviations from the spec (from `00-index.md`, on purpose):
  - `dates.toml` parsing moves from stage 1 to phase 03, where birthdays are first used.
  - `LocalClock` stores `local0` (local wall seconds at step 0) instead of epoch and offset separately: same information, one field.
  - Baubles sit in 24 fixed slots up the stem, filled in the order `(n * 7) % 24` with colours by day, instead of re-spacing every day: they never move between days.
  - The hat is drawn in `creatures.rs`, not `events.rs`.
- Review notes fixed after the phase: `FISHLOCK_NOW` is read with `var_os` and warns on non-UTF-8; the hour choice is `pick_hour`, unit-tested.
- Cost (`docked`, seeds 1-6, mean / worst damage share per screen, % of the screen; `cargo test --release --test cost -- --ignored --nocapture record_advent`):

  | case | screen | with clock mean / worst | no clock mean / worst |
  |---|---|---|---|
  | Dec 24 22:00 | 0 | 4.378 / 11.03 | 4.377 / 11.03 |
  | Dec 24 22:00 | 1 | 6.498 / 15.46 | 6.449 / 15.26 |
  | Dec 24 22:00 | 2 | 7.803 / 20.99 | 7.803 / 20.99 |
  | Dec 19 12:00 | 0 | 3.878 / 9.03 | 3.878 / 9.03 |
  | Dec 19 12:00 | 1 | 6.300 / 14.92 | 6.291 / 14.86 |
  | Dec 19 12:00 | 2 | 7.542 / 18.39 | 7.542 / 18.39 |

  Advent costs at most 0.05 points of mean damage (screen 1, the only one whose numbers move). The worst-frame numbers are the same with and without the clock except on screen 1.
- Next step, the controller's: install with `scripts/install.sh`. Nothing is installed or pushed yet.
