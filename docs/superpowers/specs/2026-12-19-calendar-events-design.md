# fishlock — calendar events (surprises, batch 1)

Date: 2026-12-19
Status: design approved by the user in chat; spec review approved (2 rounds); awaiting the user's read
Extends `2026-11-06-fishlock-design.md` and `2026-12-17-rich-tank-design.md`. Anything not changed here still holds.

## Goal

Make the tank feel alive by doing special things on special days, without telling the user.
The user liked finding the garden eels, the crab and the whale by chance; these events work
the same way: small, unannounced, noticed only by someone looking.

This is batch 1 of 3. The user picked 22 ideas on 2026-12-19:

| Batch | Ideas | Spec |
|---|---|---|
| 1. Calendar (this spec) | Advent and Santa hat, full moon and coral spawning, New Year fireworks, birthday heart, 11:11 | this file |
| 2. Hidden residents | Flounder, octopus, starfish, seahorses, chest lid, hermit crab, cleaner station, baby fish, wreck ghost light, bubble ring | later |
| 3. Rare visitors | Manta, dolphins, shark and bait ball, swordfish dash, boat shadow and anchor, message in a bottle, diver | later |

Rarity rule for all batches (user's choice, "tiered"): each lock has a few things to find, never all
of them. Batches 2 and 3 apply it; batch 1 is driven by the date.

## Decisions

| Topic | Decision |
|---|---|
| Where events come from | A pure calendar module builds each segment's event schedule when its scene is built, like `Scene::visits` |
| Clock input | The saver passes the local UTC offset, measured once at start, into the sim. The sim never reads a clock |
| Drawing | Everything except the heart is drawn as a pure function of the schedule and the step: no new sim state |
| Heart | The only event that moves fish. The schedule fixes only its time; placement and fish are chosen in the sim when it starts, kept in `State` and hashed |
| Birthdays | Local file `~/.config/fishlock/dates.toml`, never in git. No names on screen |
| Advent | One bauble per day from Dec 1, 24 by Dec 24, kept to Dec 26; Santa hat Dec 24–26 |
| New Year | Bursts all of Jan 1, a big show 00:00–00:05 |
| Cost gate | The 8% / 14% damage gates run with no events, as today. Event cost is measured and recorded, not gated |
| Lock path | `fishlock-lock` and xsecurelock are unchanged: the saver already has the lock's epoch |

## 1. Local clock (`src/calendar/clock.rs`)

```rust
pub struct LocalClock {
    /// Unix ns of the lock (FISHLOCK_EPOCH): step 0.
    pub epoch_ns: u64,
    /// Seconds east of UTC, measured once by the saver at start (tm_gmtoff of localtime_r at epoch).
    pub utc_offset: i64,
    /// From dates.toml; empty when the file is missing or bad.
    pub birthdays: Vec<MonthDay>,
}
```

- Built outside the sim (in `daylight.rs`, which already calls `localtime_r`) and handed to
  `Sim::new`. When the epoch is 0 (`smoke`, `preview` without `fishlock-lock`), the offset is
  measured at the current time instead, since 1970's offset can differ by an hour. All savers of one lock read the same epoch, TZ and file, so they agree.
- `LocalClock::none()` means "no events". Tests, `state-hash` and `render-png` use it unless told
  otherwise, so existing hashes and snapshots stay as they are.
- Local wall time of step `s` = `epoch_ns / 1e9 + utc_offset + s / 30`, converted to a civil date
  with integer math (days-from-civil), no libc in the sim.
- The offset is fixed for the whole lock. A DST change during a lock shifts events by an hour until
  the next lock. Accepted; listed under Known landmines.
- `localtime_r` failure: offset 0 and no birthdays. Events then follow UTC; nothing exits.

### Overrides (tests and checks)

- `FISHLOCK_NOW=2026-12-24T21:00` sets the local wall time of step 0. Events follow it; the light
  follows it too unless `FISHLOCK_HOUR` is set. Bad values are ignored with a warning.
- `render-png --now 2026-12-24T21:00` does the same offscreen (and uses `dates.toml` only with
  `--dates PATH`, so renders do not depend on the user's private file). With `--now` the light
  follows that time unless `--hour` is given; without `--now`, `--hour` keeps its default of 12.
- `state-hash --now ...` likewise.
- `FISHLOCK_DATES` sets the path of the dates file (like `FISHLOCK_CONFIG`).

### `dates.toml`

```toml
[[birthday]]
date = "03-14"        # MM-DD, required
name = "..."          # optional, for the user's own reference; never drawn, never logged
```

Missing file: no birthdays, no message. Unparsable file or a bad entry: one warning line, the bad
entries are skipped, the rest are used. Feb 29 birthdays fall on Feb 28 in other years.

## 2. Schedule (`src/calendar/schedule.rs`)

`schedule(clock, world, terrain, scene, plants, scene_seed, segment) -> Events`, called from
`new_scene` **after** `place_plants`, `population::spawn` and `bottom::spawn` (advent needs the kelp in
`state.plants`), and before `Scene` is wrapped in its `Arc`: the scene is built mutable, plants and
fish spawn from it, `scene.events` is set, then it is wrapped. Pure function. Its RNG lane is new
and unique (the lane test covers it). Stored in `Scene::events` and added to `Scene::hash_into`,
so two dates give two hashes. **Empty events write nothing to the hash** (no length, no tag), so an
event-free date gives exactly today's hashes and snapshots.

```rust
pub struct Events {
    pub advent: Option<Advent>,        // which plant, how many baubles, star or not
    pub hat: bool,                     // crab wears the Santa hat
    pub moon: f64,                     // 0..1 extra moonlight, constant for the segment
    pub spawns: Vec<Window>,           // coral spawning episodes
    pub bursts: Vec<Burst>,            // firework bursts: step, vent x, palette seed
    pub heart: Option<Window>,         // gather start .. hold end; the rest is decided in the sim
    pub elevens: Vec<Window>,          // 11:11 and 23:11 minutes inside this segment
}
/// Steps local to the segment (0..SEGMENT_STEPS), like `Visit::start_step`. End exclusive.
pub struct Window { pub start_step: u64, pub end_step: u64 }
```

A segment can cross midnight: every rule below is evaluated per step window, using the local time
of that step, not of the segment start. Date-wide items (advent count, hat, moon) use the local
date at the segment's start.

## 3. The events

### 3.1 Advent and Santa hat

- Active from Dec 1 to Dec 26 (local date). Baubles = day of month for Dec 1–24, 24 on Dec 25–26.
  Star on top Dec 24–26. Every year.
- The tree is the tallest `Kelp` or `GiantKelp` rooted on the screen with the largest visible
  area; if that screen has none, the tallest anywhere. No kelp at all: no advent this segment.
- Baubles hang along the stem from 25% to 95% of its height, evenly spaced, alternating sides,
  colours cycling red, gold, silver. They follow the kelp's sway: the renderer places each one on
  the stem curve it already draws. 1–2 art pixels each.
- At night they glow, through the existing glow code (`glow.rs`), weighted by the light's night
  amount. By day they are plain coloured pixels.
- Santa hat on the crab Dec 24–26 (red, white tip, 3–4 art pixels). No crab in the scene: no hat.

### 3.2 Full moon and coral spawning

- Moon age from a fixed reference new moon (2000-01-06 18:14 UTC) and the synodic month
  (29.530588853 days). Pure function of the step's UTC time.
- **Moonlight:** when the moon's age is within ±1 day of full at the segment's start, `moon` = 1,
  else 0. `Light::at(hour, moon)`: at night (weighted by night amount) the light shafts turn silver
  and get stronger and the water a little brighter. The backdrop already rebuilds on a segment
  change, so a constant per segment costs nothing extra. Exact colours are tuned on renders.
- **Coral spawning:** on the 3rd, 4th and 5th local dates after the local date of the full moon
  instant, between 20:00 and 24:00 local. Each segment overlapping that window has a 50% chance of
  one episode of 3 minutes, starting at a random step inside the window (and inside the segment,
  ending by its end). If less than 3 minutes of the window fall inside the segment, that segment
  gets no episode. Pink and white egg dots (1 art pixel) leave the corals, rise slowly with a
  slight wobble and fade near the surface. Positions are a pure function of (episode, egg index,
  step). At most 120 eggs on screen across the tank.

### 3.3 New Year fireworks

- **Jan 1, all day:** a burst every 3–6 min (random gaps), from a random vent (`Scene::vents`).
- **00:00–00:05 Jan 1:** every vent bursts every 1.5 s (± jitter), so a lock that spans midnight
  gets a show.
- A burst lasts about 6 s: a bright bubble shoots up from the vent to a random height (40–70% of
  the water column above it, kept inside the visible rows of the screen showing the vent), then
  20–30 particles spread in a circle, sink a little and fade. Colours from a small festive palette
  (gold, pink, cyan, green, white). Self-lit: not tinted by the light.
- No vent: no fireworks.

### 3.4 Birthday heart

- On a local date in `dates.toml`, each segment gets one heart window at a random time (gather
  start never in the first 20 s; hold end at least 30 s before the segment ends). Several lock
  segments in a day give "a few times that day".
- The schedule fixes only the window. Everything else is decided **in the sim at gather start**,
  from the fish positions at that step, and stored in a new `State::heart: Option<HeartRun>`
  (centre, width, and the list of (fish index, outline point) pairs). It gets a line in
  `State::hash` (None writes nothing, as `crab` does) and in `every_field_of_the_state_is_in_the_hash`,
  and is cleared when the hold ends. The renderer reads it too: during the hold the participants'
  tails beat slowly and their facing stays put.
- **Who:** the schooling species (tetra or silver) with more fish in the tank. Participants are the
  fish of that species within reach of their point, at most 30, nearest first. Reach is per fish,
  with a margin for slowing down and going round rock: 0.7 × 4 × its cruise × 6 s (about 230 mm for
  a tetra). Fewer than 12: no heart this window (`State::heart` stays None).
- **Where:** a heart curve, 90 mm wide (shrunk to fit with a 15 mm margin), fully inside one
  screen's visible area and inside every participant's home; every outline point open water
  (`Water` table, not `solid`). Candidates: a 7 × 5 grid of centres on each screen. Pick the one with
  the most fish of that species within reach; ties go to the larger screen. No valid centre: no heart.
- **Points:** spaced evenly along the curve, one per participant, assigned once at gather start by
  angle round the participants' centre (so paths do not cross) and never reassigned.
- **Motion:** participants leave the normal rules for the run: no schooling, separation or
  wander, no speed floor, no climb cap.
  - **Gather, 6 s:** each fish steers to its point, at up to 4 × its cruise speed (about
    54 mm/s for a tetra, so the reach is about 300 mm). It slows on arrival.
  - **Hold, 5 s:** each fish sits on its point with a wobble of at most 1 mm and keeps its facing.
  - **Scatter:** the run ends and normal movement resumes, each fish starting at cruise speed away
    from the centre.
  - Terrain, `solid` and home limits still apply. A fish that is late just arrives late.
- Reach (0.7) and the 12-fish minimum are the knobs to tune if the "hearts form" target misses.
- At 90 mm wide the outline is about 300 mm long: 12–30 tetras (about 21 mm long) put a fish every
  10–25 mm, enough to read as a heart. Checked on renders in stage 3 before tuning anything else.
- Fast-forward with a heart must stay inside the 0.5 s gate.

### 3.5 11:11

- Every local 11:11:00–11:11:59 and 23:11:00–23:11:59.
- Each set piece in the scene shows one small detail for that minute: temple doorway glows, wreck
  porthole lights up, chest lid opens a crack with a gold glint, arch moss sparkles. Drawn from the
  schedule and the step only.

## 4. Rendering

- `Renderer::draw` keeps its signature; the events reach the renderer through `state.scene.events`.
- Moonlight: `Light::at(hour, moon)`. The renderer's light cache (today keyed on the hour's bits in
  `render/pixel/mod.rs`) is keyed on (hour, moon), so a segment change that flips the moon rebuilds
  the light and backdrop.
- 11:11 details: set pieces live in the static backdrop, so each detail is overdrawn on the dynamic
  canvas from the piece's art-space geometry in `render/pixel/props/{temple,wreck,chest,arch}.rs`
  (exposed for this). The chest overlay is written so batch 2's chest lid can reuse it.
- New file `src/render/pixel/events.rs` draws baubles, star, hat, eggs, fireworks and 11:11
  details. Draw order: baubles and star with the plants, hat with the crab, eggs after plankton,
  fireworks and 11:11 glints last (self-lit, over everything but the glows).
- Incremental frames must still equal full redraws, as today.

## 5. Failure behaviour

- No event can stop the saver: a missing kelp, crab, vent, school or room just skips that event.
- Bad `dates.toml` or `FISHLOCK_NOW`: warning, ignored. The lock path does not change.

## 6. Testing

- **Clock:** civil date conversion against known dates (including Dec 31 → Jan 1 and Feb 29);
  segment crossing midnight gets the right date per step; `LocalClock::none()` gives an empty
  schedule.
- **Moon:** computed full moons within 12 h of a published table for 2025–2027, the table copied
  into the test with its source in a comment.
- **Advent:** bauble count per date (Nov 30 → none, Dec 1 → 1, Dec 19 → 19, Dec 24–26 → 24, Dec 27 →
  none); hat only Dec 24–26; the tree is a kelp on the largest screen when one exists (all fixtures ×
  50 seeds).
- **Fireworks:** Jan 1 schedules gaps of 3–6 min; 00:00–00:05 bursts at every vent; every particle
  stays inside the tank.
- **Heart:** all fixtures × 50 seeds on a birthday: whenever `State::heart` is set, every outline
  point is open water on one screen and inside every participant's home; at the end of gather at
  least 80% of participants are within 3 mm of their point; through the hold they stay within 1 mm;
  `State::heart` is None after the hold. Hearts form in at least 80% of seeds on `docked` and `row3`.
- **Determinism:** `state-hash --now` equal across processes; two different dates give different
  hashes; an event-free date gives today's hash.
- **Render:** incremental equals full redraw on an event day; snapshots unchanged (no events).
- **Cost (release, recorded not gated):** damage on Dec 24 night, Jan 1 00:02, a spawning episode
  and a heart, written to FACTS.md.
- **By eye:** `render-png --now` for Dec 19 day and night, Dec 24 night, Jan 1 00:02, a spawning
  night, a birthday mid-heart, 11:11. The user sees the renders before each install.

## 7. Delivery

Three stages, each tested, committed and installed with `scripts/install.sh`:

1. **Calendar core, advent and hat** (target Dec 22): `LocalClock`, overrides, schedule, `dates.toml`
   parsing, baubles, star, hat.
2. **New Year** (target Dec 30): fireworks.
3. **Moon, spawning, birthday heart, 11:11.**

Standing rule: tests and offscreen renders run freely; anything that locks or takes over the
displays needs the user's go-ahead.

## Known landmines (new)

- The UTC offset is measured once per lock: a DST change during a lock shifts events by an hour
  until the next lock.
- `render-png` ignores the user's `dates.toml` unless `--dates` is given; a missing heart in a render
  is not a bug.

## Out of scope

- Batches 2 and 3 (own specs).
- State that persists across locks (growing coral, lock counters).
- Real sky (moon disc, stars), weather, other holidays.
