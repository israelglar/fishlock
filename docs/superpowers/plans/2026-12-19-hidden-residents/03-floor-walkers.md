# Phase 03 — Floor walkers: flounder, hermit crab, octopus

Spec sections: 2.1 (flounder), 2.2 (octopus), 2.6 (hermit crab), 3 (rendering), 5 (cost), 7 (testing).

**Goal:** draw the three residents that phase 01 already places and times. The first plan, with all its code and measurements, is
`git show 62da569:docs/superpowers/plans/2026-12-19-hidden-residents/03-floor-walkers.md`. Its tasks 1-5 were built before the build moved to
Maestro's engine. This file replaces it.

## Decisions taken in this phase (also in `00-index.md`, "Phase 03 deviations")

- **Dedup in the callers, not in `slots`.** `place::distinct` is applied to the flounder's and the hermit's slots.
  `FloorPlan::slots` also feeds pieces, reef and bottom animals: changing it would change the old tank and break
  `mode_off_is_the_old_tank`. The hermit is included because it has the same fault and also becomes visible now.
- **Glide:** 90 mm/s on average, at least 2 s, eased, 18 mm high at its middle (spec: 3 s flat). The second puff bursts on
  landing and lasts 1.2 s more. The longest takes about 7 s in all, inside the 30 s kept free at the segment's end.
- **The shell swap cannot be drawn as planned:** phase 01 parks the hermit on the very point where the spare lies. So
  the spare starts `SPARE_SIDE` (11.8 mm) beyond `spare_x`, away from the walking zone. The hermit stops at
  `spare_x`, leaves its shell there, crosses naked to the spare (2 s), then walks back past the old one. From then on
  the old shell lies at `spare_x`, as the spec says. `SPARE_INSET` grows from 8 to 17.5 mm so the whole
  shell stays in the claimed range; the zone's other end keeps 8 mm (`END_INSET`), which leaves 28.5 mm to walk in.
- **Coat:** its own colour while against the den's piece, not just for 1.5 s (reddish brown suits the hull and the chest;
  sand colour there would stand out), sand from where the piece leaves the sand (`Crawl::sand_x`), rock from 10 mm before
  the flank. For the chest that is the footprint's edge; for the wreck 40 mm from its centre at the bow (`BOW.0`) and
  110 mm at the stern (`STERN`), because the footprint reaches 140 mm. Each change is 3 steps of 20 (2 s).
- **Out of the den:** it pours out arms first over the first 1.5 s, from under the lid or the hole's rim, and goes back the same way. The spec had no
  entrance, so the whole animal popped into view.
- **Eyes are 2 x 2** (rim round a low pupil) for the flounder, the crack and the hole. Tried on renders: 2 x 1 on the sand
  reads as notches in the skyline, and "1 cell, pale with a dark pupil" cannot be drawn.
- **Chest peek:** the lid is raised two rows (`PEEK_OPEN`), not one, to make room for those eyes.
- **During 11:11** the chest peek is not drawn; the wreck peek and the crawl are (the calendar draws no detail on the hole).
- **Kept as planned:** a crawl may pass in front of the hermit, a buried flounder or the crab (it is drawn last); claiming
  its floor would change which residents scenes hold. The crawl also keeps starting at 25 s; see "For the controller".

## Open: the cost gate needs Israel

The resident cost gate (`tests/cost.rs`) does not cover these three kinds yet. The three add at most 0.10 points, but seed 10 (the first
seeds with a flounder) is at 8.08% and 8.27% on screen 1, where the flounder is not: the old tank alone passes the 8% limit in some
scenes the gate never ran. Changing the gate's rule or the old tank is his choice. Nothing is installed until he answers. This is an
open point for the handover, not a finding to fix here.

### Task 1: Each place counts once
```task
model: sonnet
review: no
needs: none
files: src/
check: cargo test --lib residents
done: yes
```
Built; see the first plan.

### Task 2: What each walker is doing at a step
```task
model: sonnet
review: no
needs: none
files: src/
check: cargo test --lib residents
done: yes
```
Built; see the first plan.

### Task 3: The flounder
```task
model: opus
review: no
needs: none
files: src/
check: cargo test --lib residents
done: yes
```
Built; see the first plan.

### Task 4: The hermit crab
```task
model: opus
review: no
needs: none
files: src/
check: cargo test --lib residents
done: yes
```
Built; see the first plan.

### Task 5: The octopus
```task
model: opus
review: no
needs: none
files: src/
check: cargo test --lib residents
done: yes
```
Built; see the first plan.

