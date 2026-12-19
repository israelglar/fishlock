# fishlock — hidden residents (surprises, batch 2)

Date: 2026-12-19
Status: residents and rarity chosen by the user in chat (2026-12-19); details below are defaults chosen by the
orchestrator (phase 00); spec review approved after 2 rounds
Extends `2026-11-06-fishlock-design.md`, `2026-12-17-rich-tank-design.md` and `2026-12-19-calendar-events-design.md`.
Anything not changed here still holds.

## Goal

Small creatures and details that make the tank feel alive and that the user only notices if he looks, like the garden
eels he found by chance. Each lock has a few of them, never all, and each does its special thing (a flounder lifting off,
the chest lid burping, the ghost light flickering) only now and then.

Batch 2 of 3 (batch 1: calendar events; batch 3: rare visitors, own spec).

## Decisions

"User" rows were decided by the user on 2026-12-19. Every other row is a **default chosen by the orchestrator** in phase
00, without asking, and can be changed later.

| Topic | Decision | By |
|---|---|---|
| Residents | The 10 below: flounder, octopus, starfish, seahorse pair, chest lid, hermit crab, cleaner station, baby fish, ghost light, bubble ring | user |
| Rarity | Tiered: 2–3 per scene, chosen by the scene RNG from those the scene can hold; each behaviour rare in time | user |
| How many | 2 or 3 with equal chance, capped by what the scene can hold | default chosen by the orchestrator |
| Which | Uniform pick without replacement, one at a time; each pick can remove others (they claim the chest, a boulder, a fish, floor…) | default chosen by the orchestrator |
| Where the plan lives | A pure `residents::pick` builds `Scene::residents` once per segment, after plants, fish and bottom animals and **before** the calendar schedule, so it can never depend on the date; hashed with the scene | default chosen by the orchestrator |
| Sim state | Only the two residents that move with real fish: the cleaner station (`State::cleaning`) and baby fish (`State::babies`). Everything else is a pure function of the plan and the step | default chosen by the orchestrator |
| Shared live RNG | Residents never draw from `State::rng`, so fish wander and bubbles stay as they are | default chosen by the orchestrator |
| Off switch | `residents::Mode::Off` gives an empty plan that writes nothing to the hash: every hash, snapshot and render equals the pre-batch tank. Used by tests, cost comparisons and `--no-residents` | default chosen by the orchestrator |
| Forcing | `render-png --resident NAME` / `state-hash --resident NAME` (repeatable) force kinds into the pick; the saver never forces | default chosen by the orchestrator |
| Finding behaviours | New `fishlock residents [--fixture F] [--seed N] [--segment K] [--resident NAME]...` prints the pick and every behaviour window in seconds | default chosen by the orchestrator |
| Cost gate | The 8% / 14% gates run **with** residents on (as picked), plus a release gate that forces residents through their behaviours | default chosen by the orchestrator |
| Calendar overlap | During an 11:11 minute the calendar's detail wins on its piece (lid, porthole); the seahorses avoid the kelp the advent rule would pick, on every date | default chosen by the orchestrator |
| Wreck den | The octopus lives in the hull's hole (the dark gap in the wreck's side), not a porthole; the ghost light uses one fixed porthole | default chosen by the orchestrator |
| Baby motion | A baby swims exactly on its parent's own path, a fixed delay behind it (a short history of the parent's positions in `State`) | default chosen by the orchestrator |
| Delivery | 4 phases; phase 01 builds the whole picker and every placement and timeline, later phases add drawing and behaviour and may tune placement | default chosen by the orchestrator |
| Sizes, colours, timings | As in each section below; tuned on renders, changes recorded in the phase's deviations | default chosen by the orchestrator |

## 1. The plan (`src/sim/residents/`)

### Module layout

| File | Content |
|---|---|
| `src/sim/residents/mod.rs` | `Mode`, `ResidentKind`, `Residents`, `pick`, `hash_into`, lanes |
| `src/sim/residents/place.rs` | Eligibility and placement per kind (pure, no drawing, sim types only) |
| `src/sim/residents/timeline.rs` | `windows`, legs, position-at-step helpers (pure) |
| `src/sim/residents/cleaner.rs` | `CleanRun`: start, drive, end (phase 04) |
| `src/sim/residents/baby.rs` | `Baby`: spawn, history, follow (phase 04) |

Render side: `src/render/pixel/residents/` with one small file per resident and a `mod.rs` that only calls them in
draw order (§3).

