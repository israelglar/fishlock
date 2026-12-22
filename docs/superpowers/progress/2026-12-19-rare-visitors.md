# 2026-12-19-rare-visitors — progress

| phase | file | status | commit | notes |
|---|---|---|---|---|
| 00 | 00-spec.md | done | 54d6fff | orchestrator opus |
| 01 | 01-scheme-manta-swordfish-bottle.md | done | d5390eb |  |
| 02 | 02-boat-dolphins.md | done | 77f284c |  |
| 04 | 04-resident-cost-gate.md | done | 62c6feb |  |
| 03 | 03-shark-diver.md | done | 7607dd2 |  |
| 05 | 05-quiet-tank-cost.md | done | b73bdf3 |  |

## Handover (newest first)

### Phase 05 → Israel

- What exists now: fish and vent bubbles are drawn at 15 Hz, each on its own even or odd steps; the sim is unchanged and
  `state-hash` did not move. The worst ten seconds of docked seeds 1-40 without a visitor fell from 9.51% to 7.63% (limit 8%).
- The cost gate has eight more cases, the worst windows found (`WORST_QUIET`), and is faster: it re-times only a case
  whose draw time is over. `record_quiet_tank_sweep` (ignored) redoes the search over all 40 seeds.
- Deviations: none in what is drawn. Snapshots and the `Mode::Off` pins were re-blessed on purpose.
- Open points: the motion was judged on still strips only, not live, so whether 15 Hz looks smooth enough is for Israel
  to see on the lock screen. In the before/after pictures only the right external was opened; on the other two screens the
  changed patches were counted. Seeds past 40 and layouts other than docked were not swept.
- Where to look: any lock after the install, or two renders one step apart, `fishlock render-png --fixture docked
  --seed 16 --hour 23 --secs 708.14` and `--secs 708.17` (`screen1.png`). Before/after strips are in
  `~/.cache/fishlock-renders/quiet-05/`.

### Phase 03 → phase 05

- What exists now: the shark and the tiny diver can take a whale's or turtle's slot, so all nine kinds are in. Near the shark
  schools bunch into a bait ball (`steer.rs`) and the pufferfish has three sizes (`fish.rs`). The diver opens the chest, and
  11:11, the resident lid and the octopus give way to him. `--visitor` takes both names, `fishlock residents` lists them, and
  whole-frame, cost, start-up and cross-process tests cover them.
- Deviations: `APART` shrinks by a quarter at full fear, not by half: the plan's number gave a clump. The ball's test now has a
  lower bound too. The diver's lid is `elevens::chest_lid_wide`: only the crack over the chest's body is lit, and the scenery
  next to the lid is mirrored over the closed lid's end. His suit's edges are light by day too, and his sleeve is lighter at night.
  He is on screen for about 38 s, plus 2 s of bubbles.
- The cost tests settle a scene's visits before the sim advances, so a few seed 2 numbers of the quiet and resident gates moved:
  they are now those of a tank without visitors. Seeds and limits are the same.
- Open points: the mirrored cells beside the raised lid can repeat a bit of a far fish that passes right there (not seen in
  a render). The release cost and start-up gates were not run again after the closing fixes; the engine's full gate does that.
- Where to look, all on `--fixture docked`: `--seed 3 --visitor shark --progress 0.35` (ball and round puffer),
  `--seed 3 --visitor diver --progress 0.47` (lid open, `screen2.png`), each with `--hour 12` and `--hour 23`. Scheduled:
  shark seeds 85 (70.8 s, right to left) and 76 (415.1 s), diver seeds 24 (59.8 s) and 60 (378.0 s, right to left).
  Renders are in `~/.cache/fishlock-renders/visitors-03/` (the closing ones in `close/a2`).

### Phase 04 → phase 03

- What exists now: the resident cost gate (`drawn_residents_stay_inside_the_cost_gates`, `tests/cost.rs`) covers all ten
  residents. The mean limits (8% / 14%) and a new one, at most 0.5 points added by the resident (`ADDED_MAX`), hold only on
  screens where it draws; full-frame and draw time hold everywhere. A case that draws on no screen fails.
- Only tests changed: nothing Israel can see on screen differs, and no limit, pinned hash or snapshot moved.
- Deviations: none from the phase file.
- Open points: the quiet tank's own excess is still there (phase 05). The whole `cost` binary took 125 s at a load of
  about 4.8, a little over the plan's 2 minutes. `record_resident_cost` was compiled, not run.
