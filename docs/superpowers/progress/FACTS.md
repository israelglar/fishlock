# Facts (append-only, one bullet each)

- v1 baseline 2026-12-17: one segment (54,000 steps, 12 fish) fast-forwards in 0.047 s docked, 0.010 s mobile, process start
  included. `render-png --fixture docked` takes 0.11 s.
- v1 has about 3,300 lines in `src` + `tests`. `cargo test` is slow in debug because of per-pixel render tests (about a minute).
- Live X right now: Samsung 3440×1440 (`SAM-0F1E-43575354`, 797×333 mm) at 0,0 and laptop (`CSO-1615-00000000`, 344×215 mm) at
  3440,0. `~/.config/fishlock/layout.toml` describes only the docked desk (two `DUS-2700-00000001` + laptop below).
- Art pixels: 6 device px on the externals and the wide screen (1.40 / 1.39 mm), 11 on the laptop (1.48 mm).
- Mockup screenshots: in a scratch folder outside the repo, `npm i playwright-core`, launch
  `chromium` with `executablePath: '/usr/bin/google-chrome', headless: true`, open the mockup file, then in the page:
  `mock.pause(); mock.setHour(23); mock.setView('all'|'left'|'right'|'laptop'); mock.whale(t); mock.turtle(t); mock.step(n)`
  and screenshot `#c`. The mockup's functions are top-level, so `page.evaluate` can also call `h2`, `n1`, … for test values.
- Mockup damage with 4×4 tiles: externals 5.0–5.2% average, laptop 8.4–9.1% (noon / night), worst frame 22%.
- No Xvfb here, and Xephyr would open a window on Israel's desktop: don't. Use `fishlock smoke` (unmapped windows).
- The saver must full-redraw after Expose/Map: picom drops the area under the password box.
- xsecurelock restarts every saver on wake and on monitor changes, so start-up time (fast-forward + backdrop) is what the
  user sees as black.
- The live setup (wide + laptop) uses automatic placement: wide at (0, 0), laptop at (813, 118) mm. `layout.toml`'s `default`
  profile is refused there with `no monitor for DUS-2700-00000001 #0`, which is correct.
- According to the X server source, RandR monitors report the output's mm size unrotated for rotated screens. Read in the
  source, not tested on a rotated screen; `layout::sane_size` handles both cases.
