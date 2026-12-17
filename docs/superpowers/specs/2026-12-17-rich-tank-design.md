# fishlock — rich tank: auto layouts, scenery, life, clock light

Date: 2026-12-17
Status: look approved by the user on the live mockup; spec review done; awaiting the user's OK
Extends `2026-11-06-fishlock-design.md`. Anything not changed here still holds.

## Goal

Turn the sparse v1 tank into the approved mockup
(`docs/superpowers/mockups/2026-12-17-rich-tank.html`, open in a browser), and
make it **generate itself for any set of screens**: laptop only, laptop + wide,
laptop + two externals side by side, laptop below externals, and so on.

The mockup is the visual reference for palettes, sprites, light and motion. Its
prop positions are hand-placed for one layout and are **not** a reference:
placement comes from the rules below.

## Decisions

| Topic | Decision |
|---|---|
| Style | Rich pixel art. The vector renderer and `bench` (old phase 2) are paused |
| Layouts | Automatic for every setup; `layout.toml` becomes optional fine-tuning, one profile per setup |
| Scene | Generated from the tank's shape and the seed; a new arrangement on every lock |
| Light | Follows the local clock with fixed keyframes (not the real sun) |
| Motion budget | Only small areas move. No animated full-screen caustics or moving light rays |
| Damage | Exact frame diff at art-pixel resolution replaces bounding boxes |

## Measurements behind the design (2026-12-17)

- Mockup, 30 fps, share of the screen inside changed tiles (average / worst frame):

  | Tile (art px) | External, noon | External, night | Laptop, noon | Laptop, night | Rects, worst |
  |---|---|---|---|---|---|
  | 4×4 | 5.0% / 10.4% | 5.2% / 11.2% | 8.4% / 22.0% | 9.1% / 20.5% | 247 |
  | 8×8 | 8.0% / 17.9% | 10.2% / 20.2% | 14.2% / 39.5% | 17.5% / 41.4% | 130 |

  Pixels that really change average 1.1–2.0%. So tiles are **4×4 art px**.
- v1 sim: one full segment (54,000 steps, 12 fish, docked) replays in 0.047 s
  including process start. Budget is 0.5 s.
- Bug found: with the laptop beside a 3440×1440 screen, v1 applies the docked
  `layout.toml` entry and places the laptop *under* it.

## 1. Layouts (`src/layout.rs`)

Input: monitors (RandR + EDID) and the config. Output: one placed screen (visible
rect, bezels, in mm) per monitor. `World::build` consumes that and no longer
places screens itself.

### Profiles

```toml
[[layout]]
name = "desk-docked"
[[layout.screen]]
match = { edid = "...", x_order = 0 }
origin_mm = [0, 0]
size_mm = [597, 336]
bezel_mm = [7, 7, 7, 18]
```

- Today's top-level `[[screen]]` list stays valid and is read as one profile
  named `default`, placed before any `[[layout]]`.
- A profile is used only if **both** hold:
  1. Its screens match the connected monitors one to one (EDID plus `x_order`,
     existing rules), none missing on either side.
  2. Its arrangement agrees with X. For every pair of monitors, take the
     relations that hold (left of, right of, above, below; from non-overlapping
     x or y ranges) in X pixels and in the profile's mm. The two sets must share
     at least one relation. This separates "laptop below the externals" from
     "all three side by side", which have identical EDIDs.
- The first profile that passes wins. If none passes, use automatic placement.
  This is normal, not a warning. `fishlock monitors` prints which source was
  used and why each profile was rejected.

### Automatic placement

1. Start from the monitor with the largest physical area (tie: lowest X, then Y)
   at (0, 0). Every screen gets 8 mm bezels on all sides.
2. Walk breadth-first over monitors that touch in X (shared edge of at least
   1 px), in sorted (x, y) order, and place each next to its already placed
   neighbour:
   - **Side neighbour:** outer rects touch; **bottoms of the visible areas
     align**. Monitors side by side in X are usually top-aligned there by default,
     which says nothing about the desk, and a shared floor looks best.
   - **Above/below neighbour:** outer rects touch vertically. The child's centre
     sits at the same fraction of the parent's width as in X.
3. A monitor touching nothing is attached to the nearest placed one (centre
   distance), by the axis with the larger separation.
4. Monitors with overlapping X rects (mirrored) get the same mm rect; only the first
   one is used for terrain, population and placement.
5. If two outer rects of non-mirrored monitors would overlap by more than 1 mm, discard the result and
   use v1's shared-scale fallback for all screens.

Sizes come from EDID, else pixels × the shared fallback scale (v1 rule).