- Where to look: `cargo test --release --test cost -- drawn_residents --nocapture` prints the table; `*` marks the screen
  a resident draws on, `added` is in points of the screen.

### Phase 02 → phase 03

- What exists now: a boat (hull, propeller, foam, shade that puts out the light shafts, sometimes an anchor on a chain with a
  sand puff) and a pod of three dolphins (three dives with loops, bubble trails, splashes) can take a whale's or turtle's slot.
  `sim/visitors/` has `boat_at` and `dolphin_at`; `render/pixel/visitors/` has `boat`, `shade` and `dolphins`. `--visitor`
  takes both names, `fishlock residents` lists them, cost, incremental and cross-process tests cover them.
- Deviations: the shade uses two row curves (shaft mix and a darkening of at most 10%), not one level. The dolphin's centre
  snaps to whole cells and a bubble is hidden for its first 8 steps. The passing-boat cost run skips the laptop (no hull there).
  `flounder::puff` and the swordfish's `edge` are now shared with the boat.
- Open points: nothing is installed. The lying anchor is often largely hidden by plants and tufts (seeds 16 and 27 on docked):
  the chain is what reads. No unobstructed one was found on an external. At 23:00 the shade is faint and the dolphins' fins are too.
  Right to left was not judged by eye for the shade, and only at noon for the dolphins.
- Where to look: `fishlock render-png --fixture docked --seed 11 --visitor boat` (anchor down) or `--progress 0.08` (hull and
  shade on the left screen), the same with `--visitor dolphins --progress 0.1`. Scheduled, docked: boat seeds 16 (67 s) and
  27 (33 s, right to left), dolphins seeds 0 (40 s) and 15 (38 s, right to left). Builders' renders are in
  `~/.cache/fishlock-renders/visitors-02/`.

### Phase 01 → phase 02

- What exists now: manta ray, swordfish and message in a bottle can take a whale's or turtle's slot. `sim/visitors/` holds
  the roll, `Detail`, fit, schedule and `bottle_at`; `render/pixel/visitors/` has a file per new kind and the three hooks
  into `compose`. `--visitor` takes all five names, `fishlock residents` lists visits, cost and incremental tests cover them.
- Deviations: `RARE_LANE` is `0xF15B_0020`, not the spec's `0015` (no pinned hash or snapshot changed). The bottle has a
  red ribbon the spec does not mention, and an `Extent` of (15, 16, 2) round its lowest point. Its free floor also
  excludes vents, so it is rarer than the spec's figures: a column exists in 189 of 200 docked scenes, 64 on mobile.
- Open points: nothing is installed. Not judged by eye: swordfish right to left, bottle sinking on the laptop, manta
  right to left at night. On many docked seeds tufts hide much of the lying bottle (the spec allows it). At night the
  swordfish's back is close to the water colour; its pale belly carries the shape.
- Where to look: `fishlock render-png --fixture docked --seed 3 --visitor manta --progress 0.4`, the same with
  `swordfish --progress 0.1`, and `--seed 11 --visitor bottle --progress 1`. Builders' renders are in
  `~/.cache/fishlock-renders/visitors-01/`. Scheduled ones: docked seeds 17 (manta, 72 s), 12 (swordfish, 29 s),
  11 (bottle, 38 s).

### Phase 00 (2026-12-22) → phase 01

- What exists now: the spec, `docs/superpowers/specs/2026-12-19-rare-visitors-design.md`, and three phases. No code.
- The idea: today's visitor lane keeps its stream; a second lane sometimes swaps a slot's whale or turtle for a rare kind.
  Ordinary visits stay as they are, and no new sim state is needed.
- `RARE_LANE` must be `0xF15B_0015`: `0014` changes seed 7's first visit, which the pinned old-tank hashes show.
- The bait ball's numbers come from a throwaway prototype (FACTS); looks and costs of the visitors are not measured yet.
- Phase 01 also moves `src/sim/visitors.rs` into a folder and adds `&Scene` to `schedule` and `forced`; the callers are
  `sim/scene.rs`, `sim/mod.rs`, `tests/cost.rs` and the tests in `render/pixel/mod.rs`.
