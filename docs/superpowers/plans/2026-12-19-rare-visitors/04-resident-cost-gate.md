# Phase 04 — The resident cost gate judges a resident where it draws

Decided by Israel on 2026-12-22: `00-index.md`, "The cost gates". Background: FACTS, "The quiet tank alone passes the 8% limit".

**Goal:** `drawn_residents_stay_inside_the_cost_gates` (`tests/cost.rs`) covers all ten residents, holds a resident to the damage limits only
on a screen where it draws, and fails when a resident becomes expensive, even on a screen where the quiet tank is cheap.

**Tests only.** `tests/cost.rs` is the only file that changes. Nothing in `src/`, no pinned hash, no snapshot. The quiet tank's own
excess is phase 05: do not fix it, work around it or report it as a failure here.

## Decisions

- **Own screen = pixels, not geometry.** A resident draws on a screen when, during the run, the frame with it differs from the frame of the
  same `State` with only that kind taken out. No positions, no `sees`: that would copy the drawing code into the test. A resident can have
  several own screens in one run (a baby follows its parent); all of them are judged.
- **Not `Mode::Off`.** Forcing a kind also leaves room for one or two other residents, and a cleaner's host swims differently, so a comparison
  with `Mode::Off` differs on screens the resident never touches. Take the kind out of the state just before drawing; the sim is the same one.
- **Two damage limits on an own screen:** the run's mean stays within 8% (external) / 14% (laptop), as today, and what the resident *adds* to
  the mean stays within `ADDED_MAX = 0.005` (0.5 points of the screen, both kinds of screen). Added = mean with it minus mean without it.
  The second limit is new. Without it a flounder on docked's left screen (quiet tank 2.7%) could cost 5 points and pass.
- **Every screen**, own or not: worst frame under `FULL_FRAME`, draw p99 within `DRAW_P99_MS`.
- **A case that draws on no screen fails.** Otherwise a wrong start step or a kind that stopped drawing would pass unseen.
- **Seeds:** the first three seeds of 1..=20 that hold the kind (today 1..=10), for every kind. For the seven old kinds that gives the same
  seeds as now. Never skip a seed because it is expensive. `EXTERNAL_MAX`, `LAPTOP_MAX`, `FULL_FRAME` and `DRAW_P99_MS` stay.
- `damage_and_draw_time_stay_inside_the_cost_gates` and `a_visitor_crossing_stays_inside_the_frame_and_time_gates` stay as they are.

## Measured for this plan (docked, 300 frames, this commit)

Mean % on the own screen, and points added. Screens: 0 left external, 1 right external, 2 laptop. Damage is deterministic, so the gate should
print these numbers; timings are not.

| Kind | Seed: own screen | Own mean %, 12 h / 23 h | Added, points |
|---|---|---|---|
| flounder | 4: 2, 10: 0, 18: 2 | 8.13 / 8.43, 2.82 / 3.28, 7.55 / 7.79 | 0.261, 0.093, 0.254 |
| octopus | 1: 2, 2: 0, 3: 2 | 7.01 / 7.29, 5.04 / 5.52, 8.29 / 8.60 | 0.060, 0.002, 0.063 |
| hermit | 10: 2, 12: 2, 20: 0 | 6.00 / 6.26, 6.69 / 6.93, 4.66 / 5.13 | 0.047, 0.002, 0.011 |
| starfish | 1: 1, 2: 2, 3: 1 | highest 6.22 external, 7.94 laptop | 0.000 (once -0.001) |
| seahorses | 1, 2, 3: 1 | highest 7.05 | 0.009-0.019 |
| lid | 1, 2, 3: 2 | highest 8.46 | 0.042-0.062 |
| ring | 1: 2, 2: 1, 3: 2 | highest 6.92 external, 8.42 laptop | 0.030-0.087 |
| cleaner | 1, 2, 3: 1 | highest 7.02 | 0.039-0.045 |
| baby | 1: 1, 2: 0, 3: 2 | highest 5.90 external, 8.38 laptop | 0.035-0.144 |
| ghost (23 h only) | 1, 2, 3: 0 | highest 5.69 | 0.001-0.002 |

- Every case has exactly one own screen, and every one passes. Docked seed 10's right external is at 8.19 / 8.38% in the flounder's run
  and the flounder never draws there: that is the case the old rule got wrong.
- Taking all the **fish** out instead (seed 1, step 5370, noon) gives means 3.65 / 6.19 / 7.18% and added 2.35 / 3.37 / 3.63 points: far over
  `ADDED_MAX`, with every mean under its limit.
- All of the above took about 1.1 s per case (kind, seed, hour) in release with one `Sim` feeding all three screens, each drawn
  with and without the kind. The whole `cost` binary takes 110 s today.

## Facts and traps

- `State` is `Clone`, with its scene in an `Arc`. Build the scene without the kind once per run (`(*state.scene).clone()`, then clear the field of
  `scene.residents`), and per step clone the state and swap the `Arc` in.