### What each setup gives

| Setup | Tank |
|---|---|
| Laptop only | One small tank, one set piece |
| Laptop beside a wide screen | One long tank with a continuous floor. Water above the shorter laptop is hidden |
| Laptop + 2 screens in a row | Very long tank, 3 set pieces, best for the whale |
| Laptop below one or two screens | Laptop is a deep trench with rock walls; giant kelp grows up through the gap |
| Monitor change while locked | xsecurelock restarts the savers; the scene regenerates for the new shape |

## 2. Terrain (`src/terrain.rs`)

`Terrain::new(world, scene_seed)` turns the flat `world.floor(x)` into a shaped
ground line, stored as a lookup table at 1 mm steps. It is the **single solid
boundary** for the sim, scene placement and renderer, replacing direct calls to
`world.floor`.

- Dunes only raise the ground, by 3–20 mm, and only in shown columns. So the
  ground is always visible and never below v1's floor.
- A step between neighbouring floors of **up to 60 mm** becomes a slope: the low
  side is raised at 35°. A **larger step** becomes a rock cliff: the low side gets
  an uneven wall, 6–45 mm thick, wider at the base. The sim treats the wall as
  solid through `solid(x, y)`.
- A column is **shown** only if the screen that defines its floor also shows it.
  Hidden columns (bezels, gaps) take the interpolated ground of the nearest shown
  columns on each side, unless a cliff runs through them. So the sea floor has no
  bezel troughs, unlike v1's `floor(x)`.
- `zones()` lists the floor stretches between **cliffs** only; slopes do not split a
  zone. Each has its x-range, shown floor depth below the surface and `deep: bool`.
  A zone is deep when its shown floor is more than 400 mm below the surface **and**
  at least 150 mm lower than an adjacent zone's shown floor. Docked: the laptop is
  550–620 mm deep and 230–300 mm below the externals, so it is deep. Screens in a
  row: one zone, not deep.

## 3. Scene generation (`src/sim/scene.rs`)

Pure function of (world, terrain, seed, segment), so every saver builds the same
scene. All randomness comes from the scene RNG. A new segment (30 min) means a
new scene and a new backdrop.

`shown_width` is the sum of the screens' visible widths, as in v1. Placement order,
each step avoiding what is already placed unless it says otherwise:

1. **Set pieces**, `clamp(round(shown_width / 450 mm), 1, 3)` of them, never two
   of the same kind:

   | Piece | Footprint (mm) | Where |
   |---|---|---|
   | Shipwreck | 280 × 135 | Non-deep zone |
   | Temple | 190 × 150 | Non-deep zone |
   | Rock arch | 150 × 110 | Any zone |
   | Treasure chest | 50 × 45 | Any zone; always first choice in a deep zone |

   The whole footprint must be inside **one** screen's visible area. A piece that
   fits nowhere is skipped. The chest fits every supported screen, so there is
   always at least one piece. The arch is not in the mockup: it uses the cliff's rock
   texture and moss, and the user sees it in the stage 2 renders.
2. **Bottom animals** reserve floor before the reef does: one eel colony (4–6 eels,
   45 mm wide) and one crab path (80 mm). Either may overlap the front of a set
   piece, as the eels and wreck do in the mockup.
3. **Anemones** (25 mm), one per 600 mm of shown width, at least one, each with two
   clownfish.
4. **Reef clusters** (70–130 mm): a boulder plus 2–4 corals (branch, brain, tube,
   fan, table), placed until 60% of the remaining shown floor is used.
5. **Plants** may overlap clusters but not a set piece's central half, the chest or
   the crab path: kelp (15 mm) and broad-leaf (30 mm), one per 70 mm of shown width
   together, and grass tufts (12 mm), one per 45 mm. **Giant kelp** grows only where
   a deep zone lies under another screen; its height reaches 40–70% up that screen.
6. **Swimming fish**: `clamp(round(area_m2 * 100), 10, 60)`, close to the mockup's
   density (docked 49, three in a row 51, laptop beside wide 36, laptop only 10).
   About 70% are small schooling fish in groups of 6–12, the rest medium and large
   singles. Clownfish and the anglerfish come on top.
7. **Jellyfish**, 1 per 250 mm of shown width, at most 6. They fade in with
   darkness; the ones in deep zones are always visible.
8. **Bubble vents**: one at the chest, plus one per 600 mm on free floor.

**Home regions.** Each fish has a home rectangle in mm, kept in the sim state:

