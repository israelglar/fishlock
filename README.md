# fishlock

An animated lock screen: one pixel-art aquarium that runs across all your monitors.
It is a Rust saver for `xsecurelock`. A new scene is generated for every lock and every 30 minutes.
The light follows the local clock (night, sunrise, day, sunset).

## Gallery

Same tank, different setups. The dark areas are space outside the screens; each image is the
`render-png` overview of a fixture (seed 7, 30 s in).

**Laptop below an external monitor** (`docked`), noon:

![Docked, day](docs/images/docked-day.png)

The same setup at 21:00. Jellyfish glow, the light turns blue:

![Docked, night](docs/images/docked-night.png)

**Three monitors in a row** (`row3`): one continuous picture across all of them (the right two screens join seamlessly):

![Three monitors in a row](docs/images/three-in-a-row.png)

**Laptop only** (`mobile`):

![Laptop only](docs/images/laptop-only.png)

An occasional visitor swims through (`--visitor whale`; the others are under [Visitors](#visitors)):

![Whale visit](docs/images/whale-visit.png)

Regenerate any of them with e.g. `fishlock render-png --fixture row3 --seed 7 --secs 30 --hour 12 --out DIR`.

## Visitors

Something passes through every 4-8 minutes, the first 20-90 s into a scene. Usually it is a whale or a turtle; a slot
sometimes holds a rarer one instead, at most once per scene, and only if the tank can hold it:

- Manta ray (9% of slots): a slow glide with beating wings.
- Dolphin pod (9%): three dolphins dive from the surface, loop and go back up, three times, trailing bubbles.
- Boat (9%): its hull crosses overhead and the light shafts go out under it. Some drop an anchor on a chain, stay 40-70 s
  and pull it up again.
- Shark (4%): crosses far behind the rocks. Schools near it bunch into a tight ball and the pufferfish puffs up; both calm
  down once it has gone.
- Message in a bottle (4%): sinks from the surface and lies on the sand until the scene changes.
- Swordfish (1%): crosses the whole tank in under a second and leaves a line of bubbles that fades.
- Tiny diver (1%): swims down to the treasure chest, holds its lid open for a few seconds and swims off. Needs a chest.

`fishlock residents` lists a scene's visits with their times. To force one: `fishlock render-png --fixture docked --seed 11
--visitor bottle --progress 1` (any of `whale`, `turtle`, `manta`, `swordfish`, `bottle`, `boat`, `dolphins`, `shark`,
`diver`).
The boat and the dolphins need a screen that shows the surface.

Design: `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`.

## How it fits together

```
i3 $mod+Escape / xss-lock
  -> ~/.local/bin/fishlock-lock      (copy of scripts/fishlock-lock; sets epoch, seed, blank timeout)
    -> xsecurelock
      -> one `fishlock` saver per monitor (saver_multiplex, passes `-root`)
```

`fishlock-lock` exports `FISHLOCK_EPOCH` and `FISHLOCK_SEED`. Every saver inherits both, so all
monitors compute the same tank and show one continuous picture. The sim is deterministic: same
epoch, seed and layout give the same state on every screen.

Other variables: `FISHLOCK_HOUR` (force the light, 0-24), `FISHLOCK_NOW` (local time at the lock's step 0,
`YYYY-MM-DDTHH:MM`; the light follows it unless `FISHLOCK_HOUR` is set), `FISHLOCK_CONFIG` (layout file path),
`FISHLOCK_DATES` (path of the dates file, like `FISHLOCK_CONFIG`; default `~/.config/fishlock/dates.toml`),
`FISHLOCK_BLANK_TIMEOUT` and `FISHLOCK_BIN` (lock script only).

## Calendar events

The tank follows the date. So far (phases 01-04):

- Dec 1-24: one bauble a day on the tallest kelp of the biggest screen (all 24 from the 24th, kept to the 26th). They glow at night.
- Dec 24-26: a star tops the kelp, and the crab wears a Santa hat.
- Jan 1: a firework every 3-6 minutes from a random vent (a rocket rises, bursts into sparks that spread, sink and fade). From 00:00 to 00:05 every vent fires about every 1.5 s.

- Within a day of a full moon: the night light turns silver, with stronger shafts and slightly brighter water.
- The 3rd-5th evenings after a full moon, 20:00-24:00: each half hour has a 50% chance of a 3-minute coral spawning, pink
  and white eggs rising from the corals.
- Every day at 11:11 and 23:11, for one minute: the temple doorway glows, one wreck porthole lights up, the chest lid opens
  a crack with a gold glint, and the arch moss sparkles (pieces that are in the scene; clearest at night).

- On a local date listed in the dates file (a birthday): a few times a day, at a random time in some half hours, the
  tetras or the silvers (whichever the tank has more of, at least 12) rush from up to about half a metre away to a heart
  of fish, 105 mm wide, on one screen, hold it for 5 s with slow tails and a slight bob, and scatter. The whole thing lasts
  11 s. No name is ever drawn or logged. Setups too small to hold 12 fish of one kind in reach (one laptop) never show one.

The dates file (`~/.config/fishlock/dates.toml`, or `$FISHLOCK_DATES`) is private and not in git:

```toml
[[birthday]]
date = "03-14"        # MM-DD, required
name = "..."          # optional, for your own reference; never drawn, never logged
```

A missing file is silent; a bad entry gets one warning line and is skipped. Feb 29 falls on Feb 28 in other years.

Design: `docs/superpowers/specs/2026-12-19-calendar-events-design.md`.

To see it: `fishlock render-png --now 2026-12-24T22:00`, the fireworks with `fishlock render-png --now 2027-01-01T00:02 --secs 2.5`,
moonlight with `--now 2026-11-24T23:00`, spawning with `--fixture docked --seed 1 --now 2026-11-27T21:00 --secs 530`, 11:11 with
`--now 2026-06-15T23:11 --secs 20`. `--now` renders take the given time as UTC for the moon (the saver uses the real
offset), so moon dates can be a few hours off in renders.
The heart: `fishlock render-png --fixture docked --seed 1 --now 2026-03-14T12:00 --dates FILE --secs S`, where FILE holds the
block above with `date = "03-14"`. Find S with the schedule (the heart lasts 11 s, and not every segment has one).

## Hidden residents

Small creatures and details that are easy to miss. Every scene picks two or three of ten kinds from the ones it can
hold (flounder, octopus, starfish, seahorses, chest lid, hermit crab, cleaner station, baby fish, ghost light, bubble
ring). The pick depends only on the tank and the scene seed, never on the date. Most act only in short windows, so you
catch them now and then. All ten draw:

- Flounder: buried in the sand to its two eyes; a few times per half hour it lifts off in a puff of sand, glides low to
  another spot and settles.
- Octopus: lives in the wreck's hole or under the chest's lid, where its eyes peek out for 40-90 s. In some scenes it
  crawls once to a rock and back: red against its den, sand-coloured on open sand, rock-coloured at the rock.
- Hermit crab: walks a short stretch of sand; in some scenes it swaps once into the spare shell lying there.
- Starfish: crosses the crown of one boulder over the 30 minutes, a little at a time.
- Seahorses: a pair with their tails round a kelp stem, almost still, one turning now and then.
- Ghost light: at night (21-04) a pale green glow in one wreck porthole for 15-30 s, with one flicker. Not during 11:11.
- Chest lid: every 5-12 minutes the lid lifts a dark crack for under 2 s and burps one big bubble. Not during 11:11
  (the 11:11 lid uses the same overlay, `elevens::chest_lid`).
- Bubble ring: every 3-8 minutes a vent blows a flat ring that rises, widens and sways, and pops under the surface or
  at the top of its screen.
- Cleaner station: three small blue-and-white wrasse live over a boulder. Two or three times per half hour a big fish
  stops dead there for 12 s while they pick at it.
- Baby fish: one or two small ones trailing a parent of their species, there all the time.

`fishlock residents --fixture docked --seed 1` prints what a scene picked and when each one acts. For the cleaner,
`visits (waits from)` is when a visit starts waiting for its host (up to 120 s) and `cleaner stops` is when the host
really holds. Force kinds with
`--resident lid --resident ring` (any kind name) on `render-png` and `state-hash`; `--no-residents` gives the
tank of before the residents. Examples: `fishlock render-png --fixture docked --seed 1 --secs 370 --hour 23 --resident ghost`; the lid open with its
bubble just out, `--secs 384.6 --resident lid --resident ring`; a ring, `--secs 495.5` with the same flags.
The floor walkers: `fishlock render-png --fixture docked --seed 10 --resident flounder --resident octopus --resident hermit --secs S`,
with S 576.5 for the glide (it starts at 575.3), 722.7 for the shell swap (from 720.7), 190 for the peek from the chest
(from 187.9). A cleaner visit with a baby in the same tank:
`fishlock render-png --fixture docked --seed 1 --resident cleaner --resident baby --secs 518` (the hold is 513.4-525.4).
The crawl out of the wreck: `--fixture docked --seed 14 --resident octopus --secs S`, from 25: 30 on the hull,
40 on the sand, 60 at the rock.

Design: `docs/superpowers/specs/2026-12-19-hidden-residents-design.md`.

## Setups and layouts

By default fishlock places the screens by itself:

- The screen with the largest physical area goes first, at the origin.
- Neighbours are placed by how they touch in X. Side by side: the bottoms of the visible areas align.
  Above or below: the child sits at the same fraction of the parent's width as in X.
- Every screen has an 8 mm bezel on each side. Sizes come from EDID, else pixels at a shared scale.

Optional profiles in `~/.config/fishlock/layout.toml` fine-tune a setup (real bezels, a gap, a lower laptop):

```toml
[[layout]]
name = "desk-docked"

[[layout.screen]]
match = { edid = "XYZ-2700-00000001", x_order = 0 }
origin_mm = [0.0, 0.0]
size_mm = [597.0, 336.0]
bezel_mm = [7.0, 7.0, 7.0, 18.0]     # left, right, top, bottom

[[layout.screen]]
match = { edid = "ABC-1615-00000000", x_order = 0 }
origin_mm = [432.0, 422.0]           # visible top-left; this moves a screen vertically
size_mm = [344.0, 215.0]
bezel_mm = [6.0, 6.0, 8.0, 20.0]
```

A profile is used only if its screens match the connected monitors one to one (EDID plus `x_order`)
and its arrangement shares a relation (left, right, above, below) with the one in X. The first
profile that passes wins; otherwise automatic placement is used. That is normal, not an error.
Old top-level `[[screen]]` entries still work (a profile named `default`).

`fishlock monitors` prints each monitor with its EDID key, which source was used (`automatic` or the
profile name), why each profile was rejected, and a ready-to-paste `[[layout]]` block with the
resolved values. The block is commented out when no profile could ever match (a monitor without
EDID, or a mirrored screen).

## Commands

| Command | Does | Safe while you work? |
|---|---|---|
| `fishlock monitors` | Monitors, EDID keys, layout source, profile draft | yes |
| `fishlock render-png [--fixture NAME] [--seed N] [--secs S] [--hour H] [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--visitor whale\|turtle\|manta\|swordfish\|bottle\|boat\|dolphins\|shark\|diver [--progress P]] [--resident NAME]... [--no-residents] [--out DIR]` | Offscreen PNGs: `overview.png` and `screenN.png` | yes |
| `fishlock render-png --sheet [--out DIR]` | Every fish species, frame and facing as `sheet.png`, with two more rows for the puffed-up pufferfish | yes |
| `fishlock state-hash --fixture NAME --seed N --step S [--now YYYY-MM-DDTHH:MM [--dates PATH]] [--resident NAME]... [--no-residents]` | Hash of the sim state (determinism, fast-forward time) | yes |
| `fishlock residents [--fixture NAME] [--seed N] [--resident NAME]...` | The residents a scene picked, where they are and their windows; the scene's visits | yes |
| `fishlock smoke [--secs N]` | Savers on invisible windows; prints CPU and memory; fails on a dead or frozen saver | yes |
| `fishlock preview [--secs N]` | Fullscreen windows on every monitor | **no, takes over the displays** |
| `fishlock calibrate [--secs N]` | Alignment grid on every monitor | **no, takes over the displays** |

Fixtures: `docked`, `mobile`, `tiny`, `wide-right`, `wide-left`, `row3`, `wide-only`.
There is no Xvfb here: use `smoke` for anything that needs an X server.

## Install and rollback

```
scripts/install.sh
```

It runs `cargo test`, `cargo build --release`, `cargo test --release` and `smoke --secs 10`; a failure
installs nothing. Then it copies the binary to `~/.cargo/bin/fishlock` through
a temp name and a rename, so it is safe while a saver runs. It keeps `fishlock.prev` (the binary before
the last different install) and `fishlock.v1` (the pre-project binary, never overwritten). Same binary
twice: it does nothing. Try it safely with `FISHLOCK_BIN_DIR=/some/scratch/dir scripts/install.sh`.

Rollback (atomic):

```
cp -p ~/.cargo/bin/fishlock.prev ~/.cargo/bin/.fishlock.new && mv -f ~/.cargo/bin/.fishlock.new ~/.cargo/bin/fishlock
```

`install.sh` does **not** install `scripts/fishlock-lock`. That wrapper lives at
`~/.local/bin/fishlock-lock` and is changed by hand.

## Tests

- `cargo test`: unit and integration tests.
- `cargo test --release`: also runs the timing tests, which are ignored in debug: fast-forward of a full
  segment with 67 fish under 0.5 s (`budget`), backdrop build under 100 ms per screen (`backdrop_budget`),
  and the damage gates (`cost`).
- Cost numbers: `cargo test --release --test cost -- --nocapture`. Gates: changed area at most 8% on
  externals and 14% on the laptop (docked, no visitor), on seeds 1-6 and on the eight worst ten-second windows
  of seeds 1-40 (right external, no residents). Each of the ten residents is also forced into its scene: on a
  screen where it draws it must stay inside those limits and add at most 0.5 points to the mean.
- Every window of docked seeds 1-40 (right external, 23:00, about 5 minutes on half the cores; run it after a change to
  what the quiet tank draws): `cargo test --release --test cost -- --ignored record_quiet_tank_sweep --nocapture`
- Snapshots (`tests/snapshots/pixel.txt`): after a change you meant to make, look at
  `render-png --fixture docked --seed 7 --secs 30 --hour 12`, then re-bless with
  `UPDATE_SNAPSHOTS=1 cargo test --test snapshot`.

## Known landmines

- picom drops the area under the password box. The saver must redraw fully after every Expose/MapNotify (it does: `invalidate()`).
- xsecurelock restarts savers on wake and on monitor changes. Start-up time is a black screen:
  one segment of fast-forward is about 0.2-0.34 s docked (limit 0.5 s), backdrop build 7-15 ms per screen (limit 100 ms).
- The damage budget is tight: the worst ten seconds of docked seeds 1-40 change 7.63% of an external, of 8% allowed. Fish cost
  most, then giant kelp. Fixed start steps miss the worst windows.
  A whale visit (9.2% mean on externals) and a passing boat (up to 11.2%) exceed the limit, so gates run without visitors.
- The sim moves at 30 Hz, but fish and vent bubbles are drawn at 15 Hz, half on even steps and half on odd ones (`lag` in
  `render/pixel/mod.rs`). The renderer works out last step's place from the velocity; it remembers nothing.
- RNG lanes must be unique, or two features get tied together. A test scans `src` for duplicates.
- Determinism code (`world`, `layout`, `terrain`, `sim/**`): no `HashMap`, threads, clock reads or `rand`; only `crate::rng::Rng`.
  A new `State` field needs a line in `State::hash` and in its test.
- Docked screens hide water between them: about 124 mm between an external and the laptop below it.
  Anything that must stay in sight must not range over the whole hull.
- EDID sizes can be wrong or unrotated; `layout::sane_size` swaps or discards them. Identical EDIDs need `x_order`.
- `pgrep -f fishlock` also matches xss-lock and the locker wrapper. Never `pkill` by that name.
- The `render-png` overview is downscaled: zoom into `screenN.png` before calling something a bug.
- A clock that jumps back past the moment of the lock leaves the tank still until it catches up (the step stops at 0).
  Back by up to 1 s the saver just waits; back by more it replays the segment.
- Timings drift between runs (0.22 s and 0.33 s, same replay). Compare with `fishlock.prev` before blaming a change.
- DisplayLink CPU is not measured yet. `smoke` uses invisible windows, so it leaves out DisplayLink and the compositor.
  See `docs/manual-checklist.md`.
- The UTC offset is measured once per lock, so a DST change during a lock shifts events by an hour until the next lock.
- `render-png` and `state-hash` ignore the user's `dates.toml` unless `--dates` is given; a missing heart in a render is not a bug.
- The heart needs 12 tetras or 12 silvers in reach: small setups (one laptop) never show one.
- `render-png --visitor` refuses `--now` (a forced visit is drawn without the calendar).
- A forced visit always goes left to right. To see the other way, render a scheduled one (`fishlock residents` gives the
  time): `--fixture docked --seed 17 --secs 95` is a manta going right to left, `--seed 27 --secs 75` a boat at anchor.
- A swordfish is in the tank only up to `--progress 0.375`; after that there is just its line, so use about 0.1 (the default 0.5 has no fish).
- A forced boat has its anchor down at the default `--progress 0.5`; to see the hull moving on docked's left screen use 0.08.
  A forced pod is in its first dive at about 0.1.
- On docked the laptop never shows the boat's hull or the dolphins, only the anchor and its chain.
- On docked the laptop never shows the shark, and the diver works only there: he comes down the right external and is behind
  the bezels for about 3 s. His lid is open at `--progress 0.47`.
- `render-png --visitor` first runs the sim to `--secs` (default 30), then places the visit: the same `--progress` with another
  `--secs` has the fish elsewhere.
- `--visitor bottle` needs 30 mm of free floor away from vents: docked seed 3 has none and is refused (seed 11 works).
- A render shows a resident only if the scene can hold it: `fishlock residents` says which ones it picked; a forced kind it cannot hold is named on stderr.
- `--no-residents` is the tank of before the residents (tests pin its hashes). Every other render now has 2-3 residents, so old renders of the same seed differ.
- The ghost light needs `--hour` at night (21-04) and is suppressed during 11:11.

## Documents

- Design: `docs/superpowers/specs/2026-11-06-fishlock-design.md`, extended by `docs/superpowers/specs/2026-12-17-rich-tank-design.md`
- Plan: `docs/superpowers/plans/2026-12-17-rich-tank/00-index.md` (and `2026-11-06-fishlock-phase1.md`)
- Progress and facts: `docs/superpowers/progress/2026-12-17-rich-tank.md`, `docs/superpowers/progress/FACTS.md`
- Visual reference (open in a browser): `docs/superpowers/mockups/2026-12-17-rich-tank.html`
- Manual lock checks: `docs/manual-checklist.md`