### Types

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode { On, Off }

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResidentKind { Flounder, Octopus, Starfish, Seahorses, Lid, Hermit, Cleaner, Baby, Ghost, Ring }
// ResidentKind::ALL: [ResidentKind; 10]; name() / parse() for the CLI: "flounder", "octopus", "starfish",
// "seahorses", "lid", "hermit", "cleaner", "baby", "ghost", "ring".

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residents {
    pub flounder: Option<Flounder>,
    pub octopus: Option<Octopus>,
    pub starfish: Option<Starfish>,
    pub seahorses: Option<Seahorses>,
    pub lid: Option<Lid>,
    pub hermit: Option<Hermit>,
    pub cleaner: Option<Cleaner>,
    pub baby: Option<BabyPlan>,
    pub ghost: Option<Ghost>,
    pub ring: Option<Ring>,
}
```

Each per-kind struct holds only plain data: positions in tank mm, indices into `Scene` vectors (`pieces`, `boulders`,
`corals`, `vents`), into `State::plants` or into `State::fish`, and its behaviour windows. `Window` is
`crate::calendar::Window` (segment-local steps, end exclusive). §2 lists each struct's fields.

Fish indices are stable for a segment (the vector is never reordered), but test helpers replace `State::fish`. So every
use of a fish index (cleaner host, baby parent) reads it with `get` and checks the species stored in the plan; a
mismatch or a missing fish means that resident does nothing.

### Picking

```rust
pub fn pick(mode: Mode, force: &[ResidentKind], world: &World, terrain: &Terrain, scene: &Scene,
            plants: &[Plant], fish: &[Fish], scene_seed: u64) -> Residents
