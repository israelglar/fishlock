# fishlock — rare visitors (surprises, batch 3)

Date: 2026-12-22
Status: visitors and rarity chosen by the user in chat (2026-12-19); details below are defaults chosen by the
orchestrator (phase 00); the review comes after phase 00
Extends `2026-11-06-fishlock-design.md`, `2026-12-17-rich-tank-design.md`, `2026-12-19-calendar-events-design.md` and
`2026-12-19-hidden-residents-design.md`. Anything not changed here still holds.

## Goal

More things that pass through the tank now and then, like the whale and the turtle the user was delighted to catch.
Seven new visitors: manta ray, dolphin pod, shark, swordfish, boat shadow, message in a bottle, tiny diver.

Batch 3 of 3 (batch 1: calendar events; batch 2: hidden residents).

## Decisions

"User" rows were decided by the user on 2026-12-19. Every other row is a **default chosen by the orchestrator** in phase
00, without asking, and can be changed later.

| Topic | Decision | By |
|---|---|---|
| Visitors | The seven above, doing what `00-index.md` promises | user |
| Slots | Shared with whale and turtle: first visit 20–90 s into a segment, then one every 4–8 min | user |
| Rarity | Tiered: whale and turtle common; manta, dolphins, boat medium; shark, bottle medium-rare; diver, swordfish about 1 lock in 20 | user |
| Unfit tank | A visitor the tank cannot hold is not drawn for that slot | user |
| What fills that slot | The whale or turtle the slot would have had anyway | default chosen by the orchestrator |
| "1 lock in 20" | Per scene (30 min), each of the two on its own | default chosen by the orchestrator |
| How a rare one gets a slot | A second RNG lane, one roll per slot, replaces the slot's common visit. The existing lane keeps its stream, so every other visit stays exactly as today | default chosen by the orchestrator |
| Repeats | A rare kind comes at most once per scene; a second roll of it leaves the common visit | default chosen by the orchestrator |
| Sim state | None new. Every visitor is a pure function of the schedule and the step. The shark only changes the force on schooling fish | default chosen by the orchestrator |
| Bait ball | One ball per school, not one for the whole tank | default chosen by the orchestrator |
| Residents | Never read the visits, so the pick stays as it is. A walker may pass in front of the bottle or the anchor | default chosen by the orchestrator |
| The chest | While the diver has the lid open, 11:11 and the residents do not draw theirs | default chosen by the orchestrator |
| Finding a visit | `fishlock residents` also lists the scene's visits with their times; no new command | default chosen by the orchestrator |
| Delivery | 3 phases (§8); a kind enters the roll in the phase that draws it, never before | default chosen by the orchestrator |
| Sizes, colours, timings | As in each section; tuned on renders, changes recorded in the phase's deviations | default chosen by the orchestrator |

## 1. The schedule (`src/sim/visitors/`)

