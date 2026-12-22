# Phase 05 — The quiet tank stays under 8% in every scene

Decided by Israel on 2026-12-22: `00-index.md`, "The cost gates". Background: FACTS, "The quiet tank alone passes the 8% limit".

**Goal:** no ten seconds of docked seeds 1-40 without a visitor change more than 8% of an external on average, with the smallest visible change, and
the gate covers the worst of those scenes without getting slower.

**The change:** fish and vent bubbles are **drawn** at 15 Hz instead of 30, each one on its own even or odd steps. The sim still moves them at 30 Hz.
Nothing else in the tank changes: not the number of fish, their paths, the kelp, the colours or any limit.

## What was measured for this plan (docked, right external, 23:00, `Mode::Off`, no visits)

- **The excess is bigger than FACTS says.** Drawing every frame of the segment and taking the worst 300 in a row gives **9.51%** (seed 16), not
  8.52%. A fixed list of start steps misses the worst windows: they are where 30-45 fish happen to be on the right external at once.
- Only the right external is over. Highest sampled on the others: left 6.87%, laptop 9.82% (limit 14%). Noon is 0.05-0.2 points below 23:00.
- In six scenes at 7.9-8.5%, taken apart: fish cost 4.2-4.8 points, giant kelp 1.2-1.7, bubbles 0.6-0.9, other kelp 0.1-0.6, the rest
  0.2 or less each.

| Seed @ start step | Today | Fish at 15 Hz | Fish and bubbles at 15 Hz |
|---|---|---|---|
| 16 @ 21244 | 9.51 | 7.96 | 7.63 |
| 13 @ 22190 | 9.25 | 7.80 | 7.46 |
| 11 @ 36883 | 9.22 | 7.77 | 7.46 |
| 31 @ 47558 | 8.99 | 7.58 | 7.28 |
| 10 @ 17320 | 8.53 | 7.14 | 6.88 |
| 23 @ 3000 | 8.52 | 7.34 | 7.07 |
| 20 @ 9001 | 8.25 | 6.99 | 6.73 |
| 8 @ 9001 | 8.16 | 7.06 | 6.75 |

- With both, the worst window of **every** offset in seeds 10, 11, 12, 13, 16, 17, 19, 23, 31 and 33 is 7.63%. The other 30 seeds were not swept
  that way: Task 2 does it. With residents on, the top four cases stay at or under 7.63% too.
- Worst single frame in these runs: 15.3%, from up to 18.0% today. The stagger does that; without it a frame gets worse than today.

## Decisions

- **Both, not fish alone.** Fish alone leaves 0.04 points. Bubbles bring it to about 0.37.
- **Rejected, do not retry:** only the slow species at 15 Hz with kelp at 5 Hz and bubbles at 15 Hz (still 8.02%); a slower `KELP_PACE` on top of
  that (7.82-7.93%); fewer fish or other homes (changes the scenes). Kelp stays as it is, so baubles and seahorses need nothing.
- **Renderer only. No new `State` field and no change under `src/sim/`.** `state-hash` prints the same before and after, for any seed and step.
- **The frame stays a pure function of the `State`.** The renderer must not remember where a fish was: a fresh renderer and an incremental one
  must draw the same (`incremental_frames_equal_full_redraws`), and savers start at different steps.
- **How to get last step's place:** `pos - vel * DT` for a fish, and `pos.y` plus one step of rise for a bubble. That is exact except in the step in which
  `confine` pushed the fish back or a drive changed `vel`. Measured on six seeds: off by more than 0.7 mm in fewer than 1 of 1,000 fish-steps, by
  more than one art pixel in 12 of 6.8 million, for one step. Accepted.

### Task 1: Draw fish and bubbles at 15 Hz
```task
model: opus
review: yes
needs: none
files: src/render/pixel/mod.rs, src/render/pixel/fish.rs, src/render/pixel/creatures.rs, tests/snapshot.rs, tests/snapshots/
check: cargo test --lib render::pixel
```
**The rule**, in one small helper that both use: `lag(step, key)` is 1 when `step + key` is odd, else 0, and 0 at step 0. The thing is drawn as it was
`lag` steps ago.

- **Fish** (`PixelRenderer::fish` in `mod.rs`): the key is the fish's index in `state.fish`. Place and swim frame both come from the lagged step, so a
  fish changes both at once. The angler's stalk and lure already get the fish's `x, y`: give them the lagged ones.
- **Bubbles** (`creatures::bubbles`): the key comes from `phase` (0 to TAU, random), for example 1 for the upper half. Rise and sideways wobble both use the lagged
  time. The rise per second is `RISE_BASE + RISE_PER_SIZE * size`, already `pub(crate)` in `crate::sim`. The function needs the step as well as,
  or instead of, `time`.