```

Called from `new_scene_with` after `bottom::spawn` and **before** `calendar::schedule` (which then reads a scene that
already has its residents; the calendar never reads them). Stored as `scene.residents` before the scene is wrapped in
its `Arc`. It does not need `Water` (built later). `Mode` and `force` travel like the clock: `Sim` keeps them, every
existing constructor passes `Mode::On` and no force, and new test/CLI constructors take them explicitly.

1. `Mode::Off`: return `Residents::default()`.
2. `rng = Rng::new(mix(scene_seed, RESIDENT_LANE))`. Draw `n = 2 + usize::from(rng.f64() < 0.5)` **first, always**.
3. Claims start empty: the chest, the wreck's hole, the ghost porthole, boulder indices, kelp index, vent index, fish
   indices, floor spans (x-ranges).
4. Forced kinds are placed first, in `ResidentKind` order, each only if eligible; they count toward `n` (more forced
   than `n`: every eligible forced kind is kept).
5. Then, until `n` are placed or none is eligible: list the eligible, unplaced kinds in `ResidentKind` order, take index
   `((rng.f64() * len as f64) as usize).min(len - 1)`, place it (placement draws from the kind's own lane, never from
   `rng`), record its claims, re-evaluate eligibility.
6. Every loop is bounded (10 kinds; candidate lists bounded by scene vectors and a 1 mm scan of the tank width). A
   placement that finds nothing makes the kind ineligible.

Each kind's placement and timeline use `Rng::new(mix(scene_seed, <KIND>_LANE))`. Kinds that claim nothing in common do
not shift each other; kinds that compete for a claim (starfish and cleaner for boulders, flounder and hermit for floor,
octopus and lid for the chest, cleaner and baby for loners) do, by design.

### Lanes (all new, each a `const …LANE: u64 = 0x…;` on one line so the lane test sees it)

```rust
const RESIDENT_LANE: u64 = 0xF15B_0007;
const FLOUNDER_LANE: u64 = 0xF15B_0008;
const OCTOPUS_LANE: u64 = 0xF15B_0009;
const STARFISH_LANE: u64 = 0xF15B_000A;
const SEAHORSE_LANE: u64 = 0xF15B_000B;
const LID_LANE: u64 = 0xF15B_000C;
const HERMIT_LANE: u64 = 0xF15B_000D;
const CLEANER_LANE: u64 = 0xF15B_000E;
const BABY_LANE: u64 = 0xF15B_000F;
const GHOST_LANE: u64 = 0xF15B_0010;
const RING_LANE: u64 = 0xF15B_0011;
```

### Hash

`Scene::hash_into` calls `residents.hash_into(h)` after the existing fields, before `events.hash_into`. Like `Events`,
an empty `Residents` writes nothing (no tag, no length); each `Some` writes a tag constant, then its fields (floats via
`to_bits`, vectors with their length). A test in the style of the scene hash test (`place.rs`) edits every resident
field, vector lengths included, and asserts the hash changes. New `State` fields (`cleaning`, `babies`, phase 04) get a
line in `State::hash` (None / empty writes nothing) and in `every_field_of_the_state_is_in_the_hash`.

### Behaviour windows (`timeline.rs`)

All windows are segment-local, start at or after step 600 (20 s), and end at or before `SEGMENT_STEPS - 900` (30 s before
the scene changes), so a behaviour is never cut. One helper builds gap-separated windows:

```rust
/// Windows of length uniform in `len_s` separated by gaps uniform in `gap_s` (seconds), the first gap measured from
/// step 600. Draws exactly two numbers per slot (gap, length) whether or not the slot fits; at most
/// ceil(1770 / (gap_s.0 + len_s.0)) slots, so the cap never ends the list early.
pub fn windows(rng: &mut Rng, gap_s: (f64, f64), len_s: (f64, f64)) -> Vec<Window>
```

"Chance p per segment" below means one `rng.f64() < p` draw before the windows, always drawn.

### Screens and bezels

Every resident's whole range (spots, paths, the rock or stem point it sits on, the cleaner's stop point, a rising
ring or bubble) lies inside **one** screen's visible area: floor columns tested with `Terrain::shown` and the screen's
`visible` x-range, heights with its `visible` rows. Rings and the lid bubble pop at the top of that screen's visible
area if they reach it before the surface. So the ~124 mm hidden between docked screens never hides one. The only
exception is the baby, which follows its parent wherever the parent swims.

## 2. The residents

Sizes are in art px ("cells"; 1 cell ≈ 1.5 mm: 1.40 mm on the externals, 1.48 mm on the laptop) unless marked mm.
Sprites are drawn in whole cells around an anchor in mm, like the crab, in the tank's 3-tone shading style (dark /
base / light of one hue, as `creatures::crab`), lit through `Env::pl` like other living things unless marked self-lit.
Exact shapes and colours are tuned on renders.

### 2.1 Flounder (13)

- **Needs:** a stretch of shown floor on one screen where 2 or 3 **spots** fit. A spot is 36 mm of `open_ground`
  (variation ≤ 4 mm) with no piece span, reef cluster, anemone, eel colony, crab path, vent (±10 mm), plant root
  (Kelp/GiantKelp/Broad, ±12 mm) or claimed floor span inside it, at least 45 mm from a cliff. Spots are 50–150 mm
  apart centre to centre. Tufts may overlap (drawn after it: sand grass over a buried fish). Claims the spots.
- **Plan:** `Flounder { spots: Vec<f64> /* spot centre x, mm */, moves: Vec<Move> }`,
  `Move { start_step: u64, from: u8, to: u8 }`. Starts on spot 0. `moves` from `windows(gap 240–600 s, len 3 s)`; each
  goes to another spot chosen with one draw per move.
- **Look, buried:** only two eyes, each 2×1 cells (light rim + dark pupil) side by side with a 2-cell gap, on the sand's
  top row at the spot's centre, facing the way it last moved. No other pixel changes.
- **Lift-off (3 s):** a puff of sand (10 grains, 1 cell, sand colour, rising up to 6 cells and settling back in 1.2 s,
  pure in (move, grain)); the body appears (22×5 cells, sandy mottled top, flat oval, both eyes on its top edge, a
  ripple along the edge fins in 2 frames at 10 Hz), glides in a low arc (peak 18 mm above the sand) to the new spot and
  settles with a second puff; then only the eyes again.
- **Cost:** buried, nothing changes. A move touches about 30 tiles for 3 s every 4–10 minutes.

### 2.2 Octopus (14)

- **Needs:** a wreck (den = the hull's hole) or a chest (den = the lid crack), not claimed. Both present: one of the two
  with one draw. Claims the chest (so no chest lid, §2.5) or the wreck's hole.
- **Plan:** `Octopus { den: Den /* Wreck(piece index) | Chest(piece index) */, peeks: Vec<Window>,
  crawl: Option<Crawl> }`, `Crawl { exit: V2 /* where it reaches the floor */, target_x: f64, legs: Vec<Leg> }`,
  `Leg { start_step: u64, end_step: u64, from: V2, to: V2 }`.
  - `peeks` from `windows(gap 60–180 s, len 40–90 s)`.
  - Crawl, chance 0.5 per segment, only if a **rock** (boulder or coral, by `Scene` x and size) lies 40–180 mm beyond
    the den's **piece edge** (the nearer end of the wreck's or the chest's span) along the same screen's floor, with no
    cliff, other piece span or screen edge (−20 mm) between. Target: the nearest such rock's near flank. Route: den →
    down to `exit` (wreck: the hull's face straight below the hole to the ground; chest: the ground in front of the
    chest) → along the ground to the piece edge (along the hull's foot, drawn over the hull like the climb down) → on to
    the target → pause 10–30 s on the rock's flank → back the same way. Speed 6 mm/s; a crawl lasts at most 150 s. It is
    placed in the first gap between peeks that is at least the crawl's length + 10 s; no such gap: no crawl.
- **Look, peeking:** in the chest, the lid lifts one row (the shared chest overlay, §3.2, with a dark crack) and two
  eyes (1 cell each, pale with a dark horizontal pupil, 2 cells apart) sit in the crack; they shift one cell left or
  right every 6–12 s (pure in step). In the wreck, the eyes sit in the hole's dark interior near its lower edge, with
  one arm tip (2 cells) curling over the rim. Not peeking: the den looks as today.
- **Look, crawling:** mantle 7×6 cells, eight arms below in 2 alternating frames at 5 Hz (11×10 cells), eyes on the
  mantle's side. Colour: its own reddish-brown near the den (first and last 1.5 s of the route), sand palette while on
  sand, and the **rock palette** (`ground.rs` `ROCK`) on the rock's flank and within 10 mm of it; changes blend in three
  steps over 2 s, so tiles change only on those steps. Drawn on the ground row, sinking 1 cell.
- **Cost:** peeking changes a few cells when the eyes shift; crawling is below the crab's cost, at most 150 s a segment.

### 2.3 Starfish (15)

- **Needs:** a boulder (`Scene::boulders`) fully on one screen's shown floor, not claimed. Claims it.
- **Plan:** `Starfish { boulder: usize, from_left: bool }`. Its position goes from one end of the boulder's top run (§3.3) to
  the other over the whole segment (54,000 steps): a pure function of the step, about one cell every 1–2 minutes.
- **Look:** 7×7 cells, five arms, the backdrop's starfish colours (`props::paint_stars`, so it reads as one of "those"
  starfish that moved), sitting on the boulder's top cells (the render-side top run, §3.3). Two poses (one arm raised)
  alternating every 90 s.
- **Cost:** a handful of cells change about once a minute.

### 2.4 Seahorse pair (16)

- **Needs:** a `Kelp` or `GiantKelp` whose stem point at 40–60% of its height is inside the visible rows of the screen
  that shows its root column, and which is **not** the plant `calendar::schedule::tree` would choose (made
  `pub(crate)`; it depends on the world and plants only, never the date). Prefer the tallest such kelp on the screen
  with the largest visible area, else the tallest anywhere. Claims the kelp.
- **Plan:** `Seahorses { plant: usize /* index into State::plants */, at: f64 /* 0.4..0.6 of height */,
  turns: Vec<Window> }`. `turns` from `windows(gap 60–180 s, len 4–8 s)`: during one, one seahorse turns its head away
  (a 1-column change of the head).
- **Look:** two seahorses, 5×11 cells each, one on each side of the stem, facing each other, tails curled round the
  stem (tail cells overlap it). One golden-yellow, one coral-orange. Placed on the stem curve the renderer already
  draws (`plants::stem`, as the advent baubles are), so they sway with the kelp. A 1-cell bob every 2–3 s on the 10 Hz
  plant tick.
- **Cost:** they move with the stem, whose tiles already change.

### 2.5 Chest lid (17)

- **Needs:** a chest not claimed by the octopus. Claims it.
- **Plan:** `Lid { piece: usize, burps: Vec<Window> }` from `windows(gap 300–720 s, len 13 s)` (lid 2 s plus the
  bubble's rise).
- **Look:** the lid opens one row at 0 s, two rows at 0.3 s (the shared chest overlay, §3.2, with a dark crack
  `0x1a1008` at 0.8, **no gold glint**); one size-3 bubble leaves the crack at 0.8 s; the lid drops to one row at 1.5 s
  and closes at 1.8 s. The bubble is drawn by the renderer (not a sim bubble): it rises at the sim's size-3 speed
  (`RISE_BASE + 3 × RISE_PER_SIZE`, made `pub(crate)`) with the ring's sideways wobble and pops `POP_DEPTH` below the
  surface or at the top of the chest's screen, a pure function of (burp, step).
- **Cost:** the lid area (about 22×4 cells) for 2 s plus one bubble, every 5–12 minutes.

### 2.6 Hermit crab (18)

- **Needs:** 70 mm of open floor on one screen (variation ≤ 6 mm) that overlaps no piece span, reef cluster, anemone,
  eel colony, the crab's path or a claimed floor span, at least 45 mm from a cliff. Claims the span.
- **Plan:** `Hermit { x0: f64, x1: f64, legs: Vec<Leg>, spare_x: f64, swap: Option<u64> /* step it leaves its shell */ }`.
  Legs (from `Leg` above, y on the ground): from the range's middle, walk at 3 mm/s to a target uniform in the range,
  pause 5–25 s, repeat; at most 150 legs, built once; position = binary search on `start_step`. The spare shell lies at
  `spare_x`, one end of the range (inset 8 mm). Swap: chance 0.6 per segment; when chosen, the leg that starts after a
  uniform step in the middle half of the segment becomes a walk to `spare_x`, then 6 s of swapping (out of the old shell
  for 2 s with its soft pink body, 4×2 cells, showing; into the new one), after which the old shell lies at `spare_x`
  and walking resumes. Which shell it wears = whether the swap has happened.
- **Look:** shell 6×5 cells (two kinds: tan spiral cone, pink-violet round), body and legs 3 cells in front, two eye
  stalks; legs alternate 2 frames at 4 Hz while walking. The empty shell is the same sprite without the body. Drawn on
  the ground row like the crab, and like the crab nothing when that row is past the canvas.
- **Cost:** a walking 8×6 sprite at 3 mm/s, less than the crab.

### 2.7 Cleaner station (19)

- **Needs:** a boulder fully on one screen's shown floor, not claimed, and a host. Candidate hosts are tried longest
  first (ties: lowest index); the first whose stop point fits wins. A boulder has a **stop point**
  `(b.x, b.base_y(terrain) − b.ry − 6 mm − host height / 2)` whose box (host length × host height, grown 4 mm) is not
  `solid` and lies inside that screen's visible rect; and a **host**: the longest loner (`school == 0`) of Parrot, Tang,
  Idol or Butterfly whose `home` contains the stop point (ties: lowest index), not claimed. Claims the boulder and the host.
- **Plan:** `Cleaner { boulder: usize, stop: V2, host: usize, species: Species, visits: Vec<Window> }`, `visits` from
  `windows(gap 360–720 s, len 20 s)`: 8 s approach + 12 s hold.
- **Sim (phase 04), mirroring the heart:**
  - `cleaner::update(s)` runs right after `heart::update` (after `local_step += 1`): when `local_step` equals a visit's
    start step, it checks the host (by `get` and species), that it is not in a heart run, that the straight line to the
    stop point is clear (`heart::clear_line`, made `pub(super)`) and in reach (≤ 0.7 × 2 × cruise × 8 s). Any check
    fails: no run this visit. Else `State::cleaning = Some(CleanRun { host, start_step, stop })`. At the visit's end
    step the run is cleared and the host gets velocity = cruise in the direction it faces.
  - `cleaner::drive(run, terrain, water, fish, local_step)` (the heart's signature) runs right after `heart::drive`. Approach: steer to the stop point
    at up to 2 × cruise, easing out, like the heart's gather. Hold: velocity 0 once within 3 mm (a late host keeps
    approaching). `confine` and `turn_to` as the heart; facing is kept while still.
  - `move_fish` gets the run and skips the host's free move like a heart fish, **still drawing its one `rng` number**.
  - The renderer slows the host's tail beat from the **hold's start step** (not from arrival), through the same
    `beat_time` rule as the heart, so its frame is continuous at release.
- **Cleaners (render only):** three cleaner wrasse, 6×2 cells (light blue body, black lateral stripe, white belly),
  always at the station: idle, each loops 4–8 mm above the boulder's top on its own small figure-eight (pure in step,
  moving on the 10 Hz tick). During a hold, once the host is within 3 mm of the stop point, each darts over 1 s to its
  pick point on the host's body (fractions of host length and height, mirrored by facing), then pecks (1 cell in and
  out every 0.3–0.5 s); after the run they dart back. Pure in (plan, step, host position, run).
- **Cost:** three tiny fish moving near one rock all the time, plus the host. If the resident gate fails, the first cut
  is the wrasse idle motion every 0.2 s instead of every tick.

### 2.8 Baby fish (20)

- **Needs:** a loner (`school == 0`) of Tang, Butterfly, Idol, Parrot or Puffer, not claimed. Claims it.
- **Plan:** `BabyPlan { parent: usize, species: Species, count: u8 /* 1 or 2 */ }`, parent uniform among eligible loners.
- **Sim (phase 04):** `State::babies: Vec<Baby>` with `Baby { parent: usize, delay: u16 /* steps */, phase: f64 }`
  and one shared `State::trail: VecDeque<(V2, f64)>` of the parent's last positions and facings (push_back /
  pop_front, so the order is the content; length `2 × delay + 1`; filled with the parent's start position and facing at
  spawn; pushed at the end of every step, after `heart::drive` and `cleaner::drive`). `delay = clamp(round(STEP_HZ × 1.3 × len / cruise), 30, 150)` for the first baby, twice that for the
  second. A baby is at the trail point `delay` steps back, plus a vertical bob of ±2 mm (pure in step and baby index)
  dropped if that point is `solid`; its facing is the trail's facing. The parent was there, so the baby is always in
  water and in its home, keeps up at any speed (hidden-water hurries included) and never cuts through rock. No `rng`
  draws. Babies are not in `State::fish`: no schooling, eels ignore them, population counts are unchanged. Not drawn
  until the trail has `delay` real steps (the first seconds of a segment).
- **Look:** the parent's species sprite built at 0.45 scale (at least 7 cells long), cached like the atlas, the same
  four swim frames and turn squash, its own phase.
- **Cost:** one or two small fish (~0.05 point each).

### 2.9 Ghost light (21)

- **Needs:** a wreck. Uses one fixed porthole, `GHOST_PORTHOLE` (an index into `wreck::portholes()`, chosen in phase
  01 as the clearest on renders and checked by a render test: its cells are glass on every wreck, which all share one
  hull). Never conflicts with the octopus (hole) or 11:11 (it wins for its minute).
- **Plan:** `Ghost { piece: usize, glows: Vec<Window> }` from `windows(gap 300–720 s, len 15–30 s)`.
- **Look (render):** only when `light.night ≥ 0.5`; by day nothing. Over a window: fade in over 1.5 s in 3 levels, hold,
  one flicker (off for 3 steps, 0.1 s) 40–70% through the window (pure in window), fade out in 3 levels over the last
  1.5 s. Glass cells pale green-white (`0xc8ffe0` at full) and a halo (`Canvas::glow`, radius 5 cells, same colour,
  alpha 0.45 at full), self-lit: unlike 11:11's warm porthole.
- **Cost:** a halo whose level changes 7 times per window.

### 2.10 Bubble ring (22)

- **Needs:** a vent not claimed. Prefer a floor vent (not `is_chest_vent`), else the chest's. Claims it.
- **Plan:** `Ring { vent: usize, rings: Vec<Window> }` from `windows(gap 180–480 s, len 12 s)`.
- **Look (render, pure in (window, step)):** a ring seen from the side: an ellipse outline 6 cells wide and 2 tall at
  the vent, rising at 25 mm/s, widening to 10 cells over its rise, wobbling ±1 cell sideways at 0.7 Hz, water mixed
  with white like `creatures::bubbles`. Pops `POP_DEPTH` below the surface, at the top of its screen, or at the window's
  end. The vent's ordinary bubbles go on.
- **Cost:** one ring for up to 12 s, every 3–8 minutes.

## 3. Rendering (`src/render/pixel/residents/`)

### 3.1 Draw order

Residents slot into `compose`'s existing order (`render/pixel/mod.rs`):

| After | Draw |
|---|---|
| `elevens::details` | piece overlays: chest lid (burp or octopus peek), octopus eyes in the wreck's hole, ghost glass; starfish; cleaner wrasse while idle |
| `plants::kelps` | seahorses (before `events::advent`) |
| `creatures::eels` | buried flounder (eyes), spare shell |
| fish (`self.fish`) | babies, then cleaner wrasse during a run |
| `creatures::crab` | gliding flounder and puffs, hermit crab, crawling octopus |
| `creatures::bubbles` | lid bubble, bubble ring |
| `elevens::halos` | ghost light halo |

During an 11:11 window (`scene.events.elevens`), the chest lid, the octopus's chest peek and the ghost light are not
drawn: the calendar's detail wins on its piece for that minute.

### 3.2 Shared chest overlay

`elevens.rs` already redraws the lid raised with `chest::lid(open, put)` and blends `CRACK` into `crack()`, which
hardcodes `LID_OPEN`. Phase 02 starts with a refactor: `elevens::chest_lid(c, e, p, open: i32, crack: (Rgb, f32))` and
`crack(ax, ay, flip, open)`, with the gold glint left in `elevens::halos`; 11:11 calls it with `(LID_OPEN, (CRACK, 0.8))`.
`render-png` of seeds 1-6 at 11:11 must be byte-identical before and after (`cmp`), as in the calendar plan.

### 3.3 Geometry from the props modules

Overlays come from the props modules' own per-cell code (FACTS):

- the wreck's porthole cells (`wreck::portholes()`, cached as `elevens` does) and a new `wreck::hole()` from the same
  `hull` walk (only the `hole < 0.95` cells, not the second dark patch), cached the same way; reporting them through the
  `hull` callback must not change any pixel (`cmp` of renders before and after);
- the chest lid (`chest::lid`);
- a new render-side `boulder::top_run(f: &Frame, terrain, b) -> Vec<(i32, i32)>` from the boulder's drawing code
  (`Outline`), giving the top cell of each column within ±0.6 rx of the centre (the crown, not the steep flanks), for the
  starfish and the wrasse.

A test checks each against what the backdrop drew, like `the_wrecks_porthole_cells_are_lit_glass`. Sim-side placement
never calls these; it uses only `Boulder::{x, rx, ry, base_y, holds}` and piece positions.

### 3.4 Rules

- No resident changes pixels unless its position, frame or level changes; slow animations move on the 10 Hz tick.
- Anything anchored to a ground row returns when the row is past the canvas height (the `Env::sees` ghost landmine).
- Incremental frames equal full redraws, as today, through every behaviour.

## 4. CLI

- `render-png --resident NAME` (repeatable: the parser collects every occurrence) forces kinds into the pick;
  `--no-residents` uses `Mode::Off`. They refuse each other, and both refuse `--visitor`.
- `state-hash --resident NAME` / `--no-residents` likewise.
- `fishlock residents [--fixture F] [--seed N] [--segment K] [--resident NAME]...`: prints the picked kinds and every
  window as seconds from the segment start (e.g. `flounder moves 312.4 590.0`), so a by-eye check knows which `--secs`
  to render. A forced kind the scene cannot hold gets one stderr line. Safe while the user works.

## 5. Cost

- **Existing gates** (`tests/cost.rs`, docked, noon and night, seeds 1–6, 8% / 14%) run with `Mode::On`, so the
  residents each seed picks are measured. They must keep passing. Headroom is thin (worst external 7.49%).
- **Resident gate** (new, release):
  - per kind, on `docked` seeds 1–3 at noon (ghost light at 23:00), force that kind and start the 10 s window 1 s
    before its first behaviour window (static kinds at step 3000);
  - plus the worst existing seed and screen (from the current gate's numbers) with hermit + cleaner forced together,
    at the cleaner's first hold, and with baby + hermit at step 3000; each case asserts its forced kinds were placed,
    else it moves to the next-worst seed or screen;
  - mean changed area ≤ 8% externals / 14% laptop, and the existing worst-frame and p99 limits. One repeat.
- **Recorder** (`record_resident_cost`, ignored): per kind, mean / worst per screen with vs without (`Mode::Off`), into
  FACTS.md like the calendar recorders.
- **Fast-forward** (`tests/budget.rs`, 0.5 s, 67 fish) runs with residents on; phase 04 adds a case with the cleaner and
  two babies forced.

## 6. Failure behaviour

- Any resident whose needs are not met is not picked. Placement and timelines never loop without a bound, never panic
  (indices through `get`), and read nothing but their inputs.
- A forced kind the scene cannot hold is skipped (one stderr line from the CLI only).
- The lock path, `fishlock-lock`, xsecurelock and the saver's start-up do not change.

## 7. Testing

- **Lanes:** the 11 new constants pass `every_rng_lane_in_the_crate_is_unique`.
- **Picker, all fixtures × 200 seeds:** at most 3 kinds unless forced; placed == the drawn `n`, or (re-evaluated in the
  test with the final claims) no unplaced kind is eligible; no claim used twice; every placed resident's range lies on
  one screen's shown floor / visible rect; `Mode::Off` gives the default. On `docked`, each of the 10 kinds appears in at
  least 3% of seeds; the distribution goes to FACTS.
- **Independent of the date:** `scene.residents` is equal with no clock and with clocks on Dec 24, Jun 15 11:11 and a
  birthday, all fixtures × 50 seeds.
- **Hash:** the resident-field hash test (§1); the `State` hash test for `cleaning`, `babies`, `trail`.
- **Off = old tank, kept as a test:** before any code change, phase 01 records `state-hash --fixture F --seed 7 --step S`
  for F in docked, row3, mobile and S in 900, 30000, and, in-process as `tests/snapshot.rs` does, `Framebuffer::hash()` of
  each screen of docked seed 7 step 900 at 12:00. A test (cross-process, so it runs the CLI) asserts `state-hash
  --no-residents` gives those hashes, and a render test with `Mode::Off` asserts the framebuffer hashes; both keep
  running in every later phase.
- **On vs Off:** through a whole segment, fish, bubbles, plants, eels, crab and jellies are equal in On and Off runs
  until a cleaner run starts (they share no RNG).
- **Determinism:** `state-hash --resident cleaner --resident baby` equal across processes (phase 04; earlier phases
  force their own kinds); fast-forward equals stepping across a segment boundary with residents.
- **Per resident:** placement rules (spots clear, distances, one screen); windows inside [600, `SEGMENT_STEPS` − 900] and
  non-overlapping per kind; the starfish stays on its boulder all segment; the hermit's position is continuous (≤ 0.2 mm
  per step) and the spare shell is at the old shell's spot after a swap; the octopus is in its den outside a crawl and
  its crawl fits its gap; the host's speed is 0 within 3 mm through the hold and the run is None after it; each baby is
  exactly at its trail point (or the point plus bob) — forced baby, 2 fixtures × 3 seeds × 6000 steps, to fit the
  one-minute `cargo test`.
- **Render:** incremental equals full redraw through each behaviour (forced); overlay cells match the backdrop's
  (portholes, hole, lid, boulder top run); nothing drawn on a screen above its ground row.
- **Snapshots:** re-blessed in phase 01, after opening the renders, in the commit that first draws a resident. A later
  phase re-blesses only if seed 7 at step 900 shows one of its residents or it tunes a placement, again after opening
  the renders.
- **By eye, every phase:** forced renders of each new resident at noon and night on `docked`, `row3` and `mobile`,
  mid-behaviour (times from `fishlock residents`), zoomed `screenN.png`, judged against the tank's style (crab, eels,
  backdrop starfish). The renders' folder is named in the handover.

## 8. Delivery

Each phase is tested, committed and installed with `scripts/install.sh`. Phase 01 builds the whole picker, every
placement and every timeline (pure, tested), so a scene's residents are known from phase 01 on; kinds drawn in later
phases are picked but invisible until then. Later phases may tune a placement they find wrong on renders (recorded as a
deviation, snapshots re-blessed after looking).

| Phase | Residents | Why this order |
|---|---|---|
| 01 | Core (modes, picker, placements, timelines, CLI, gates, Off-hash test) + starfish, seahorses, ghost light | Pure, still or almost still; proves the framework |
| 02 | Chest lid, bubble ring | Pure, short behaviours; the shared chest overlay refactor |
| 03 | Flounder, hermit crab, octopus | Pure walkers on the floor with multi-part animations |
| 04 | Baby fish, cleaner station | The only new sim state and fish steering |

Between phase 01 and phase 04 an installed tank shows fewer than 2–3 residents (on average under one in phase 01):
the handover of each phase says so.

## Known landmines (new)

- Residents never draw from `State::rng`. One that did would change every fish's wander in every scene.
- The picker draws `n` first and places forced kinds first: forcing changes which other kinds a scene has. Compare
  forced renders only with forced renders.
- `render-png` shows the ghost light only at a night hour (`--hour 23`).
- Kinds picked before their phase exists are invisible: until phase 04 a scene may show fewer than 2 residents.
- A backdrop starfish (`paint_stars`, placed by the renderer) can lie under a buried flounder's eyes; harmless.

## Out of scope

- Batch 3 (rare visitors).
- Residents that persist across locks or react to input.
- New set pieces (residents live only in what scenes already have).
