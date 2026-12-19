# 2026-12-19-calendar-events — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 01 | 01-core-advent.md | done | 69cda0b | commit of the cost-recording step; docs commit follows it. installed 2026-12-19 |
| 02 | 02-new-year.md | done | 5ccb2bf | commit of the cost-recording step; docs commit follows it. installed 2026-12-19 |
| 03 | 03-moon-eleven.md | done | 617a35e | last code commit; docs commit follows it. installed 2026-12-19 |
| 04 | 04-birthday-heart.md | in-progress | | |

## Handover (newest first)

### Phase 03 (2026-12-19) → phase 04

- What exists: `src/calendar/moon.rs` (`full_moon`/`nearest_full` from Meeus, `moonlight`, `spawns`, the pure `eggs`),
  `Events::{moon, spawns, elevens}` and `Window` (with `contains`) in `schedule.rs`, `elevens()`; `LocalClock::utc_offset`
  and `utc_at`; `Light::at_moon` and the renderer's light cache keyed on (hour, moon); `render/pixel/spawning.rs` (eggs,
  after plankton) and `render/pixel/elevens.rs` (`details` after the far fish, `halos` after the advent glows); geometry
  exposed from `props/{temple,wreck,chest,arch}.rs` (`doorway`, `portholes`, `lid(open, put)` for batch 2's chest lid too,
  `moss`) with `props::anchor`/`place`, and `glow::glint_at`.
- Deviations (recorded in `00-index.md` and the phase file's Decisions): Meeus instead of the mean month (the mean month
  misses the table by up to 13 h); `utc_offset` back in `LocalClock`; `Light::at_moon` beside `Light::at`; `schedule()`
  takes `&Scene`; temple doorway is a floor halo, not a fill; plus-shaped moss sparkles; eggs rise 1.5-3 mm/s.
- Phase 04 notes: `Window` is ready for the heart; `schedule()` already has the scene. 2026-12-24 is a full moon, so
  Christmas Eve tests strip advent and hat but keep `moon` (`events.rs` `without_events`).
- Cost (`docked`, seeds 1-6, mean / worst damage %, `cargo test --release --test cost -- --ignored --nocapture record_moon`):

  | case | screen | with clock mean / worst | no clock mean / worst |
  |---|---|---|---|
  | full moon (Nov 24 22:00) | 0 | 4.377 / 11.03 | 4.377 / 11.03 |
  | full moon | 1 | 6.449 / 15.26 | 6.449 / 15.26 |
  | full moon | 2 | 7.803 / 20.99 | 7.803 / 20.99 |
  | spawning (Nov 27 21:00, 60 s into an episode) | 0 | 4.582 / 11.64 | 4.555 / 11.61 |
  | spawning | 1 | 6.619 / 15.68 | 6.551 / 15.63 |
  | spawning | 2 | 7.430 / 19.33 | 7.348 / 19.24 |
  | 11:11 (Jun 15) | 0 | 3.863 / 9.71 | 3.856 / 9.71 |
  | 11:11 | 1 | 6.252 / 14.37 | 6.252 / 14.37 |
  | 11:11 | 2 | 7.438 / 18.81 | 7.431 / 18.81 |

  `smoke` at `FISHLOCK_NOW=2026-06-15T11:11` vs `T11:20`: 6.2% / 3.2% vs 6.9% / 2.6% CPU, within noise.
- Gate: Opus review passed after fixes (docs, porthole/moss caching, day doorway weaker, sparkles, egg speed, one
  vacuous test tightened). Event-free PNGs byte-identical to `17be7ec`; state hashes unchanged.
- **Renders for Israel:** `~/.cache/fishlock-renders/phase03/` — `1-moon-plain-vs-full.png` (top plain night, bottom full
  moon), `2-spawning-before-90s-140s.png` + `2b-spawning-overview.png`, `3-eleven-temple-off-night-day.png`,
  `3b-eleven-overview-off-vs-on.png`, `3c-eleven-arch-seed3-off-vs-on.png`, `3d`/`3e`/`3f` chest, wreck, arch close-ups
  (3d-3f are from before the gate's look fixes: the arch sparkles are now plus-shaped). Raw renders in `raw/`.

### Phase 02 (2026-12-19) → controller

- What exists: `src/calendar/fireworks.rs` (`Burst`, the pure spark motion, the schedule: Jan 1 a rocket every 3-6 min, 00:00-00:05 every vent about every 1.5 s), `Events::bursts` (hashed only when not empty), drawing in `src/render/pixel/fireworks.rs` (rocket and trail, flash, sparks with a dim tail, twinkle late), called after `plankton::draw` and before `glow::glows`. Sparks are self-lit, never through `Env::pl`.
- Deviations: 24-36 sparks (spec 20-30), travelling 0.35-1.0 of the radius with a short tail (see `00-index.md`). The end-of-life guard in `fireworks()` is a cheap early-out only: past `Burst::steps()` the motion is empty anyway, so no test can see it.
- Safe-vent share (vents that get a safe burst): docked 81%, row3 76%. Worst show scene build: 8.5 ms on docked (from d6662d0).
- Cost (`docked`, seeds 1-6, mean / worst damage share per screen, %; `cargo test --release --test cost -- --ignored --nocapture record_new_year`; show = 23:58 clock, steps 3600/6000/9000/12000, hour 0.0; Jan 1 noon = 30 steps before each of the first 3 bursts, hour 12.0):

  | case | screen | with clock mean / worst | no clock mean / worst |
  |---|---|---|---|
  | show | 0 | 4.753 / 13.49 | 4.545 / 13.05 |
  | show | 1 | 6.612 / 15.32 | 6.285 / 15.32 |
  | show | 2 | 11.422 / 26.52 | 7.827 / 22.12 |
  | Jan 1 noon | 0 | 4.153 / 10.54 | 4.139 / 10.53 |
  | Jan 1 noon | 1 | 6.008 / 15.96 | 5.994 / 15.96 |
  | Jan 1 noon | 2 | 7.809 / 20.89 | 7.543 / 19.80 |

  The show costs screen 2 about 3.6 points of mean damage for five minutes a year; an ordinary Jan 1 rocket at most 0.27.
- Next step, the controller's: Opus review of the phase diff, then `scripts/install.sh`. Not installed or pushed yet.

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