- xsecurelock can be running while a phase works (Israel's screen was locked overnight). `smoke` and `install.sh` are fine then.
- `pgrep -f fishlock` also matches xss-lock, the locker wrapper and the orchestrator itself: never `pkill` by that name.
- Mockup lengths quoted in the spec can be art pixels labelled as mm (far ridges were). When a spec size looks far from the
  mockup, check whether × 1.5 explains it, and follow the mockup.
- `render-png --fixture F --seed N --hour H --out DIR` writes `overview.png` plus `screenN.png`. The overview is downscaled: thin
  stems can look cut off in it, so zoom into `screenN.png` before calling something a bug.
- The monitor set changes while phases run (the wide screen was unplugged mid-phase on 2026-12-17), so `smoke` may report one saver or two.
- Judging looks: montage `overview.png` of seeds 1-6 with ImageMagick (`montage ... -tile 2x -geometry 1000x+6+6`), then zoom into
  `screenN.png`. Six seeds mislead about frequencies (the wreck was on the laptop in 5 of 6, 49% over 500 seeds): count over hundreds.
- Counting scenes: a scratch crate outside the repo with `fishlock = { path = ... }` can loop `Sim::new(world, seed, 0).state.scene`.
- A rock wall never reaches further than 45 mm (`WALL_MAX`) from its cliff, so keeping 45 mm from cliffs is enough to avoid walls.
- Israel's real docked desk has the laptop centred under the seam (`under-seam` fixture); `docked` has it under the right screen.
- An infinite coordinate in a hand-built `World` hangs `has_shown_water`; `layout.rs` rejects such values before that.
- `render-png --sheet --out DIR` writes every species x 4 swim frames x 3 facings at 8x: the quick check after touching fish drawing.
- Damage breakdown on docked's right external, the busiest screen (seeds 1-6): fish about 3 points, kelp and giants 2-3, bubbles 0.8, everything else under 0.2 each.
- Slower kelp sway and smaller giant sway each save about 0.3-0.4 points on the worst seed; a smaller leaf flick saves under 0.1.
- The overview can't show kelp on art-pixel seams well: the two images have no bezel gap, so giant kelp looks shifted between external and laptop. It isn't.
- To compare cost variants without touching the repo: `git worktree add --detach` in the scratch folder with its own `CARGO_TARGET_DIR`.
- RNG lanes must be unique: two features with the same lane constant get tied together. A test now scans `src` for duplicates (`every_rng_lane_in_the_crate_is_unique`).
- Anything that should always be in sight must not range over the hull of several screens: between an external and the laptop below it, docked hides about 124 mm of water.
- Damage is cheapest when all of a creature changes on the same 10 Hz step; a halo's dither only costs when its centre or level changes.
- zsh does not split `$R args` stored in a variable: put render loops in a `bash` script.
- Timings drift between runs on this laptop (0.22 s and 0.33 s for the same replay): compare with `~/.cargo/bin/fishlock.prev` before blaming a change.
- `Env::sees` checks x only. Anything anchored to a ground row and clamped to the canvas shows up as a ghost on the screen above: return when the row is
  past the canvas height.
- The fast-forward gate (`tests/budget.rs`, 0.5 s) can fail at 0.6 s on battery with other jobs running; the older binaries are as slow then.
- To find `pub` items nobody uses, compile the crate as one binary in a scratch copy: rustc then reports them.
- In `layout.toml` the first matching profile wins and the top-level `[[screen]]` list comes first, so a `[[layout]]` block added for a desk it already covers is ignored.
- Advent cost, `docked` seeds 1-6 (mean / worst %): Dec 24 22:00 vs no clock: screen 0 4.378/11.03 vs 4.377/11.03, screen 1 6.498/15.46 vs 6.449/15.26, screen 2 7.803/20.99 vs 7.803/20.99; Dec 19 12:00: 3.878/9.03, 6.300/14.92, 7.542/18.39 vs 3.878/9.03, 6.291/14.86, 7.542/18.39. Only the biggest screen (1) pays, at most 0.05 points mean.
- `render-png --now` sets the local time at step 0; to find the crab, diff two renders a day apart (Dec 23 vs 24 noon): the only changes are the hat (10 cells) and one bauble + star.
- New Year cost, `docked` seeds 1-6 (mean / worst %), with clock vs none: show (23:58, steps 3600-12000): screen 0 4.753/13.49 vs 4.545/13.05, screen 1 6.612/15.32 vs 6.285/15.32, screen 2 11.422/26.52 vs 7.827/22.12; Jan 1 noon, 30 steps before a burst: 4.153/10.54, 6.008/15.96, 7.809/20.89 vs 4.139/10.53, 5.994/15.96, 7.543/19.80. Only the show on screen 2 is costly (+3.6 points mean).
- The mean synodic month alone misses published full moons (2025-2027) by up to 13 h; Meeus's 7 largest periodic terms bring it within 4 min (`calendar/moon.rs`).
- 2026-12-24 is a full moon (01:28 UTC): since phase 03 every Christmas Eve 2026 render and `record_advent_cost`'s "Dec 24 22:00" include moonlight (its numbers did not move: damage is frame-to-frame, a constant light costs nothing).
- Moon/spawning/11:11 cost, `docked` seeds 1-6 (mean / worst %), clock vs none: full moon (Nov 24 22:00) identical (4.377/11.03, 6.449/15.26, 7.803/20.99); spawning 60 s into an episode 4.582/11.64, 6.619/15.68, 7.430/19.33 vs 4.555/11.61, 6.551/15.63, 7.348/19.24; 11:11 3.863/9.71, 6.252/14.37, 7.438/18.81 vs 3.856/9.71, 6.252/14.37, 7.431/18.81.
- Good dates for `--now` checks: full moon 2026-11-24 (and 12-24), spawning evenings 2026-11-27..29 (docked seed 1 spawns 21:07:20-21:10:20, `--secs 440..620`), 11:11 any day.
- `wreck::portholes()` walks the whole hull with noise; `arch::moss()` rebuilds the arch mask: both are cached in `elevens.rs`, don't call them per frame.
- Overlays on backdrop set pieces must come from the props modules' own per-cell code (refactor, then `cmp` before/after renders): `render-png` PNGs of seeds 1-6 stayed byte-identical through the refactor.
- Heart school counts, mean tetras / silvers per tank (50 seeds): docked 17.8 / 18.2, row3 17.3 / 18.7, under-seam 16.8 / 17.2, wide-right 12.4 / 13.6, wide-left 13.3 / 12.7, stacked 14.3 / 14.7. Fixtures mobile, tiny, small, lowres (3.5-4 of each), wide-only (9), below-one (10), mirrored (7) never reach 12: no hearts.
- Heart formation (hearts / with >= 80% arrived, 50 seeds): spec rules without the line rule docked 50/32, row3 46/46; chosen rules (clear line) docked 49/49, row3 46/46, under-seam, wide-right, wide-left, stacked 50/50; `GATHER_SPEED` 2.5: 45/45 docked, 40/40 row3; the spec's literal 54 mm/s (1.6): 31 docked. The test's window (steps 600-6000): docked 48, row3 49, under-seam 48.
- A fish in docked's laptop trench has no straight water line to the externals: the heart's reach needs the clear-line rule (without it 18 of 50 docked hearts had under 80% arrive).
- Heart cost (105 mm heart), `docked` seeds 1-6 (mean / worst %), clock vs none: noon 3.501/9.96, 5.876/14.79, 6.860/18.72 vs 3.965/10.49, 6.157/15.32, 7.384/18.72; 22:00 3.970/11.74, 6.029/15.26, 7.128/20.75 vs 4.437/12.09, 6.311/15.63, 7.650/20.75. Budget: a segment with a heart 0.191 s docked, 0.134 s row3 (release).
- Heart look: 26 tetras on a 90 mm heart overlap at the lobes; capping at 22 leaves strays milling through it; 105 mm with the whole school reads best (26 fish 13 mm gap, 18 fish 18.6 mm).
- Good `--now` checks for the heart (`--now 2026-03-14T12:00|22:00 --dates FILE` with `date = "03-14"`, mid-hold): docked seed 1 `--secs 339.083` (screen1, 26 fish); docked seed 6 `--secs 631.350` (screen0, 26, by the temple); docked seed 4 `--secs 1740.183` (screen1, 18); row3 seed 2 `--secs 930.017` (screen1, 18); row3 seed 1 has no heart in segment 0.
- Wreck hull (local cells, anchor row 2 under the ground): the hole (`hole < 0.95`) is 234 cells, centroid (-4.7, -12.8), x -16..7, y -19..-7 (den point `WRECK_HOLE` (-7 mm, 16 mm up)). Porthole glass not under moss: 0: 4 cells at (-75.5, -15); 1: 7 at (-42.9, -20.7); 2: 14, a whole disc, centroid (24.3, -24.5); 3: 16 at (36.1, -25.7). The ghost uses porthole 2.
- Resident eligibility, docked, 200 seeds, each kind forced alone (%): flounder 14.5, octopus 100, starfish 100, seahorses 100, lid 100, hermit 16.5, cleaner 100, baby 100, ghost 68.5 (needs a wreck), ring 100. `small`: no starfish, seahorses, cleaner, ghost, flounder or hermit; mobile ghost 22.5.
- Flounder tuning, docked scenes with a 2-spot chain of 200: spec numbers (36 mm spot, 4 var, 50-150 spacing, roots 12) 3; kelp-only roots 8 mm 7; 36/50/150/var 8/vent 6 9; 30/40/150/8 38; 30/40/250/8 46; chosen 32/45/250/8 29 (14.5%); spots allowed in front of temple or arch 81 (rejected).
- Corals grow on boulders: no boulder is free of coral roots, so a "no coral root near the crown" rule for the starfish left 0% of boulders. Plants drawn with the piece overlays hid it, so it draws right after the kelp.
- Seed 1 on docked holds all three drawn kinds (starfish boulder 3 from the left, seahorses plant 7 at 0.53, ghost piece 1); ghost windows 357.3-384.5, 919.1-943.6, 1576.4-1604.3 s. Seed 6 has no wreck.
- Ghost halo: with the canvas's quadratic falloff (5 cells, 0.45) only tinted the porthole rim and the light read as a lit square; (7, 0.7) reads as a glow. A 5 x 11 seahorse pair read as pods; 7 x 14 reads as seahorses.
- `FloorPlan::slots` can return the same x twice, which slightly weights flounder spot draws; dedup (`spots.dedup_by` after a stable sort) in phase 03 and re-bless after looking.
- Resident cost: drawn kinds add at most 0.015 points mean over `Mode::Off` (docked, 12:00 and 23:00); worst external mean 7.00% with seahorses at 23:00 seed 1. Scene build docked 2.50 ms with residents vs 2.41 ms without.
- Lid / ring cost (`record_resident_cost`, docked seeds 1-3, 10 s from 1 s before the first window; mean / worst %, forced vs Off): lid 12:00 screen 2 7.603/19.00 vs 7.526/18.91, 23:00 7.881/21.51 vs 7.806/21.18; ring 12:00 screen 1 6.630 vs 6.620, screen 2 7.667/17.96 vs 7.611/17.96, 23:00 screen 2 7.939/21.51 vs 7.883/21.18; other screens equal. At most +0.08 points mean. Gate worst: externals 7.20% (lid 23:00 seed 3 screen 1), laptop 8.46%.
- Every docked chest of seeds 1-8 is on the laptop, and the external above it `sees` the chest's x: an unguarded lid bubble reaches that screen after about 6 s (plan review measured it by removing the ground-row guard).
- Docked seed 1 forced `--resident lid --resident ring`: burps 383.6, 948.1, 1492.2 s; rings 492.5, 930.4, 1123.0, 1497.1 s on vent 1 (laptop, column ~2132 px of `screen2.png`); the laptop's ring pops after 6-7 s. row3 seed 5 / mobile seed 5 hold both (burp 349.4 s, ring 392.8 s); row3/mobile seeds 1-3 have no chest.
- `render-png` into an existing `--out` folder leaves older `screenN.png` files there: a one-screen fixture after a three-screen one shows stale screens. Use a fresh folder per render.
- The quiet tank alone passes the 8% limit in scenes the cost gate never ran (it runs seeds 1-6). Docked seed 10, 10 s from 1 s before the first flounder move, screens 0 / 1 / 2, mean %, flounder forced / `Mode::Off`: 12:00 2.65/2.60, **8.08/8.08**, 5.98/5.98; 23:00 3.11/3.06, **8.27/8.27**, 6.22/6.22. `Mode::Off` at 23:00 also: seed 8 8.16, seed 20 8.25, seed 23 8.52. Flounder, octopus and hermit add at most 0.10 points to a recorder mean.
- Good seeds for the floor walkers, forced: docked 10 (all three; chest octopus), docked 14 (wreck crawl past the bow), docked 54 (wreck crawl past the stern), docked 4 (flounder on the laptop), row3 2 (all three), mobile 8 (hermit), 18 (chest crawl), 79 (flounder and hermit). The first three docked flounder seeds are 4, 10, 18.
- A piece's footprint is wider than what stands on the sand: the wreck's is 140 mm each way, but its hull leaves the sand about 40 mm from the centre at the bow and 110 mm at the stern. Use `BOW` / `STERN`, not `span()`, to ask "is this open sand?".
- 89% of octopus crawls on docked start exactly 25.0 s into the scene: the first gap before a peek nearly always fits.
- Checking the cost or look of a cleaner station: mobile seeds 1-3 cannot hold one (4-8 can; seed 4 first holds at 392.4-404.4 s). In docked seeds 1-8 no station shares columns with another screen, so a wrasse ghost on the screen above only shows in a test that moves the boulder onto the laptop.
- Forced babies on docked seeds 1-12 never have an Idol or Butterfly parent: use mobile (seed 1 Idol, seed 2 two Butterflies).
- Cleaner / baby cost (`record_resident_cost`, docked seed 1 group, mean %, forced vs Off, screens 0/1/2): cleaner 12:00 3.77/5.68/7.55 vs 3.77/5.98/7.55, 23:00 4.22/5.85/7.81 vs 4.22/6.15/7.81 (a visit is cheaper than none: the host hangs still); baby 12:00 4.00/5.88/7.68 vs 3.95/5.86/7.65, 23:00 4.48/6.05/7.96 vs 4.43/6.04/7.93. Tightest gated laptop mean 8.38% (baby 23:00 seed 3). Cleaner + two babies fast-forward one segment in 0.32 s docked, 0.13 s row3.
- Visit slots: 5.18 per 30-minute scene on average (4-7), the same for every fixture, since the stream never depends on the tank. The longest crossing is a whale's: 48 s docked, 59 s row3.
- Seed 7 (docked and wide-right) starts its first turtle at step 836, so the snapshot step 900 has a visit under way: a visitor RNG change that touches that slot breaks `mode_off_is_the_old_tank`.
- Rare-visitor roll with lane `0xF15B_0015` and weights 9/9/9/4/4/1/1%, 3,000 docked seeds: a scene has a manta 37.7%, dolphins 37.8%, boat 38.5%, shark 19.7%, bottle 18.5%, diver 4.4%, swordfish 4.2%, none of them 9.7%.
- Only some screens show the surface: automatic placement aligns bottoms, so in `row3`, `wide-left` and `wide-right` the laptop's top is 126-129 mm under it.
- Bait-ball prototype (docked, row3, wide-right, mobile, seeds 1-8; a point crossing at 45 mm/s, y 150): mean distance from the school's centre 17 mm at rest; near the shark 25 mm with no reaction, 11.6 mm with cohesion x4 and `APART` x0.5; 5-8 mm with cohesion x8 or higher climb and speed limits (too tight). `hidden_steps` stayed at most 159 in every variant.
- Manta cost, `docked` seeds 1-3 at 12 and 23 h, 10 s from 10% inside each screen (mean / worst %), screens 0/1/2: 4.69/10.9, 6.93/15.1, 7.67/20.4; draw p99 at most 1.28 ms.
- Swordfish cost, same runs, the whole visit in the 10 s: 4.08/11.2, 6.29/14.7, 7.67/20.4; draw p99 at most 0.87 ms.
- Bottle cost, same runs, sinking down the middle of each screen from its top: 4.04/10.2, 6.26/14.7, 7.85/20.4; draw p99 at most 0.83 ms.
- Visitor rolls, lane `0xF15B_0020`: all six of seed 7's segment-0 slots roll 0.39 or more, above every rare cut, so adding the later kinds leaves its pins alone.
- Bottle fit, a free column over 200 seeds (with the vent rule / ignoring vents): docked 189 / 198, mobile 64 / 107, below-one 7 / 59. The vent rule, not floor space, is what limits small setups.
- On the laptop at 23:00 the water is about as dark as a dark-lit body: a dark visitor needs lit edges there. On the externals it stands out without them.
- Boat cost, `docked` seeds 1-3 at 12 and 23 h, 10 s (mean / worst %), screens 0/1/2: passing from hull centre 10% inside an external 8.96/15.2, 11.23/18.9, laptop not run (no hull there); anchor going down over the screen's middle 4.24/10.7, 6.87/15.0, 7.94/21.5; draw p99 at most 1.42 ms.
- Dolphins cost, same runs, 10 s from the start of a dive over an external's middle (laptop: the visit's first 10 s, pod not on it): 5.67/12.8, 7.80/16.6, 7.67/20.4; draw p99 at most 1.02 ms.
- The night light tints greys strongly blue: a dolphin back of `0x43566e` vanished into the water at 23:00 on the externals too; `0x6a7e94` stays visible.
- On docked the laptop shows nothing of a passing boat (its top is below the 300 mm where the shade ends), only an anchor and chain, and only for columns from about x 740 to 1080 mm; the external above shares those columns.
- Whole-frame pixel diffs with a boat: the shade alone changes thousands of device pixels, so a hull test must threshold on colour difference (over 80: about 8,000 pixels without the hull, over 40,000 with it).
- A lying anchor is mostly hidden by plants and tufts in most docked scenes. Docked seeds that drop it over the left external (segment 0): 20, 60, 97, 101, 110, 112, 115, 120.
- A forced resident against `Mode::Off` is not that resident's cost: forcing still leaves room for one or two others and a cleaner's host swims differently, so screens it never touches change too. Take the kind out of the `State` just before drawing (`without` in `tests/cost.rs`).
- What one resident's drawing adds (docked, 10 s gate cases): at most 0.26 points of a screen (flounder on the laptop), against 2.35-3.63 points for all the fish. In every case it draws on exactly one screen. Docked seed 10's right external is over 8% in the flounder's run although the flounder never draws there.
- The bait-ball prototype figures above do not hold in the real sim. Mean distance from the school's centre near the shark (docked, row3, wide-right, seeds 1-8): no reaction 17.3 mm; cohesion x4 with `APART` x0.5 6.4 (a clump), x0.75 9.5 (chosen), x1 12.7; cohesion x2 with x0.75 11.4 (looks like an ordinary school). All are back at about 17.5 mm a minute later.
- The closed chest lid is painted into the backdrop. An overlay that raises it must also cover the old lid's cells, and flat `light.water` shows there as a patch by day, because ridges lie behind the chest: `Canvas::copy_cell` from beside it does not.
- `render-png --visitor` runs the sim to at least `--secs` (default 30) before it places the visit. A frame found in a test with `Sim::with_forced_visit(.., 0, ..)` needs `--secs 0` to come out the same.
- Clearing `scene.visits` after `Sim::new(.., step)` does not give a tank without visitors: a shark earlier in the segment has already moved the fish. Build the sim at the segment's first step, edit the visits, then `advance_to`.
- Sources restored with `cp -p` after a trial edit need a `touch`: cargo compares modification times and can go on running the binary of the edited code.
- Start-up with a shark in the segment (release): 0.24 s docked, 0.17 s row3.
- The quiet tank's worst windows are where 30-45 fish are on docked's right external at once, and a fixed list of start steps misses them: 8.52% by the list, 9.51% over every window (seed 16). Since fish and bubbles are drawn at 15 Hz the worst of seeds 1-40 is 7.63%; this replaces the 8.52% above. A seed's gate row need not be its worst window (seed 23: 7.19% at step 11432, its row at 3000 reads 7.07%).
- Tried for the same excess and not enough: only slow species at 15 Hz with kelp at 5 Hz (8.02%), a slower `KELP_PACE` on top (7.82-7.93%). Fish at 15 Hz alone leaves 0.04 points; bubbles too leave 0.37.
- The `Mode::Off` pins of `mode_off_is_the_old_tank` are not the hashes of `tests/snapshots/pixel.txt` (that one is drawn with residents). Re-pin from the test's failure message, one run per case: it stops at the first that differs.