- **The babies are drawn from `State::babies`**, not from the plan: taking `Baby` out must also set `babies = None`. The other nine are
  drawn from `scene.residents` alone. Use an exhaustive `match` on `ResidentKind`.
- The run clears `scene.visits` (`run_picked` does). Clear them in both versions.
- The two versions need a `PixelRenderer` and a `Framebuffer` each per screen, both drawn every step from the warm-up frame on: damage is the
  rects each `draw` returns against its own previous frame. The warm-up frame is not counted.
- Time only the draw with the resident. State clone, second draw and comparison stay outside the clock.
- `Framebuffer` is `PartialEq`. Comparing every 5th step is enough, and a screen needs no more comparing once a difference is found.
- Damage repeats exactly, so only a p99 over the limit needs another try. The rule today is "the best of `REPEATS` runs is within the limit",
  which is the same as "one of up to `REPEATS` runs is": stop at the first that is. `run_picked` can do the retries.
- The gate is release only (`cfg_attr(debug_assertions, ignore = ...)`), and the engine runs it as `cargo test --release --test cost --test budget`:
  the tests must stay in the test binary named `cost`.

### Task 1: Judge a resident on its own screens
```task
model: sonnet
review: yes
needs: none
files: tests/cost.rs
check: cargo test --release --test cost -- resident
```
The new measuring and judging, for the seven kinds in `DRAWN` today. The case list stays as it is.

**Shape** (names are yours where not given here):
- `ADDED_MAX`, with a doc comment that says why it exists and the largest measured value (flounder, 0.26 points on the laptop).
- One function that takes a kind out of a `State`, as described in the traps.
- One measuring function for a case: one `Sim`, all screens, returning per screen the `Run` (mean, worst, rects, sorted ms), the mean
  added, and whether it draws there. It takes *what to remove* as a parameter (a closure or similar), because a test below removes the fish.
- One pure judging function from a screen's result (external or laptop, mean, added, draws, worst, p99) to its failure texts, and the
  case-level rule "draws on no screen". The gate only loops, prints and asserts. Failure texts name kind, hour, seed, screen and the number,
  as today.
- The printed table gains the points added and a mark on own screens.

**Tests** (put `resident` in their names, so the check runs them):
- The judge, on made-up numbers, in debug too: an external at 8.5% where the resident does not draw passes; the same where it draws
  fails; mean 4% with 0.6 points added fails and with 0.3 passes; the laptop uses 14%; a full-frame change and a slow p99 fail on a screen
  where it does not draw; a case that draws nowhere fails.
- The measure, on a real run (release only): docked seed 1, step 5370, noon, with the fish as the thing removed. Every screen draws, every mean
  is under its limit, and the judge still fails every screen for what is added. This proves the gate sees something expensive. Assert added
  over 1 point rather than exact numbers: phase 05 may make the fish cheaper.
- A kind that is not in the scene, taken out, adds exactly 0 and draws on no screen (release only).

**Done:** the seven kinds pass, the table's means and added points match the ones above to 0.01, and `mean` agrees with what `run_picked` gives
for the same screen and start (check one case by hand; no test needed).

### Task 2: The flounder, the octopus and the hermit join
```task
model: sonnet
review: no
needs: 1
files: tests/cost.rs
check: cargo test --release --test cost -- drawn_residents
```
`DRAWN` and its "open question to the owner" comment go away: `resident_cases` and `record_resident_cost` loop over `ResidentKind::ALL`.

**Cases.** Seeds come from 1..=20, and the assert that three were found stays, with its text updated. Each new kind runs at noon and at 23:00, 10 s from:
- **Flounder:** one second before its first move (`moves`). The glide takes about 2-3 s, with a puff at each end, so the run holds all of it.
- **Octopus:** one second before its crawl (`crawl`, first of `legs`) when it has one, else one second before its first peek (`peeks`). The
  crawl costs about ten times a peek. Docked seeds 1 and 3 crawl from the chest; seed 2 lives in the wreck and only peeks.
- **Hermit:** one second before its shell swap (`swap`) when it has one, else step 3000. Seeds 10 and 20 swap; seed 12 does not.

The first starts are 12231, 17230 and 13226 (flounder), 720, 5751 and 720 (octopus), 21592, 3000 and 35448 (hermit). Derive them from the
plans, never write them in: phase 05 may move things. The start of the seven old kinds does not change.

Update the doc comments of `resident_cases`, the gate and `record_resident_cost` to say what they do now: ten kinds, seeds 1..=20, limits on
own screens, frame time and full frames everywhere. The recorder keeps comparing with `Mode::Off`: it shows what a resident changes in the
whole tank, the gate shows what its drawing adds.

**Done:** all ten kinds pass with no limit changed and no seed skipped; the three new kinds print the means of the table above to 0.01; the
`cost` binary as a whole takes no longer than about 2 minutes. If a case fails on damage, compare it with the table first: a different
number means a wrong start, seed or removal, not an expensive tank.