| Fish | Home |
|---|---|
| Anglerfish (one per deep zone) | Its deep zone, below the neighbouring floor |
| Clownfish | 70 × 30 mm box over their anemone |
| Longer than 45 mm | Bounding rectangle of one run of side-by-side screens at least 250 mm tall, bezels between them included, so they swim from screen to screen; whole tank if there is no such screen, but then at most one such fish |
| All others | Whole tank |

Fish spawn only in water that some screen shows.

Species: tetra, silver dart, clownfish, blue tang, yellow butterfly, moorish
idol, parrotfish, pufferfish, anglerfish.

## 4. Sim changes (`src/sim/step.rs`)

- New state: facing value (−1..1) per fish for a 0.4 s turn animation, eel
  extension, jellyfish, crab, visitors. All of it is in `State::hash`.
- Pair forces (schooling, separation) are computed every 3rd step (10 Hz) and held in
  between; the held force is part of `State` and its hash. Movement stays at 30 Hz.
  The 0.5 s fast-forward test runs with a **forced maximum population** (67 fish)
  on `row3` and `docked`, measured early in stage 3. If it fails, pair forces drop
  to 6 Hz.
- **Home regions:** a soft push starts 30 mm from the edge (at most a quarter of the
  region's size), and the edge itself is a hard limit.
- **Hidden water:** a fish that no screen has shown for 4 s steers to the nearest
  visible water **inside its home region**. This matters above a short laptop beside a tall screen.
- Eels retract within 30 mm of a fish and come back slowly.
- **Visitors:** each segment's schedule comes from its RNG. First visit 20–90 s
  into the segment, then one every 4–8 min. The whale (285 mm) needs a tank at
  least 800 mm wide; otherwise it is the turtle (70 mm). They cross the full tank
  width at 33 mm/s. None starts in a segment's last 60 s. Their depth is chosen so
  that the whole body is inside the visible rows of every non-deep screen if such a
  depth exists, else of the widest screen.

## 5. Light (`src/render/pixel/light.rs`)

- `Light::at(hour)` interpolates the mockup's `TOD` table, copied as is (nine
  keyframes: night to 04:48, sunrise 06:48, day 09:30–15:30, sunset 18:36, dusk
  20:12, night from 21:48). It gives water colours, tint, shaft strength and night
  amount. `lit(color, y_mm)` applies tint plus depth haze to everything except
  glowing things.
- Night glows sit on up to 6 tube or fan corals per tank, chosen by the scene.
- The hour is local wall time (`libc::localtime_r`), taken from the same clock as
  the step index and **quantised to 3 minutes**, so all savers agree. A new light
  step whose colours differ rebuilds the backdrop and pushes one full frame; in
  steady day or night nothing is rebuilt.
- Light never enters the sim or its hash.
- `FISHLOCK_HOUR` and `render-png --hour H` force an hour for tests.

## 6. Rendering (`src/render/pixel/`)

### Art-resolution canvas

Each saver composes at **art-pixel resolution** (about 427×240 on an external,
233×146 on the laptop, 573×240 on the wide screen). Every frame:

1. Copy the backdrop into the canvas.
2. Draw moving things in order: whale, far fish (these two only where the backdrop's
   *near mask* is clear, so they pass behind rocks and wreck), jellyfish, plants,
   eels, anemones, turtle, fish, crab, tufts, bubbles, plankton, glows.
3. Compare with the previous canvas in 4×4 tiles. Join changed tiles into
   horizontal runs, then join equal runs vertically.
4. Scale up only those rects into the device framebuffer and return them as damage.

Damage is therefore exact by construction, and the `prev_dynamic` / `prev_plants`
bookkeeping goes away. Above `FULL_FRAME_RATIO` (40%) the full frame is pushed, as
today. Plants keep the 10 Hz tick.

`invalidate()` stays in the trait: the next draw pushes the full frame **whatever the
diff says**. The saver needs it after Expose/Map (picom loses the area under the
password box) and after display-off, where an unchanged canvas would otherwise
report no damage.

Far ridges follow the zones: two layers rising 20–65 mm above each non-deep zone's
floor, and two taller ones (up to 110 mm) inside each deep zone.

When the device size is not a whole number of art pixels, the last column or row
is cut off, as in v1.

### Continuity across screens

Art pixels differ slightly in mm between screens (1.39–1.48). So:

- Anything **that can appear on two screens at once** (whale, ridges, light
  shafts, dunes, rock texture, kelp stems) is computed from mm coordinates per art
  pixel, so it lines up on every screen.
- Small sprites (fish, corals, crab) are drawn in whole art pixels around an anchor
  in mm, as in v1.
- Set pieces never cross screens, so they use whole art pixels too.

