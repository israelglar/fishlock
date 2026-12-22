# Rare visitors (surprises, batch 3) — plan index

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. One phase per orchestrator run
> (`scripts/orchestrator-prompt.md`). Phase 00 is a spec phase: it writes the spec and the phase table below.

**Goal:** more things that pass through the tank now and then, like the whale and the turtle Israel was delighted to
catch. Batch 3 of the surprises Israel picked on 2026-12-19 (batch 1 = calendar events, batch 2 = hidden residents;
their specs are in `docs/superpowers/specs/`). Visitors today: `src/sim/visitors.rs` (`Scene::visits`, pure function of
the schedule, whale or turtle every 4–8 min) and `src/render/pixel/{whale,turtle}.rs`.

## What Israel already decided (2026-12-19, in chat; do not ask again)

He picked all of these (numbers from the chat):

| # | Visitor | What he was promised |
|---|---|---|
| 6 | Manta ray | A slow glide, wingtips flapping |
| 7 | Dolphin pod | Dive from the surface, loop, and go back up with bubble trails |
| 8 | Shark | Far behind the rocks (behind the near mask, like the whale). Fish bunch into a tight bait ball; the pufferfish puffs up |
| 9 | Swordfish | A dash across in under a second: blink and you miss it |
| 10 | Boat shadow | A dark shape passing on the surface, light shafts dimmed under it; sometimes it drops an anchor on a chain and pulls it back up later |
| 11 | Message in a bottle | Sinks slowly from the surface and lies on the floor for the rest of the segment |
| 12 | Tiny diver | Swims to the chest, opens it, gold glints, swims off. Very rare |

**Rarity ("tiered", his choice):** visitors share the existing slots (first visit 20–90 s into a segment, then one
every 4–8 min). Whale and turtle stay the common ones; manta, dolphins and the boat are medium; shark and bottle
medium-rare; diver and swordfish about 1 lock in 20. Every visitor must make sense for the tank's shape (wide enough,
deep enough, a chest for the diver, a surface on screen for the boat and dolphins), else it is not drawn for that slot.

**Constraints:** everything in `README.md` "Known landmines" and the earlier specs: determinism across savers, unique RNG
lanes, `State::hash` for any new sim state (prefer pure functions of the schedule, as `visitors.rs` does), visitors are
already allowed past the 8% damage gate (gates run without visitors) but must stay inside the frame-time gate, fast-forward
< 0.5 s, anything that must be seen must not hide behind bezels (docked hides ~124 mm between screens). Pixel art must
match the existing tank (mockup `docs/superpowers/mockups/2026-12-17-rich-tank.html`, and `whale.rs`/`turtle.rs`). No
mockup exists for these visitors: design them in the existing style, render with `render-png --visitor ...` (extend it
for the new kinds) and judge them yourself by opening the PNGs.

| Phase | File | What | Installs? |
|---|---|---|---|
| 00 | `00-spec.md` | spec + phase table | no |
| 01 | `01-scheme-manta-swordfish-bottle.md` | the rarity scheme (second roll, `Detail`, fit, `--visitor`, listing, gates) + manta, swordfish, bottle; written at the start of the phase | no |
| 02 | `02-boat-dolphins.md` | boat with its shade and anchor, dolphin pod; written at the start of the phase | no |
| 04 | `04-resident-cost-gate.md` | the cost gate judges a resident only where it draws, and covers all ten (see below) | yes |
| 03 | `03-shark-diver.md` | shark with the bait ball and the puffer, tiny diver; written at the start of the phase | yes |
| 05 | `05-quiet-tank-cost.md` | the quiet tank itself stays under 8% in every scene (see below) | yes |

Spec: `docs/superpowers/specs/2026-12-19-rare-visitors-design.md` (§8 has the phase split). Each phase file is written at
the start of its own phase. From phase 04 on the engine installs after every phase; agents still never run `scripts/install.sh`.

## The cost gates (Israel decided on 2026-12-22; do not ask again)

Background: FACTS "The quiet tank alone passes the 8% limit". Limits stay 8% on an external and 14% on the laptop.

- **Phase 04:** `drawn_residents_stay_inside_the_cost_gates` judges the mean damage of a forced resident only on the screen where that resident draws.
  Frame time and the full-frame check stay on every screen. The flounder, octopus and hermit join `DRAWN`; they need seeds past 10. What a resident adds to
  the quiet tank on its own screen must still be seen by the gate: a resident that becomes expensive has to fail it. Tests only, no change to what is drawn.
- **Phase 05:** the quiet tank's own excess (`Mode::Off`: docked seeds 8, 10, 20, 23 at 8.08-8.52%) is a fault of the tank. Find what causes it (FACTS says kelp and
  fish dominate), bring every scene of seeds 1-40 under the limit with the smallest visible change, look at before and after, and widen
  `damage_and_draw_time_stay_inside_the_cost_gates` to cover the worst of those scenes. The gate must stay about as fast as it is.
  Pinned hashes and snapshots may change on purpose there.

**Progress:** `docs/superpowers/progress/2026-12-19-rare-visitors.md`.

## From phase 01 (later phases need this)

- `RARE_LANE` is `0xF15B_0020`, not the spec's `0015`: with `0015` seed 7's sixth slot rolls a bottle, which breaks the
  pinned state hashes. Keep it, and the cuts.