`src/sim/visitors.rs` becomes a folder: `mod.rs` (types, schedule, `forced`, straight crossings), `place.rs` (where the
bottle, anchor, dives and diver's path fit), `acts.rs` (what a visitor is doing at a step). All pure, sim types only.

### Rarity

`schedule` keeps `VISITOR_LANE` and its draws (kind, direction, y, gap) untouched. Beside it, one roll per slot is drawn
from `RARE_LANE`, always, whether or not it is used:

| Roll | Kind | Weight | Scenes that have one | First visit is one |
|---|---|---|---|---|
| 0.00–0.09 | Manta | 9% | 38% | 10% |
| 0.09–0.18 | Dolphins | 9% | 38% | 9% |
| 0.18–0.27 | Boat | 9% | 39% | 9% |
| 0.27–0.31 | Shark | 4% | 20% | 5% |
| 0.31–0.35 | Bottle | 4% | 19% | 4% |
| 0.35–0.36 | Diver | 1% | 4.4% | 1.2% |
| 0.36–0.37 | Swordfish | 1% | 4.2% | 0.8% |
| 0.37–1.00 | the slot's whale or turtle | 63% | | 63% |

The two right columns were measured over 3,000 docked scenes (5.18 slots each on average), before the unfit-tank and
repeat rules. The cuts are fixed from phase 01 on: a kind not built yet, unfit or already used in the scene leaves the
common visit, so adding a kind changes only the slots that roll it.

```rust
const RARE_LANE: u64 = 0xF15B_0015;
/// Details of a rare visit: `Rng::new(mix(mix(scene_seed, DETAIL_LANE), slot))`, so slots never shift each other.
const DETAIL_LANE: u64 = 0xF15B_0016;
```

`0xF15B_0014` is skipped on purpose: with it, seed 7's first turtle (step 836) becomes a manta, and
`mode_off_is_the_old_tank` pins that seed's pixels at step 900. With `0015` seed 7's first five slots stay common, so
that test and `pixel.txt` should not change in any phase. If they do, look for the bug before blessing.

### Types

```rust
/// New kinds go after the old two (`kind as u64` is hashed). `ALL`, `name()` and `parse()` like `ResidentKind`.
pub enum VisitorKind { Whale, Turtle, Manta, Swordfish, Bottle, Boat, Dolphins, Shark, Diver }

pub struct Visit { /* today's fields */ pub detail: Detail }

pub enum Detail {
    None,                                             // whale, turtle, manta, shark, swordfish
    Bottle { x: f64 },
    Boat { anchor: Option<Anchor> },                  // Anchor { x: f64, stay: u64 /* steps on the floor */ }
    Dolphins { dives: [Dive; 3] },                    // Dive { start_step: u64, cx: f64 }
    Diver { piece: usize, enter: V2, hover: V2, leave: V2 },
}

pub fn schedule(world: &World, terrain: &Terrain, scene: &Scene, scene_seed: u64) -> Vec<Visit>;
impl Visit { pub fn steps(&self, terrain: &Terrain) -> u64; }   // how long it lasts; the bottle: to the segment's end
/// None when the tank cannot hold `kind` (never for whale and turtle).
pub fn forced(world, terrain, scene, kind, progress, min_step) -> Option<(Visit, u64)>;
```

- `schedule` still runs right after `build_scene`, before plants, fish and residents; it now reads the scene's pieces,
  clusters, anemones, eels, crab range and vents.
- Every visit ends before the segment does, as today. Only the bottle stays to the end. A rare kind that would take over
  200 s in a very wide tank is unfit, so the next visit never finds one still there (except the bottle).
- **Hash:** `Scene::hash_into` writes a tag and every field of `detail`; `Detail::None` writes nothing, so a scene with
  only common visits keeps today's hash.
- `visitor_at` keeps serving the straight crossings (whale, turtle, manta, shark, swordfish), with the speed per kind.
  The others have their own function in `acts.rs` (§2).

### Fit

"Rule screens", "band" and "highest ground" are `visitors.rs`'s own: the non-deep screens, and the y-range where the
whole body stays inside all of them, under the waterline and above the ground. Rare crossings need a real band; they
never use the whale's fallbacks. A screen **shows the surface** when its `visible.y` is at most 12 mm below
`World::surface`. **Free floor** is `FloorPlan` with the pieces, clusters, anemones, eels and crab range reserved (what
`residents::place::Ctx` builds: share that code), tested with `open_ground` up to the surface.

| Kind | Needs |
|---|---|
| Manta | tank ≥ 320 mm wide, a band |
| Swordfish | tank 320–2500 mm wide, a band |
| Bottle | 30 mm of free floor, variation ≤ 6 mm, not over a vent (±10 mm) |
| Boat | tank ≥ 320 mm wide, a screen that shows the surface |
| Dolphins | a screen that shows the surface, ≥ 320 mm wide, with 150 mm of open water under the surface where they dive |
| Shark | tank ≥ 500 mm wide, a band |
| Diver | a chest, and a clear way down to it |

Measured over 300 scenes per fixture (vents not checked): free floor for the bottle in 94–100% of scenes on `docked`,
`row3`, `under-seam`, `wide-*` and `tiny`, 50% on `mobile`, 27% on `below-one`. A chest in 100% on `docked` and
`under-seam`, 74% on `row3`, `wide-left` and `wide-right`, 31% on `mobile`. Every chest had a clear way down.

## 2. The visitors

Sizes are in mm; an art pixel ("cell") is about 1.5 mm. Extents are (half width, up, down) round the swim line.

### 2.1 Manta ray

- Crosses the whole tank at 26 mm/s, on a line like the turtle's (above the highest ground), bob 10 mm at 0.4 rad/s.
  Extent (75, 42, 42).
- **Look:** seen from slightly above and the side: a dark blue-grey diamond with a pale belly edge, two head fins, a thin
  tail as long as the body. The near and far wing rise and fall in one slow beat (about 3 s), the tips lagging behind the
  roots, so the flap runs out along the wing.

### 2.2 Swordfish

- Crosses the whole tank in **27 steps (0.9 s)**, whatever its width. No bob. Extent (75, 14, 12).
- **Look:** a slim steel-blue body with a silver belly, a long bill, a tall dorsal fin and a sickle tail; one stiff pose.
- Leaves a thin broken line of 1-cell bubbles along its track, which rises a little and fades over 1.5 s: someone who
  blinked sees only that. The visit lasts 27 + 45 steps.

### 2.3 Message in a bottle

- `acts::bottle_at(visit, terrain, step) -> BottleAt { pos, tilt: i8, lying: bool }`.
- Enters at the surface over a column of free floor and sinks at 14 mm/s (23 s on an external, 47 s down to docked's
  laptop), swaying ±5 mm at 0.25 Hz and rocking between three tilts. The sway fades out over the last 20 mm.
- Lies on its side, one cell deep in the sand, until the scene changes. Lying, it changes no pixels.
- **Look:** 16 x 6 cells, green glass with a light edge, a cork, a cream roll of paper showing inside.
- Column: one draw among the free slots. Tufts may stand in front of it.

### 2.4 Boat shadow

- `acts::boat_at(visit, terrain, step) -> BoatAt { x, anchor: Option<V2> }`.
- Crosses the whole tank at the surface at 40 mm/s. Hull 160 mm long, reaching 45 mm under the surface, so about 25
  rows of it show on an external.
- **Look:** the underside of a small boat, nearly black-blue, with a keel, a rudder and a slow propeller at the stern;
  the waterline's foam breaks along it.
- **Shafts:** under the hull the light shafts go out, in a band that leans as they do (0.42 mm sideways per mm down) and
  fades with depth, with the water itself up to 12% darker. Rendering: §3.
- **Anchor**, chance 0.4 (always drawn from the detail lane): only when a column of free floor exists at least 40 mm
  from a bottle already lying, and with the boat wholly in the tank when it stops. The boat eases to a stop over 2 s with
  its bow over that column, the anchor goes down at 60 mm/s on a chain, lands with a puff of sand (the flounder's), stays
  40–70 s, comes back up, and the boat leaves. On `docked` the anchor may come down on the laptop.
- Anchor 11 x 13 cells, iron grey; chain 2 cells wide with alternating links, still while it hangs. No fitting column:
  the boat just passes.

### 2.5 Dolphin pod

- Three dolphins, 68 mm long. `acts::dolphin_at(visit, terrain, step, i) -> Option<DolphinAt { pos, heading }>`.
- **One dive:** in from the surface at 55° down, one full loop of 45 mm radius, and out at 55° up. The path is a line, an
  arc and a line that meet as tangents; the arc's centre is 79 mm under the surface, so the loop's lowest point is 134 mm
  under it with the body. It takes 276 mm of width and about 5 s at 150 mm/s. The three follow the same path 0.6 s apart.
- **A visit is three dives**, 6.5 s apart, moving along in the visit's direction. Their centres lie in the x-ranges where
  a whole dive fits on one screen, laid end to end and split in three, so on `docked` the pod goes from one external to
  the other and never dives behind a bezel.
- **Bubble trails:** each leaves a bubble every 4 steps under water, which rises, wobbles and fades over 2.5 s. A few
  white cells of splash where one breaks the surface.
- **Look:** grey back, pale belly, beak, dorsal fin, flukes beating up and down. The body is drawn by turning each cell
  into body coordinates, the heading snapped to 16 directions so its edges do not shimmer.

### 2.6 Shark

- Crosses the whole tank at 45 mm/s, high in its band like the whale, bob 6 mm at 0.3 rad/s. Extent (95, 34, 26).
- **Look:** dark, in shares of the water colour like the whale, so it stays a shape far off: torpedo body, dorsal fin,
  long pectoral fin, upright sickle tail sweeping slowly, a lighter belly, one eye. Behind rocks and wreck.
- **Fear:** `visitors::shark_at(visits, terrain, step) -> Option<V2>` and
  `visitors::fear(shark: Option<V2>, p: V2) -> f64` = `((260 − distance) / 104).clamp(0, 1)`: full within 156 mm, none
  beyond 260.
- **Bait ball:** `steer::hold_forces` takes the shark's position. In `school`, with `k` the fear at the school's centre,
  cohesion is multiplied by `1 + 3k` and `APART` by `1 − 0.5k`. Nothing else changes: speed limits, homes, walls and the
  `State::rng` draws stay. In a prototype over 32 tanks the fish's mean distance from their school's centre near the
  shark fell from 25 mm (no reaction) to 12 mm, was back to normal after it, and no fish entered rock or stayed hidden
  longer than before. Pulling harder or lifting the speed limits gave 5–8 mm, less than half a fish: a blob, not a ball.
- **Pufferfish:** drawn puffed up by the fear at its own position, in three sizes (normal, half, round with spines); its
  sim length does not change. Babies do not puff.
- Fish in a birthday heart and the cleaner's host are moved by their own run and ignore the shark.

### 2.7 Tiny diver

- `acts::diver_at(visit, terrain, step) -> DiverAt { pos, heading, working: bool, lid: i32, glint: bool }`.
- **Way in:** straight from the surface to a hover point 50 mm above the chest's ground. The entry is `d` mm to one side
  of the chest, `d` the first of 160, 120, 80, 40, 0 whose line keeps 12 mm of water around it and stays 15 mm inside the
  tank; the side is drawn, the other one tried second. He leaves by the same rule on the other side, else the way he came.
- **Act:** swims in at 45 mm/s (about 14 s on `docked`), steadies for 1.5 s, the lid rises to 4 rows over 0.6 s, gold
  glints for 5 s, the lid closes, he swims off.
- **Look:** about 20 x 9 cells swimming, upright at the chest: dark suit, yellow tank, mask with a light glass, two fins
  kicking. Breathes out a small burst of bubbles every 2 s.
- **The lid** is `elevens::chest_lid`. While it is open the diver's wins: `elevens::details` and `halos` skip that chest,
  and so do the resident lid and the octopus's peek (their "11:11 is on" test becomes "someone else has the lid").

## 3. Rendering (`src/render/pixel/visitors/`)

One small file per visitor and a `mod.rs` with the hooks. `whale.rs` and `turtle.rs` stay where they are.

| Where in `compose` | Draw |
|---|---|
| right after the backdrop is copied | the boat's shade |
| with the whale | shark |
| `elevens::details` | the diver's chest lid |
| with the turtle (behind the fish) | manta, swordfish, bottle, boat hull, anchor and chain, dolphins |
| after `residents::after_crab` | diver |
| after `residents::after_bubbles` | dolphins' trails, swordfish's line, diver's breath |
| with `elevens::halos` | the diver's gold glints |

- **Across bezels:** shark, manta, swordfish and hull are drawn like the whale, per canvas cell from its mm, so they line up
  on screens whose art pixels differ. The small ones (bottle, anchor, diver) are whole-cell sprites round an anchor cell,
  like the turtle.
- **The shade** copies from a second backdrop built with `Paint { shafts: false, .. }`: inside the band each water cell
  (near mask clear) is mixed towards that one and darkened, by a level that depends only on its row. So the inside of the
  band does not change from frame to frame, only its two edges. The second backdrop is built on the first frame a boat
  is out and dropped on every rebuild; a tank without a boat never builds it.
- A visitor anchored to a ground row returns when that row is past the canvas (the `Env::sees` ghost landmine).
- Incremental frames equal full redraws, as today, through every visit.

## 4. CLI

- `render-png --visitor NAME [--progress P]` takes every built kind. `P` runs over the visit; for the bottle over its
  sinking plus 10 s. A tank that cannot hold it: an error that says so, no files written.
- `Sim::with_forced_visit` puts the visit in the scene **before** advancing, so the fish have reacted to a forced shark by
  the time it is drawn. It returns `Option<Sim>`.
- `fishlock residents` adds one line per visit: `visit whale 27.9-76.1 left to right`, with the anchor's, dives' and lid's
  times where there are any.

## 5. Cost

- The 8% / 14% gates run without visitors, as today, and must keep passing unchanged. Visits may go past them for the
  seconds they last (decided for the whale); a lying bottle and a hanging anchor cost nothing.
- Every new kind joins `a_visitor_crossing_stays_inside_the_frame_and_time_gates` in the phase that builds it: no frame
  over 40% of an external, draw p99 ≤ 4 ms. Each runs through its busiest 10 s: the crossing; the bottle sinking; the boat
  passing and the anchor going down; two dives; the diver at the chest. Kinds that act on the laptop run there too.
- Mean and worst per kind go into `FACTS.md`. If one is over a gate, make its animation cheaper; never raise the limit.
- Fast-forward (0.5 s): `tests/budget.rs` gets a segment with a shark (phase 03).

## 6. Failure behaviour

- A kind the tank cannot hold leaves the slot's common visit. Placement tries a bounded list and never panics; piece
  indices are read with `get` and the kind checked.
- The lock path, `fishlock-lock`, xsecurelock and the saver's start-up do not change.

## 7. Testing

- **Schedule, all fixtures x 200 seeds:** starts and gaps as today; a slot without a rare visit equals today's visit field
  for field (compare with the common lane alone); at most one of each rare kind; no two visits overlap except with a lying
  bottle; every rare visit meets its row in "Fit". Over docked seeds each kind's share is near its weight.
- **Existing visitor tests** hold for whale and turtle as they are; "starts and ends outside the tank", "moves one way at
  its speed" and "stays inside the visible rows" also cover the new crossings.
- **Hash:** every field of every `Detail` changes it; `Detail::None` adds nothing.
- **Acts:** the path has no jumps (bounded move per step); the bottle ends on the ground and stays; the boat stops only
  with an anchor, and the anchor lands on free floor; dolphins start and end above the surface and stay on one screen and
  out of rock; the diver's path is clear and the lid is shut before and after.
- **Shark:** on `docked`, `row3` and `wide-right`, forced: mean distance from the school's centre is under 15 mm for a
  school near the shark, and back to normal a minute later; fish never in rock, outside their home or hidden for over
  15 s; without a shark `hold_forces` gives exactly today's forces.
- **Render:** incremental equals full redraw during each kind; each kind appears on the screens it should, mirrored for
  the other direction; the chest shows one lid at a time.
- **Cross-process:** `state-hash` agreement on a seed with each kind.
- **By eye:** each kind at noon and at 23:00, at several points of its visit, until it reads at a glance. Renders in
  `~/.cache/fishlock-renders/visitors-0N/`.

## 8. Delivery

| Phase | Visitors | Why this order |
|---|---|---|
| 01 | The scheme (roll, `Detail`, `forced`, CLI, listing) + manta, swordfish, bottle | Two straight crossings and one simple act: proves the scheme |
| 02 | Boat with its shade and anchor, dolphins | Both need the surface; new drawing (shade, turning bodies), no fish or props |
| 03 | Shark with the bait ball and the puffer, diver | They touch what exists: steering, the puffer's sprite, the shared chest lid |

Good docked seeds for checks, segment 0, as seed/slot (from the roll alone; repeats and fit can drop some): manta 3/3 4/2
9/0, swordfish 5/1 49/3 59/0, bottle 6/0 5/2 9/4, boat 8/0 11/0 1/2, dolphins 2/0 11/2 12/3, shark 16/0 39/0 3/4, diver
47/0 53/0 0/1.

## Known landmines (new)

- `RARE_LANE` is chosen so that seed 7 keeps its first turtle. Changing the lane or the cuts can break the pinned hashes
  of `mode_off_is_the_old_tank`; that is a sign to choose again, not to re-pin.
- Until phase 03 a slot that rolls a kind not built yet shows a whale or turtle.
- `src/cli.rs` tests use `--visitor shark` as a wrong name; phase 03 needs another one.
- A scene with a shark moves its schooling fish differently from then on: compare renders of such a seed only with
  renders from the same phase.

## Out of scope

- Visitors that remember earlier locks (the bottle is gone in the next scene).
- Fish reacting to anything but the shark.
- Opening the bottle or reading the message.