### Files

| File | Content |
|---|---|
| `canvas.rs` | Art buffer, put / blend / glow, near mask, tile diff, upscale |
| `light.rs` | Keyframes, `lit`, quantised light step |
| `backdrop.rs` | Dithered water, waterline, light shafts, far ridges, terrain |
| `props.rs` | Wreck, temple, arch, chest, boulders, corals |
| `fish.rs` | Species tables → 4 swim frames built once at start, turn squash |
| `plants.rs` | Kelp, broad-leaf, tufts, anemone |
| `creatures.rs` | Jellyfish, eels, crab, turtle, whale, bubbles, plankton |
| `mod.rs` | `PixelRenderer`: draw order only |

`sprites.rs` is removed. The calibrate renderer is unchanged.

### Interface change

`Renderer::draw` also takes the hour, and the renderer rebuilds its own backdrop
when the segment or light step changes:

```rust
fn prepare(&mut self, world: &World, vp: &Viewport);
fn invalidate(&mut self);
fn draw(&mut self, state: &State, hour: f64, fb: &mut Framebuffer) -> Vec<RectPx>;
```

`State` carries the scene and its terrain, so the renderer needs nothing else.

## 7. Failure behaviour

- The locker path does not change: `fishlock-lock`, `exec xsecurelock`, saver
  respawn and idle rules stay as they are.
- Bad config → automatic placement plus a logged warning; never an exit.
- `localtime_r` failure → hour 12.
- No screens, or a zone too small for an item → that item is skipped. Generation
  never loops without a bound and never panics.

## 8. Testing

New fixtures: `wide-right` (wide + laptop on its right), `wide-left`, `row3`
(laptop + two externals side by side), `wide-only`. Existing: `docked`, `mobile`,
`tiny`. "All fixtures" below means these seven.

- **Layout:** expected mm rects per fixture; no overlaps; side neighbours share a
  floor; the docked profile is rejected for `row3` and for `wide-right`; the old
  top-level `[[screen]]` format still parses.
- **Scene, all fixtures × 50 seeds:** every set piece fully visible on one screen
  and not overlapping another; at least one set piece; crab and eels in at least 90%
  of seeds on `docked`, `wide-right` and `row3`; plants rooted in the
  ground; anglerfish and giant kelp only where allowed; populations within limits.
- **Sim:** the existing determinism, segment and cross-process tests; 1 h
  invariants (no fish inside `solid`, none outside the tank); no fish hidden for
  more than 15 s in a row; every fish inside its home region; fast-forward under 0.5 s
  on `row3` with the forced maximum population.
- **Render:** incremental frames equal full redraws, including across a light step
  and a segment change; damage covers every changed pixel; drawing after
  `invalidate()` with an unchanged state returns the full frame. Continuity: the same
  mm area drawn through two viewports with different art grids gives ridge heights
  and kelp centre lines within 1 art pixel, and equal colours before dithering.
- **Cost gates (release):** average changed-tile area over 10 s at most 8% on
  externals and 14% on the laptop (docked, noon and night, no visitor); compose +
  diff p99 at most 4 ms; backdrop build at most 100 ms on every fixture screen.
- **Snapshots:** docked at 12:00 and 23:00, `wide-right` at 12:00.
- **By eye:** `render-png` of all fixtures at noon, sunset and night, checked
  before each stage ships.

Standing rule: tests and offscreen renders run freely. Anything that locks or takes
over the displays needs the user's go-ahead. That includes the final check on the
real DisplayLink screens (CPU of `DisplayLinkManager` before and after).

## 9. Delivery

Four stages. Each one is tested, committed and installed on its own, and each leaves
a working lock screen.

1. **Layouts:** profiles, automatic placement, fixtures, `fishlock monitors`
   output. Fixes the laptop-beside-wide bug with today's graphics.
2. **Scenery:** canvas + tile diff, light, terrain, backdrop, set pieces, corals.
   v1 fish and plants keep their looks on the new canvas, but their avoidance,
   confinement, roots and bubbles move from `world.floor` to `Terrain` in this stage.
3. **Life:** new fish, schools and population, plants, anemones, crab, eels,
   bubbles, sim changes.
4. **Magic:** jellyfish, glows, plankton, anglerfish light, whale and turtle.

Installing means replacing `~/.cargo/bin/fishlock`. The previous binary is kept as
`fishlock.prev` for rollback.

## Out of scope

- Vector renderer and `bench`.
- Real sunrise/sunset by location, weather, seasons.
- Reacting to input, sound, Wayland, animated wallpaper.
- Settings for individual creatures or props.