- **A fish with `vel == V2::ZERO` has no lag** (the cleaner's host in its hold).

**Traps**
- **The swim frame must be `beat_time` of the lagged step, not `beat_time` minus `DT`.** During a heart's hold the beat runs at 1/3 pace, so taking off a
  whole `DT` every other step makes the clock run backwards and the tail flickers. Give `beat_time` the lag and work out both its `time` and its
  `step` from the earlier step. With lag 0 it returns what it does now, so its tests keep their numbers.
- `local_step - lag` must not underflow at step 0.
- Leave `facing` and `fear(shark, f.pos)` on the current step: a turn lasts 12 steps and a puffer's size changes rarely.
- Babies (`residents/baby.rs`), the wrasse, the resident lid's bubble, jellies and every visitor stay as they are. They are few, and the wrasse
  works on the host only while it stands still.
- `fish::sheet()` is pinned by a hash. It must not change.

**Tests**
- A lone fish in open water, swimming straight with no turn: over 60 steps its canvas changes only on steps where its lag is 0, and on the other
  steps it is drawn where the step before had it. The sim's own `advance_to` moves it, so the test covers `vel` against `pos`.
- Two fish with indices 0 and 1 never change on the same step.
- The same for one bubble of each key, and both keys occur about equally often in a real scene.
- In a heart's hold the swim clock never goes backwards from one step to the next (docked; `incremental_frames_equal_full_redraws...` for the heart in
  `mod.rs` shows how to get one), for a fish of each parity.
- Steps 0 and 1 draw without a panic, and a standing fish (`vel` zero) is drawn at `pos` on both parities.
- The incremental tests pass unchanged. Do not touch them.

**Pins and snapshots.** `tests/snapshots/pixel.txt` and the eight hashes in `mode_off_is_the_old_tank` change on purpose: step 900 puts half the fish one
step back. Before re-pinning, show that only fish and bubbles moved, by at most a cell or two: render docked seed 7 `--secs 30` before and
after, at 12 and 23, and look at the difference. Then bless, re-pin, and correct that test's doc comment: the hashes are now those of this
phase, and what still ties `Mode::Off` to the tank before the residents is the sim, whose `state-hash` did not move.

**Look at it.** Copy the `fishlock` binary built before your change to a scratch folder. For docked seed 16 around step 21244 (the crowd) and seed 1, render
eight steps in a row (`--secs` takes fractions: step / 30) with each binary, crop the same busy piece of `screen1.png`, and put both strips one
above the other. What to judge: a tetra or silver now moves 1-2 art pixels every other step instead of up to 1 every step, neighbours do not all
move together, tails do not flicker, no fish or bubble jumps back. Keep the strips in `~/.cache/fishlock-renders/quiet-05/`.

**Done:** the check and `cargo test --test snapshot` pass. `state-hash --fixture docked` is the same before and after for seeds 1, 7 and 16 at steps 900 and
21244. In your report: what the strips show, and the strips' path.

### Task 2: The gate covers the worst scenes
```task
model: sonnet
review: no
needs: 1
files: tests/cost.rs
check: cargo test --release --test cost -- damage_and_draw
```
**The gate** (`damage_and_draw_time_stay_inside_the_cost_gates`) keeps its 36 cases (six seeds, two hours, three screens, default residents) and gains the eight rows
of the table above: right external (screen 1), 23:00, `Mode::Off`, same limits, one named table of (seed, start). Put the "today" number next to each
row, so a reader sees why the row is there. `run_picked` takes the `Picks`.

**Its speed.** Today it takes 31 s alone, because every case runs `REPEATS` times to get the best p99. Damage repeats exactly, so only a p99 over the limit
needs another try, as `drawn_residents_stay_inside_the_cost_gates` already does. With that rule, 44 cases must take less than today's 31 s. A case
passes on time when one of up to `REPEATS` runs is within `DRAW_P99_MS`: the same rule as "the best of them is".

**The sweep.** Add an `#[ignore]` recorder, `record_quiet_tank_sweep`, that draws every frame of segment 0 for docked seeds 1-40 on the right external at 23:00
(`Mode::Off`, no visits) and prints, per seed, the worst mean of any 300 frames in a row and where it starts, worst first.
- It costs about an hour of CPU: 5 minutes on 14 threads, 6 to 7 on 11. Split each seed into four parts that overlap by 300 frames, so no window is lost, and share the
  parts among `std::thread::scope` threads: at most half the cores, since Israel is using the computer. Threads are fine here, this is a test.
- `unvisited` gives a sim without visits. It clears them for its own segment only, so end before `SEGMENT_STEPS`.
- Put in its doc comment how to run it (as the other recorders do), how long it takes, and the worst value it found.

Run it **once**, under `nice`, in the background, after Task 1's change is in your copy. That run is the proof of "every scene of seeds 1-40", so its
table goes in your report.
- Every seed at or under 8%: done. If a seed not in the gate is worse than 7.5%, add its window to the table of rows.
- A seed over 8%: do not raise the limit, drop the seed or change what is drawn. Report the seed, the step and the number.

**Tests that must keep holding, unchanged:** `the_resident_gate_fails_something_as_expensive_as_the_fish` wants the fish to add over 1 point on every screen. They get about a third
cheaper, from 2.35-3.63, so it should still pass with room. `ADDED_MAX`, `EXTERNAL_MAX`, `LAPTOP_MAX`, `FULL_FRAME` and `DRAW_P99_MS` stay.

**Done:** the gate passes; the eight rows print the last column of the table to about 0.05 (a different key for the bubbles moves them slightly; more than
0.2 off means something is wrong in one of the two tasks); the gate takes less than 31 s on a quiet machine; the sweep's table is in the
report; and the whole `cost` binary passes once at the end.

## For the handover

- README "Known landmines" still says the worst external is 7.49%, and FACTS says 8.52%. The sweep's number replaces both, together with the
  finding that fixed start steps miss the worst windows.
- The rich-tank spec says "Movement stays at 30 Hz". That is still true of the sim; only the drawing is at 15 Hz.
- Israel's own desk (`under-seam`, 40 seeds, nine windows each, not every offset): its right external goes from 7.81% to 6.33% at worst.