- The spec's seed list (§8) belongs to the old lane. Docked, segment 0, as seed/slot, from the roll alone (repeats and fit
  can drop some): dolphins 0/0 14/2 15/0, boat 1/1 3/0 3/2, shark 2/2 21/2 32/1, diver 24/0 35/2 43/2.
- A new kind goes in `rare_kind`, `rare_visit`, `VisitorKind::ALL` and `render/pixel/visitors/mod.rs`, and changes the
  scenes that roll it: recheck the seeds that tests rely on.
- `Visit::moving_steps` (`steps` without lying still) decides whether a rare visit ends in time and feeds the `residents`
  line; a new `Detail` needs its arm there.
- `forced` takes `&Scene`, returns `Option` and always goes left to right; `Sim::with_forced_visit` places the visit
  before advancing.
- The bottle's free floor is `FloorPlan::reserve_scene` plus `open_ground` and a vent check (`sim/visitors/place.rs`).
  The anchor's "40 mm from a lying bottle" rule can build on it.

## From phase 02 (phase 03 needs this)

- Rolls 0.09-0.18 are dolphins, 0.18-0.27 the boat. `VisitorKind` order is hashed (`kind as u64`): add shark and diver
  after `Dolphins`. `Scene::hash_into` uses detail tags up to 3 (bottle, boat, dolphins).
- A rare visit now draws three rolls from its slot's `DETAIL_LANE` stream, always all three (the bottle uses the first), and
  `rare_visit` gets the visits of earlier slots. The boat's anchor keeps 40 mm from an earlier bottle.
- `visitor_at` is None for bottle, boat and dolphins; the tests' `crosses` helper means "swims straight across".
- `flounder::puff` is the shared sand puff. `Canvas::shade_far` and `PixelRenderer::unlit` are the boat's shade.

## From phase 04 (phase 05 needs this)

- The resident gate runs all ten kinds, the first three of seeds 1..=20 that hold each, with start steps derived from the
  plans. A resident is held to 8% / 14% and `ADDED_MAX` (0.5 points) only on a screen where its pixels differ.
- `the_resident_gate_fails_something_as_expensive_as_the_fish` needs the fish to add over 1 point on every screen and
  docked seed 1 (noon, step 5370) to stay under the mean limits; today they add 2.35-3.63.
- The whole `cost` binary took 125 s at a load of about 4.8. That is the speed phase 05 is to keep.

## From phase 03 (phase 05 needs this)

- All rare kinds are in; `Scene::hash_into` uses detail tags up to 4 (diver).
- The shark is the only visitor that moves the fish. A test or cost run without visitors must clear `scene.visits` at the
  segment's first step and then `advance_to`, as `tests/cost.rs` now does; its seed 2 numbers changed a little for that reason.
- `BAIT_PULL` is 3.0 and `BAIT_PACK` 0.25 (the phase file says 0.5, a clump in the real sim). The test keeps the ball's mean
  distance between 8 and 15 mm: if phase 05 changes the fish's steering, check it again.
- The diver's lid has its own function, `elevens::chest_lid_wide`; `chest_lid` stays for 11:11 and the residents.

## From phase 05 (later plans need this)

- Fish and vent bubbles are drawn at 15 Hz (`lag` in `render/pixel/mod.rs`); the sim stays at 30 Hz, which is what the
  rich-tank spec's "Movement stays at 30 Hz" now means. A new renderer of fish must use the same lag for place and swim frame.
- The worst quiet window of docked seeds 1-40 is 7.63% (seed 16, step 21247, right external). `WORST_QUIET` in
  `tests/cost.rs` gates eight such windows; `record_quiet_tank_sweep` checks every window. Run the sweep after any change
  to what the quiet tank draws or how its fish move: the gate's fixed windows move with the sim.
- The `Mode::Off` pins in `mode_off_is_the_old_tank` are now this phase's pixels; the state hashes did not change.

## Ground rules (every task)

- **Displays:** free to run: `cargo build|test`, `render-png`, `state-hash`, `monitors`, `smoke`. **Never** run
  `fishlock preview`, `fishlock calibrate`, `fishlock-lock`, `xsecurelock`, `xset dpms`, or map a window.
- **Live lock path:** never touch `~/.config/i3`, `~/.local/bin/fishlock-lock`, `~/.config/fishlock/*` or xss-lock.
  Install only with `scripts/install.sh`, where a phase says so.
- **Determinism** (`world`, `layout`, `terrain`, `sim/**`, `calendar/**`): no `HashMap`/`HashSet`, threads, clock reads,
  env reads or `rand`; RNG only `crate::rng::Rng` with a unique `*_LANE` constant (a test scans for duplicates).
  `daylight.rs` is the only place that calls `localtime_r` or reads `FISHLOCK_NOW`.
- **No panics, no unbounded loops** in anything the saver runs.
- **Calendar events stay as they are:** with `LocalClock::none()` the calendar adds nothing; the calendar tests and
  hashes from the calendar plan keep passing. This batch changes ordinary scenes on purpose.
- **TDD:** failing test → run it red → implement → green → commit. `cargo test` green before every commit (about a
  minute). Never weaken a test to pass.
- **Snapshots:** re-bless (`UPDATE_SNAPSHOTS=1 cargo test --test snapshot`) only in a task that changes pixels on
  purpose, after opening the renders yourself, in the same commit. Never bless unseen.
- **Commits:** Conventional Commits, English, on `master`, no `Co-Authored-By`. Push after each phase
  (`GH_TOKEN=$(gh auth token -u israelglar) git push`).
- **Match the code around you:** small files, doc comments that say why, tests in the same file.
