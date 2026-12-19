# 2026-12-19-calendar-events — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 01 | 01-core-advent.md | done | 69cda0b | commit of the cost-recording step; docs commit follows it. installed 2026-12-19 |
| 02 | 02-new-year.md | done | 5ccb2bf | commit of the cost-recording step; docs commit follows it. installed 2026-12-19 |
| 03 | 03-moon-eleven.md | done | 617a35e | last code commit; docs commit follows it. installed 2026-12-19 |
| 04 | 04-birthday-heart.md | done | d5fef52 | last code commit; docs commit follows it. installed 2026-12-19 |

## Handover (newest first)

### Phase 04 (2026-12-19) → controller

- What exists: `src/calendar/dates.rs` (`dates.toml` parsing, 64 KiB cap, `toml::Table`), `LocalClock::birthdays` /
  `with_birthdays`, the heart's window in the schedule (`Events::heart`), `src/sim/heart.rs` (planning, `fit`, untangle,
  gather / hold / scatter) and `State::heart: Option<HeartRun>` (hashed), the renderer's slow tails in the hold,
  `--dates PATH` on `render-png` and `state-hash` (needs `--now`), `FISHLOCK_DATES`, `daylight::load_birthdays`.
- Deviations (all in `00-index.md` "Phase 04 deviations"): spec multipliers instead of its millimetres (cap 4 x cruise,
  reach about 580 mm), a clear-line rule (to the centre and to each fish's own point), candidates ranked by what `fit`
  keeps, even counts only, least-swimming tie-break, 45 mm floor, untangle, window on one date, tetra on ties,
  `HOLD_BEAT` exactly 1/3, settle turn, `--dates` needs `--now`, 64 KiB cap, non-regular files never opened, no
  birthdays without a real UTC offset. Added at the gate: heart 105 mm wide instead of the spec's 90 (see below), the
  gather aims at the hold's first bob position (no 0.6 mm hop), `fit` re-checks the set left after its last drop, the
  dates file is opened with `O_NONBLOCK` and checked on the handle (bytes read, size checked, then UTF-8 decoded;
  non-UTF-8 gets one warning).
- Cost (`docked`, seeds 1-6 whose segment-0 heart forms, ten seconds from one second before the gather; mean / worst damage %;
  `cargo test --release --test cost -- --ignored --nocapture record_heart`):

  | case | screen | with clock mean / worst | no clock mean / worst |
  |---|---|---|---|
  | heart noon (Mar 14 12:00) | 0 | 3.501 / 9.96 | 3.965 / 10.49 |
  | heart noon | 1 | 5.876 / 14.79 | 6.157 / 15.32 |
  | heart noon | 2 | 6.860 / 18.72 | 7.384 / 18.72 |
  | heart 22:00 | 0 | 3.970 / 11.74 | 4.437 / 12.09 |
  | heart 22:00 | 1 | 6.029 / 15.26 | 6.311 / 15.63 |
  | heart 22:00 | 2 | 7.128 / 20.75 | 7.650 / 20.75 |

  The heart is cheaper than the free-swimming tank (the held fish barely move: less damage).
- Budget (release, `cargo test --release --test budget -- --nocapture`): a segment with a heart fast-forwards in 0.191 s
  (docked seed 1) and 0.134 s (row3 seed 2); a full segment with 67 fish 0.211 s / 0.160 s; limit 0.5 s.
- Event-free check: `render-png --fixture docked --seed 1..3` byte-identical to the installed phase-03 binary
  (`~/.cargo/bin/fishlock`); `row3 --seed 1,2 --now 2026-12-24T22:00` identical too.
- Look verdict (controller, before the gate): renders read as hearts, but 26 fish on the 90 mm heart overlapped at the top lobes.
- Gate (Opus review passed, no must-fix; commits 4706421, f80db98, e25b6bd, d5fef52): gather aims at the hold's first bob
  position (no 0.6 mm hop); `fit` re-checks the set left after its last drop; `MAX_FISH` briefly 22; incremental==full test
  also covers hold end and scatter; dates file opened `O_NONBLOCK`, checked on the handle, non-UTF-8 warned once. Final
  (d5fef52): heart `WIDTH` 90 -> 105 mm, `MAX_FISH` back to 30: a 22 cap left the school's other tetras milling through the
  heart, and 26 fish at 90 mm overlapped at the top lobes; at 105 mm 26 fish have a 13 mm gap, 18 fish 18.6 mm. Formation
  unchanged (hearts with >= 80% arrived of 50): docked 48/50, row3 49/50, under-seam 48/50, wide-right / wide-left /
  stacked 50/50, small fixtures 0. Clippy per-file counts unchanged vs 682069c; event-free renders byte-identical to the
  phase-03 binary; event-free hashes unchanged.
- **Renders for Israel:** `~/.cache/fishlock-renders/phase04/` (redone at 105 mm after the gate, crops 800 px now, same file names) — `1-docked-seed1-noon-gather-hold-scatter.png` (26 fish;
  each image is three crops: 3 s before the hold, mid-hold, 4.5 s later after the scatter), `2-docked-seed6-night-...`
  (26 fish, by the temple), `3-row3-seed2-noon-18fish.png`, `4-docked-seed4-night-18fish.png`; raw crops and the render
  script in `raw/`. Dates file used: a temp file with `[[birthday]] date = "03-14"`.
- Next step, the controller's: `scripts/install.sh`, push (gate done).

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
