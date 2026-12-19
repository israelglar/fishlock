# Phase 02 — Shared chest overlay, chest lid, bubble ring

Spec sections: 2.5 (chest lid), 2.10 (bubble ring), 3.1 (draw order), 3.2 (shared chest overlay), 3.4 (render rules),
5 (cost), 7 (render tests), 8. Read `00-index.md` ground rules and "Phase 01 deviations" first. Phase 01 built the picker
and every plan: `Lid { piece, burps }` and `Ring { vent, rings }` already exist in `Scene::residents`, with their windows.
This phase only draws them. No sim state, no placement change, no hash change.

Result: now and then (every 5-12 minutes) the chest's lid lifts one row, then two, shows a dark crack, lets one big
bubble out of it and drops shut within 1.8 s; the bubble rises like the vent bubbles until it pops under the surface or
at the top of the chest's screen. Every 3-8 minutes a vent blows a ring: a flat oval outline that rises at 25 mm/s,
widens from 6 to 10 cells and sways a cell either way. During an 11:11 minute the calendar's lid wins and the burp is
not drawn. Before any of that, the 11:11 lid code is split into a shared overlay with a byte-identical 11:11.

## Measured before writing this plan

- HEAD `ae99038`; `~/.cargo/bin/fishlock` equals `target/release/fishlock` (the phase 01 install). Copied to
  `/tmp/fishlock-p02/fishlock.before`: the "before" binary for task 1's `cmp`.
- `fishlock residents --fixture docked --seed S --resident lid --resident ring` (seconds from the segment start):
  seed 1 `lid piece 2 burps 383.6-396.6 948.1-961.1 1492.2-1505.2`, `ring vent 1 rings 492.5-504.5 930.4-942.4
  1123.0-1135.0 1497.1-1509.1`; seed 2 lid 529.5, ring 390.4; seed 3 (also a starfish) lid 348.3, ring 346.2.
  Every docked seed 1-6 holds a lid when forced (lid eligibility is 100% on docked: every scene has a chest).
- Seed 7 (the snapshot seed) picks no lid or ring on docked or wide-right (docked: starfish, cleaner, ghost;
  wide-right: octopus, hermit, ghost), and no window starts before 20 s + 180 s anyway: **`tests/snapshots/pixel.txt`
  must not change in this phase.** A change there is a bug.
- 11:11 renders: `render-png --fixture docked --seed S --now 2026-06-15T11:11 --secs 20` differs from the same at
  `11:20` on screens 0 and 2 for every seed 1-6, so these renders show the 11:11 chest/porthole/doorway details and the
  `cmp` in task 1 can fail.
- Code facts: `elevens::crack(ax, ay, flip)` hardcodes `LID_OPEN = 2`; `chest::lid(open, put)` gives the lid's local
  cells raised by `open` rows (22 columns, 7 rows, 5 at the gold edges), so the crack has 22 cells per raised row.
  Sim bubbles: `RISE_BASE = 30 mm/s`, `RISE_PER_SIZE = 7.5 mm/s` (size 3: 52.5 mm/s), `POP_DEPTH = 12 mm`, all private in
  `src/sim/step.rs`; `step` is a private module of `sim`. `creatures::bubbles` draws a size-3 bubble as an 8-cell 4 x 4
  ring with a white middle cell, its top-left at the bubble's position, colour `mix(water(t), [235, 250, 255], 0.62)`.
  `Frame::oy` is the top of the screen's visible area in mm; `Env::sees` checks x only (the ghost landmine).

## Decisions taken in this phase (also in `00-index.md`, task 5)

- **Ring shape:** a 3-row outline (far arc on top, fainter; one cell each side on the middle row; near arc below), not
  "2 tall": with 2 rows there is no hole and it reads as a bar or an arch. Widths 6, 8, 10 (even, so it stays centred),
  stepping at a third and two thirds of its rise. Its rise is the shorter of "to the pop height" and "12 s at 25 mm/s".
- **Ring start:** 2 mm above the vent's ground, as the vent's own bubbles. A chest vent's ring starts there too (over
  the chest's body, like the chest's bubbles); floor vents are preferred by the picker anyway.
- **Pop height** (ring and lid bubble): `max(surface + POP_DEPTH, top of this screen's visible area + the sprite)`, so
  the sprite pops whole instead of sliding under the screen's top edge. Both draw only on the screen whose canvas
  holds the anchor's ground row (vent or chest), so the screen above never shows them.
- **Lid bubble:** the 4 x 4 size-3 sprite of the vent bubbles (`creatures::bubble_cells`, split out of `bubbles` with no
  pixel change), starting with its bottom row on the crack's middle cell (crack at 2 rows open), rising at the size-3
  speed with the ring's sway (±1 cell, 0.7 Hz): `residents::sway`.
- **Walls:** sim bubbles also pop inside a cliff wall (`terrain.solid`); the lid bubble and the ring do not check.
  Pieces keep 45 mm from cliffs (`CLIFF_CLEAR` >= `WALL_MAX`) and floor vents stand on free floor; a wall
  overhanging a vent's column is not checked (not measured; rare if ever). Look for it in the task 5 renders.
- **The bubble's start:** its bottom row starts on the crack, drawn after the lid, so for about 0.2 s it lies over the
  raised lid's wood (it squeezes out). Judged by eye in task 5; the alternative is to start it above the raised lid.
- **11:11:** during an 11:11 window neither the burp's lid nor its bubble is drawn (spec 3.1). The ring is not a piece
  detail and is drawn during 11:11.

## Files

| File | Responsibility |
|---|---|
| Modify `src/render/pixel/elevens.rs` | `chest_lid` (shared overlay), `crack(.., open)`, crack-size test |
| Modify `src/render/pixel/creatures.rs` | `bubble_colour`, `bubble_cells` split out of `bubbles` |
| Modify `src/sim/step.rs`, `src/sim/mod.rs` | `RISE_BASE`, `RISE_PER_SIZE`, `POP_DEPTH` become `pub(crate)`, re-exported from `sim` |
| Create `src/render/pixel/residents/lid.rs` | `open`, `bubble_secs`, `draw`, `bubble` |
| Create `src/render/pixel/residents/ring.rs` | `width`, `cells`, `at`, `draw` |
| Modify `src/render/pixel/residents/mod.rs` | `mod lid; mod ring;`, `sway`, lid in `after_details`, new `after_bubbles` |
| Modify `src/render/pixel/mod.rs` | `residents::after_bubbles` right after `creatures::bubbles` |
| Modify `src/render/pixel/residents/tests.rs` | `incremental_equals_full_with` (any sim factory), `pub(super)` |
| Create `src/render/pixel/residents/lid_ring_tests.rs` | render tests for the lid and the ring |
| Modify `tests/cost.rs` | `DRAWN` list with `Lid` and `Ring`, their cases |
| Modify `README.md`, `00-index.md`, progress, `FACTS.md` | docs (task 5) |

## Numbers

```rust
// src/render/pixel/residents/mod.rs
const SWAY_HZ: f64 = 0.7;                 // ±1 cell, ring and lid bubble
// src/render/pixel/residents/lid.rs
const CRACK_DARK: u32 = 0x1a1008; const CRACK_A: f32 = 0.8;
const OPEN: [(u64, i32); 4] = [(0, 1), (9, 2), (45, 1), (54, 0)];   // steps into the burp -> rows raised
const BUBBLE_STEP: u64 = 24;              // 0.8 s
const BUBBLE_SIZE: u8 = 3; const BUBBLE_OPEN: i32 = 2; const BUBBLE_ROWS: i32 = 4;
// src/render/pixel/residents/ring.rs
const RISE: f64 = 25.0;                   // mm/s
const W0: i32 = 6; const W1: i32 = 10; const ROWS: i32 = 3;
const START_UP: f64 = 2.0;                // mm above the vent's ground
const NEAR: f64 = 0.62; const FAR: f64 = 0.35;   // how far each arc is mixed towards white
```

Tuning on renders (task 5) may change only these numbers and the ring's `cells`; record any change as a deviation.

---

### Task 0: Commit this plan

- [ ] `git add docs/superpowers/plans/2026-12-19-hidden-residents/02-lid-ring.md docs/superpowers/progress/2026-12-19-hidden-residents.md`
  and commit `docs: hidden residents plan, phase 02`. The gate in task 5 diffs from this commit
  (`git log -1 --format=%H --grep '^docs: hidden residents plan, phase 02$'`).
- [ ] `/tmp/fishlock-p02/fishlock.before` exists and `cmp`s equal to `~/.cargo/bin/fishlock` (else copy the installed
  binary there now, before any code change).

### Task 1: Shared chest overlay and bubble sprite (refactor, no pixel change)

**Files:** `src/render/pixel/elevens.rs`, `src/render/pixel/creatures.rs`, `src/sim/step.rs`, `src/sim/mod.rs`.

- [ ] **Step 1: failing test** in `elevens.rs`'s `mod tests`:

```rust
    /// Every raised row of the lid leaves one closed-lid cell per column (22 columns) open; shut, there is no crack.
    #[test]
    fn the_crack_is_one_row_of_the_closed_lid_per_raised_row() {
        let n = |open| crack(0, 0, false, open).len();
        assert_eq!((n(0), n(1), n(2)), (0, 22, 44));
        assert_eq!(crack(10, 50, true, 1).len(), 22);
    }
```

  Run `cargo test --lib the_crack_is_one_row` → fails to compile (`crack` takes 3 arguments).

- [ ] **Step 2: the shared overlay.** In `elevens.rs`: import `Rgb` (`use super::light::{hex, Rgb};`), give `crack` an
  `open` argument and add `chest_lid`; `details` and `halos` call them with `LID_OPEN`:

```rust
/// The chest's crack in canvas cells: the closed lid's cells that the lid raised by `open` rows leaves open, left to
/// right. Empty when the lid is shut.
pub(super) fn crack(ax: i32, ay: i32, flip: bool, open: i32) -> Vec<(i32, i32)> {
    let mut raised = BTreeSet::new();
    chest::lid(open, &mut |x, y, _| {
        raised.insert((x, y));
    });
    let mut out = Vec::new();
    chest::lid(0, &mut |x, y, _| {
        if !raised.contains(&(x, y)) {
            out.push(place(ax, ay, flip, (x, y)));
        }
    });
    out.sort();
    out
}

/// The chest's lid raised by `open` rows, lit like the pen (the cell's own depth, no extra haze), with `light`'s colour
/// blended into the crack it leaves: 11:11's warm light, or a hidden resident's dark. Shared, so both draw one lid.
pub(super) fn chest_lid(c: &mut Canvas, e: &Env, p: &Piece, open: i32, light: (Rgb, f32)) {
    let (ax, ay) = anchor(e.f, e.terrain, p);
    chest::lid(open, &mut |x, y, col| {
        let (cx, cy) = place(ax, ay, p.flip, (x, y));
        c.put(cx, cy, e.light.lit(hex(col), e.f.t(e.f.row_y(cy)), 0.0));
    });
    for (cx, cy) in crack(ax, ay, p.flip, open) {
        c.blend(cx, cy, light.0, light.1);
    }
}
```

  In `details`, the `PieceKind::Chest` arm becomes `PieceKind::Chest => chest_lid(c, e, p, LID_OPEN, (hex(CRACK), CRACK_A)),`.
  In `halos`, `crack(ax, ay, p.flip)` becomes `crack(ax, ay, p.flip, LID_OPEN)`. The glint stays in `halos` (the burp has
  none).

- [ ] **Step 3: the bubble sprite.** In `creatures.rs` (import `Rgb` from `super::light`), split `bubbles`:

```rust
/// How far a bubble's cells are mixed from the water towards white.
pub(super) const BUBBLE_MIX: f64 = 0.62;

/// A bubble's colour at canvas row `cy`: the water there mixed towards white by `k`.
pub(super) fn bubble_colour(e: &Env, cy: i32, k: f64) -> Rgb {
    mix(e.light.water(e.f.t(e.f.row_y(cy))), [235.0, 250.0, 255.0], k)
}

/// One bubble with its top-left cell at (`cx`, `cy`): size 1 one cell, 2 a 2 x 2 with a bright corner, 3 and up a
/// 4 x 4 ring with a bright middle cell.
pub(super) fn bubble_cells(c: &mut Canvas, e: &Env, cx: i32, cy: i32, size: u8) {
    const RING: [(i32, i32); 8] = [(1, 0), (2, 0), (0, 1), (0, 2), (3, 1), (3, 2), (1, 3), (2, 3)];
    let col = bubble_colour(e, cy, BUBBLE_MIX);
    let hi = [255.0, 255.0, 255.0];
    match size {
        1 => c.put(cx, cy, col),
        2 => {
            c.put(cx, cy, hi);
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                c.put(cx + dx, cy + dy, col);
            }
        }
        _ => {
            for (dx, dy) in RING {
                c.put(cx + dx, cy + dy, col);
            }
            c.put(cx + 1, cy + 1, hi);
        }
    }
}
```

  and `bubbles` keeps its loop, its `sees` test, its `cx`/`cy` and its `cy < -4 || cy > c.h + 4` skip, then calls
  `bubble_cells(c, e, cx, cy, b.size)`. (`mix` is `light::mix`, already imported there.)

- [ ] **Step 4: the rise constants.** In `src/sim/step.rs` make `RISE_BASE`, `RISE_PER_SIZE` and `POP_DEPTH`
  `pub(crate) const`. (The re-export from `sim` comes in task 2, with its first user: here it would be an unused
  import warning.)

- [ ] **Step 5: verify no pixel moved.** `cargo build --all-targets` with no warning; `cargo test` green (the crack
  test included), `git diff --stat tests/snapshots` empty. Then `cargo build --release` and in a **bash** script:

```bash
#!/usr/bin/env bash
set -e
B=/tmp/fishlock-p02/fishlock.before; N=target/release/fishlock; D=/tmp/fishlock-p02/t1
for s in 1 2 3 4 5 6; do
  for args in "--now 2026-06-15T11:11 --secs 20" "--secs 40"; do
    tag=$(echo "$args" | tr -c 'a-z0-9' _)
    $B render-png --fixture docked --seed $s $args --out $D/before-$s-$tag >/dev/null
    $N render-png --fixture docked --seed $s $args --out $D/after-$s-$tag >/dev/null
    for f in $D/before-$s-$tag/*.png; do cmp "$f" "$D/after-$s-$tag/$(basename $f)"; done
  done
done
echo IDENTICAL
```

  It must print `IDENTICAL` (the 11:11 lid and crack, the glint, and every bubble). Any difference: fix the refactor,
  never re-bless.

- [ ] **Step 6: commit** `refactor(render): shared chest lid overlay and bubble sprite`.

### Task 2: The chest lid

**Files:** create `src/render/pixel/residents/lid.rs`, `src/render/pixel/residents/lid_ring_tests.rs`; modify
`src/render/pixel/residents/mod.rs`, `src/render/pixel/residents/tests.rs`, `src/render/pixel/mod.rs`.

- [ ] **Step 1: the incremental helper takes any sim.** In `residents/tests.rs` rename `incremental_equals_full` to
  `pub(super) fn incremental_equals_full_with(world: &World, hour: f64, ranges: &[(u64, u64)], sees: impl Fn(&Env) -> bool,
  start: &dyn Fn(u64) -> Sim) -> usize`, replacing its two `sim_at(world, x)` calls by `start(x)`, and keep a thin
  `fn incremental_equals_full(world, hour, ranges, sees) -> usize { incremental_equals_full_with(world, hour, ranges, sees, &|s| sim_at(world, s)) }`
  so the phase 01 tests do not change.

- [ ] **Step 2: failing tests.** In `residents/mod.rs` add `#[cfg(test)] mod lid_ring_tests;` and `mod lid;` (an
  empty `lid.rs` with only its `//!` doc so it compiles red on the missing functions). Create
  `src/render/pixel/residents/lid_ring_tests.rs`:

```rust
//! Render tests for the chest lid and the bubble ring (phase 02).
use super::lid::{bubble_secs, open};
use super::tests::incremental_equals_full_with;
use crate::calendar::{LocalClock, Window};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::render::pixel::props::anchor;
use crate::sim::{Picks, ResidentKind, Scene, Sim, State, SEGMENT_STEPS};
use crate::world::World;
use std::sync::Arc;

/// Docked seed 1 holds both when they are forced (`fishlock residents --fixture docked --seed 1 --resident lid
/// --resident ring`): lid piece 2, burps from 383.6 s; ring vent 1, rings from 492.5 s.
const SEED: u64 = 1;

fn forced(world: &World, seed: u64, step: u64) -> Sim {
    let picks = Picks { force: vec![ResidentKind::Lid, ResidentKind::Ring], ..Picks::default() };
    Sim::with_residents(world.clone(), seed, step, LocalClock::none(), picks)
}

/// `state` with its scene edited.
fn edited(state: &State, edit: impl FnOnce(&mut Scene)) -> State {
    let mut s = state.clone();
    let mut scene = (*s.scene).clone();
    edit(&mut scene);
    s.scene = Arc::new(scene);
    s
}

#[test]
fn the_lid_opens_one_then_two_rows_and_shuts_after_1_8_s() {
    let b = [Window { start_step: 1000, end_step: 1390 }];
    let at = |s| open(&b, s);
    let steps = [999, 1000, 1008, 1009, 1044, 1045, 1053, 1054, 1389, 1390];
    assert_eq!(steps.map(at), [0, 1, 1, 2, 2, 1, 1, 0, 0, 0]);
    assert_eq!(bubble_secs(&b, 1023), None);
    assert_eq!(bubble_secs(&b, 1024), Some(0.0));
    assert!(bubble_secs(&b, 1389).is_some_and(|t| (t - 365.0 / 30.0).abs() < 1e-9));
    assert_eq!(bubble_secs(&b, 1390), None);
}

/// Seeds 1-8 forced: 5, 30, 90 and 300 steps into the first burp the lid (and later its bubble) changes cells only
/// over the chest and above it, and only on a screen whose canvas holds the chest's ground row; before and after the
/// window nothing changes. On docked every chest of seeds 1-8 is on the laptop, and the external above it `sees` the
/// chest's x: at 300 steps (10 s) an unguarded bubble would have risen onto it (measured by the plan review).
#[test]
fn the_lid_and_its_bubble_draw_only_over_the_chest_on_its_own_screen() {
    let world = world_of("docked");
    let (mut opened, mut bubbles) = (0, 0);
    for seed in 1..=8u64 {
        let first = forced(&world, seed, 0).state;
        let Some(lid) = first.scene.residents.lid.clone() else { continue };
        let p = first.scene.pieces[lid.piece];
        let b = lid.burps[0];
        for step in [b.start_step - 1, b.start_step + 5, b.start_step + 30, b.start_step + 90, b.start_step + 300, b.end_step] {
            let on = forced(&world, seed, step).state;
            let off = edited(&on, |s| s.residents.lid = None);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let (ax, ay, h, sees) = with_env(&on, &vp, |c, e| {
                    let (ax, ay) = anchor(e.f, e.terrain, &p);
                    (ax, ay, c.h, e.sees(p.x, 0.0))
                });
                let diff = differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &off, 12.0));
                let k = step as i64 - b.start_step as i64;
                if !(0..h).contains(&ay) || k < 0 || step >= b.end_step {
                    assert!(diff.is_empty(), "seed {seed} screen {i} k {k}: {} cells changed", diff.len());
                    continue;
                }
                // The lid is 22 cells wide round the anchor; the bubble rises over the crack's middle, a cell either way.
                for &(x, y) in &diff {
                    assert!((x - ax).abs() <= 16 && y <= ay + 1, "seed {seed} screen {i} k {k}: ({x},{y}) away from the chest at ({ax},{ay})");
                }
                if sees && k < 54 {
                    assert!(diff.len() >= 10, "seed {seed} screen {i} k {k}: only {} cells changed", diff.len());
                    opened += 1;
                }
                if k == 90 {
                    assert!(diff.iter().all(|&(_, y)| y < ay - 20), "seed {seed} screen {i}: the lid is shut at 3 s, only the bubble may show");
                    bubbles += usize::from(!diff.is_empty());
                }
            }
        }
    }
    assert!(opened >= 8 && bubbles >= 3, "lid open on {opened} screen-steps, bubble seen {bubbles} times");
}

#[test]
fn eleven_eleven_wins_on_the_chest() {
    let world = world_of("docked");
    let first = forced(&world, SEED, 0).state;
    let b = first.scene.residents.lid.as_ref().expect("a lid").burps[0];
    let on = forced(&world, SEED, b.start_step + 30).state;
    let whole = vec![Window { start_step: 0, end_step: SEGMENT_STEPS }];
    let (mut plain, mut minute) = (0, 0);
    for i in 0..world.screens.len() {
        let no_lid = edited(&on, |s| s.residents.lid = None);
        plain += differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &no_lid, 12.0)).len();
        let e_on = edited(&on, |s| s.events.elevens = whole.clone());
        let e_off = edited(&no_lid, |s| s.events.elevens = whole.clone());
        minute += differing(&canvas(&world, i, &e_on, 12.0), &canvas(&world, i, &e_off, 12.0)).len();
    }
    assert!(plain > 0, "the burp draws without 11:11");
    assert_eq!(minute, 0, "the burp draws during 11:11");
}

#[test]
fn incremental_equals_full_through_a_burp() {
    let world = world_of("docked");
    let start = |s| forced(&world, SEED, s);
    let first = start(0).state;
    let lid = first.scene.residents.lid.clone().expect("a lid");
    let (b, p) = (lid.burps[0], first.scene.pieces[lid.piece]);
    // The lid's four changes and the bubble leaving; the bubble near the window's end and the end itself.
    let ranges = [(b.start_step - 3, b.start_step + 60), (b.end_step - 30, b.end_step + 3)];
    let n = incremental_equals_full_with(&world, 12.0, &ranges, |e| e.sees(p.x, p.footprint().0 / 2.0 + 10.0), &start);
    assert!(n >= ranges.len(), "no screen shows the chest");
}
```

  If seed 1's chest is on no screen (`n == 0`), use the first docked seed in 1-10 whose chest is, and update `SEED`'s
  comment. Run `cargo test --lib lid_ring_tests` → red (no `lid::open`). The incremental test is a guard: it would
  pass on today's code too, and is there to keep passing.

- [ ] **Step 3: implement `lid.rs`:**

```rust
//! Chest lid (spec 2.5): now and then the chest's lid lifts a crack, burps one bubble and drops shut. The lid is the
//! shared chest overlay (`elevens::chest_lid`) with a dark crack and no glint; the bubble is drawn here, not a sim
//! bubble, so the whole burp is a pure function of its window and the step.
use super::{elevens_on, sway, Canvas, Env, State};
use crate::calendar::Window;
use crate::render::pixel::canvas::round_half_up;
use crate::render::pixel::creatures::bubble_cells;
use crate::render::pixel::elevens::{chest_lid, crack};
use crate::render::pixel::light::hex;
use crate::render::pixel::props::anchor;
use crate::sim::{Piece, PieceKind, DT, POP_DEPTH, RISE_BASE, RISE_PER_SIZE};

/// The crack's dark and its strength.
const CRACK_DARK: u32 = 0x1a1008;
const CRACK_A: f32 = 0.8;
/// From each step of a burp on, the lid is raised this many rows: one, two from 0.3 s, one from 1.5 s, shut at 1.8 s.
const OPEN: [(u64, i32); 4] = [(0, 1), (9, 2), (45, 1), (54, 0)];
/// The bubble leaves the crack 0.8 s in: the vent bubbles' size-3 sprite, from the crack of the lid at its widest.
const BUBBLE_STEP: u64 = 24;
const BUBBLE_SIZE: u8 = 3;
const BUBBLE_OPEN: i32 = 2;
const BUBBLE_ROWS: i32 = 4;

fn burp(burps: &[Window], step: u64) -> Option<&Window> {
    burps.iter().find(|w| w.contains(step))
}

/// Rows the lid is raised at `step`; 0 means shut, and the backdrop's own lid shows.
pub(super) fn open(burps: &[Window], step: u64) -> i32 {
    let Some(w) = burp(burps, step) else { return 0 };
    let k = step - w.start_step;
    OPEN.iter().rev().find(|&&(s, _)| k >= s).map_or(0, |&(_, o)| o)
}

/// Seconds since the bubble left the crack, while its burp's window lasts.
pub(super) fn bubble_secs(burps: &[Window], step: u64) -> Option<f64> {
    let k = step - burp(burps, step)?.start_step;
    (k >= BUBBLE_STEP).then(|| (k - BUBBLE_STEP) as f64 * DT)
}

/// The chest and its burps, when this screen's canvas (`h` rows) holds the chest's ground row and no 11:11 is on: the
/// calendar's lid wins for its minute, and a screen above the chest must not show the bubble.
fn chest<'a>(e: &Env, h: i32, state: &'a State) -> Option<(&'a Piece, &'a [Window])> {
    let lid = state.scene.residents.lid.as_ref()?;
    if elevens_on(state) {
        return None;
    }
    let p = state.scene.pieces.get(lid.piece).filter(|p| p.kind == PieceKind::Chest)?;
    if !e.sees(p.x, p.footprint().0 / 2.0 + 10.0) || !(0..h).contains(&anchor(e.f, e.terrain, p).1) {
        return None;
    }
    Some((p, lid.burps.as_slice()))
}

/// The raised lid and its dark crack, right after `elevens::details` (fish pass in front).
pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, burps)) = chest(e, c.h, state) else { return };
    let o = open(burps, state.local_step);
    if o > 0 {
        chest_lid(c, e, p, o, (hex(CRACK_DARK), CRACK_A));
    }
}

/// The burped bubble, with the other bubbles: from the crack's middle, rising at the sim's size-3 speed with the
/// ring's sway, gone `POP_DEPTH` under the surface or when it would leave the top of the chest's screen.
pub(super) fn bubble(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, burps)) = chest(e, c.h, state) else { return };
    let Some(t) = bubble_secs(burps, state.local_step) else { return };
    let (ax, ay) = anchor(e.f, e.terrain, p);
    let cells = crack(ax, ay, p.flip, BUBBLE_OPEN);
    let Some(&(mx, my)) = cells.get(cells.len() / 2) else { return };
    // The sprite's top row in mm: its bottom row starts on the crack.
    let y = e.f.row_y(my + 1 - BUBBLE_ROWS) - (RISE_BASE + RISE_PER_SIZE * f64::from(BUBBLE_SIZE)) * t;
    if y < (e.terrain.surface + POP_DEPTH).max(e.f.oy) {
        return;
    }
    let cy = round_half_up((y - e.f.oy) / e.f.ky - 0.5).clamp(-1.0e6, 1.0e6) as i32;
    bubble_cells(c, e, mx - 1 + sway(t), cy, BUBBLE_SIZE);
}
```

  In `src/sim/mod.rs` add `pub(crate) use step::{POP_DEPTH, RISE_BASE, RISE_PER_SIZE};` next to the other re-exports
  (the module `step` stays private). In `residents/mod.rs`: `mod lid;`, `use super::canvas::round_half_up;` and

```rust
/// The bubble ring's sideways sway, which the lid's bubble shares: a cell either way at `SWAY_HZ`, `t` seconds after
/// it set off.
const SWAY_HZ: f64 = 0.7;
fn sway(t: f64) -> i32 {
    round_half_up((std::f64::consts::TAU * SWAY_HZ * t).sin()) as i32
}
```

  `after_details` calls `lid::draw(c, e, state);` before `ghost::glass`. Add

```rust
/// Right after `creatures::bubbles`: the lid's bubble (task 3 adds the ring here).
pub(super) fn after_bubbles(c: &mut Canvas, e: &Env, state: &State) {
    lid::bubble(c, e, state);
}
```

  and in `render/pixel/mod.rs` call `residents::after_bubbles(&mut cur, &env, state);` right after
  `creatures::bubbles(...)`. `creatures::bubble_cells`/`bubble_colour` and `elevens::{chest_lid, crack}` are
  `pub(super)` in modules of `pixel`, so `residents` (a child of `pixel`) can use them; if the compiler disagrees,
  widen them to `pub(in crate::render::pixel)`, nothing more.

- [ ] **Step 4:** `cargo test` green (all of it; `pixel.txt` unchanged), `cargo build --all-targets` no warning.
- [ ] **Step 5: look.** `cargo build --release`; `fishlock residents --fixture docked --seed 1 --resident lid --resident
  ring` for the burp times; render seed 1 at burp + 0.1 s, + 0.5 s, + 1.0 s, + 1.6 s and + 3 s, noon, with
  `target/release/fishlock render-png --fixture docked --seed 1 --resident lid --resident ring --secs T --hour 12
  --out ~/.cache/fishlock-renders/residents-02/lid-T` (T = 383.7, 384.1, 384.6, 385.2, 386.6; `--secs` is seconds from
  the segment start, as `residents` prints for segment 0), crop the chest (`convert screenN.png -crop 260x260+X+Y +repage -scale 300%`)
  and hand the crops to the controller. Do not commit before the controller has looked.
- [ ] **Step 6: commit** `feat(render): the chest lid burps a bubble`.

### Task 3: The bubble ring

**Files:** create `src/render/pixel/residents/ring.rs`; modify `src/render/pixel/residents/mod.rs`,
`src/render/pixel/residents/lid_ring_tests.rs`.

- [ ] **Step 1: failing tests.** `mod ring;` in `residents/mod.rs` (a doc-only `ring.rs`), then append to
  `lid_ring_tests.rs` (and `use super::ring::{at, cells, width};` at the top):

```rust
#[test]
fn the_ring_widens_from_6_to_10_cells_and_pops_at_the_top_or_the_end() {
    assert_eq!([0.0, 0.33, 0.34, 0.67, 1.0, 2.0].map(width), [6, 6, 8, 10, 10, 10]);
    // 25 mm/s from 500 mm with the pop at 400 mm: 4 s to the top.
    assert_eq!(at(500.0, 400.0, 0.0, 12.0), Some((500.0, 6)));
    assert!(at(500.0, 400.0, 3.9, 12.0).is_some_and(|(y, w)| (y - 402.5).abs() < 1e-9 && w == 10));
    assert_eq!(at(500.0, 400.0, 4.1, 12.0), None);
    // A tall screen: the window's end comes first (12 s, 300 mm), and the widening is spread over that rise.
    assert!(at(1000.0, 100.0, 6.0, 12.0).is_some_and(|(_, w)| w == 8));
    assert_eq!(at(1000.0, 100.0, 12.0, 12.0), None);
}

#[test]
fn the_ring_is_a_flat_oval_outline() {
    for w in [6, 8, 10] {
        let c = cells(w);
        assert_eq!(c.len() as i32, 2 * (w - 2) + 2, "width {w}");
        assert_eq!((c.iter().map(|p| p.0).min(), c.iter().map(|p| p.0).max()), (Some(0), Some(w - 1)));
        assert_eq!((c.iter().map(|p| p.1).min(), c.iter().map(|p| p.1).max()), (Some(0), Some(2)));
        assert!(!c.iter().any(|p| p.1 == 1 && p.0 > 0 && p.0 < w - 1), "width {w}: the middle is open");
        assert!(c.iter().all(|p| (p.1 == 0) == (p.2 < 0.5)), "width {w}: the far arc is the faint one");
    }
}

/// Seeds 1-8 forced: through the first ring it changes cells only in its vent's column, rising, and only on the
/// screen whose canvas holds the vent's ground row; before and after the window nothing changes.
#[test]
fn the_ring_rises_over_its_vent_on_its_own_screen_only() {
    let world = world_of("docked");
    let mut seen = 0;
    for seed in 1..=8u64 {
        let first = forced(&world, seed, 0).state;
        let Some(ring) = first.scene.residents.ring.clone() else { continue };
        let v = first.scene.vents[ring.vent];
        let w = ring.rings[0];
        let mut bottoms = Vec::new();
        for step in [w.start_step - 1, w.start_step, w.start_step + 30, w.start_step + 60, w.start_step + 90, w.end_step] {
            let on = forced(&world, seed, step).state;
            let off = edited(&on, |s| s.residents.ring = None);
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let (cx, g, h) = with_env(&on, &vp, |c, e| (e.col_round(v), e.ground_row(e.col_round(v)), c.h));
                let diff = differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &off, 12.0));
                if !(0..h).contains(&g) || !w.contains(step) {
                    assert!(diff.is_empty(), "seed {seed} screen {i} step {step}: {} cells changed", diff.len());
                    continue;
                }
                for &(x, y) in &diff {
                    assert!((x - cx).abs() <= 6 && y <= g, "seed {seed} screen {i}: ({x},{y}) away from the vent at ({cx},{g})");
                }
                if let Some(b) = diff.iter().map(|p| p.1).max() {
                    bottoms.push(b);
                }
            }
        }
        assert!(bottoms.windows(2).all(|p| p[1] < p[0]), "seed {seed}: the ring does not rise: {bottoms:?}");
        seen += usize::from(bottoms.len() >= 3);
    }
    assert!(seen >= 4, "a rising ring in {seen} of 8 seeds");
}

#[test]
fn incremental_equals_full_through_a_ring() {
    let world = world_of("docked");
    let start = |s| forced(&world, SEED, s);
    let first = start(0).state;
    let ring = first.scene.residents.ring.clone().expect("a ring");
    let (r, v) = (ring.rings[0], first.scene.vents[ring.vent]);
    let ranges = [(r.start_step - 3, r.start_step + 40), (r.end_step - 30, r.end_step + 3)];
    let n = incremental_equals_full_with(&world, 12.0, &ranges, |e| e.sees(v, 20.0), &start);
    assert!(n >= ranges.len(), "no screen shows the vent");
}
```

  Run `cargo test --lib lid_ring_tests` → red.

- [ ] **Step 2: implement `ring.rs`:**

```rust
//! Bubble ring (spec 2.10): now and then a vent blows a ring instead of plain bubbles, seen from the side as a flat
//! oval outline that rises at 25 mm/s, widens from 6 to 10 cells and sways a cell either way. A pure function of the
//! window and the step; the vent's ordinary bubbles go on.
use super::{sway, Canvas, Env, State};
use crate::render::pixel::canvas::round_half_up;
use crate::render::pixel::creatures::bubble_colour;
use crate::sim::{DT, POP_DEPTH};

/// Rise, mm/s.
const RISE: f64 = 25.0;
/// Width in cells at the vent and at the end of its rise; even, so the ring stays centred on the vent.
const W0: i32 = 6;
const W1: i32 = 10;
/// Rows of the outline: the far arc, the sides, the near arc.
const ROWS: i32 = 3;
/// It sets off this far above the vent's ground, like the vent's own bubbles, mm.
const START_UP: f64 = 2.0;
/// How far each arc is mixed from the water towards white: the near arc like a bubble, the far one fainter.
const NEAR: f64 = 0.62;
const FAR: f64 = 0.35;

/// Width in cells after `p` (0..1) of the rise: 6, 8 from a third, 10 from two thirds.
pub(super) fn width(p: f64) -> i32 {
    W0 + 2 * ((p * 3.0) as i32).clamp(0, (W1 - W0) / 2)
}

/// The outline's cells for width `w`, from its top-left, with how far each is mixed towards white.
pub(super) fn cells(w: i32) -> Vec<(i32, i32, f64)> {
    let mut out: Vec<(i32, i32, f64)> = (1..w - 1).flat_map(|x| [(x, 0, FAR), (x, ROWS - 1, NEAR)]).collect();
    out.extend([(0, 1, NEAR), (w - 1, 1, NEAR)]);
    out
}

/// A ring that left height `y0` (mm), `t` s into its `len` s window, with the pop height `top`: its near arc's height
/// in mm and its width, or None once it popped. The widening spans the shorter of its rise to `top` and `len` s.
pub(super) fn at(y0: f64, top: f64, t: f64, len: f64) -> Option<(f64, i32)> {
    let y = y0 - RISE * t;
    if t >= len || y < top {
        return None;
    }
    let reach = (y0 - top).min(RISE * len).max(1.0);
    Some((y, width((y0 - y) / reach)))
}

/// The ring, with the other bubbles, only on the screen whose canvas holds the vent's ground row.
pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(r) = state.scene.residents.ring.as_ref() else { return };
    let Some(&v) = state.scene.vents.get(r.vent) else { return };
    if !e.sees(v, 20.0) {
        return;
    }
    let cx = e.col_round(v);
    if !(0..c.h).contains(&e.ground_row(cx)) {
        return;
    }
    let Some(w) = r.rings.iter().find(|w| w.contains(state.local_step)) else { return };
    let t = (state.local_step - w.start_step) as f64 * DT;
    let len = (w.end_step - w.start_step) as f64 * DT;
    // It pops whole: under the surface, or before its far arc would leave the top of this screen.
    let top = (e.terrain.surface + POP_DEPTH).max(e.f.oy + f64::from(ROWS - 1) * e.f.ky);
    let Some((y, wd)) = at(e.terrain.ground(v) - START_UP, top, t, len) else { return };
    let near = round_half_up((y - e.f.oy) / e.f.ky - 0.5).clamp(-1.0e6, 1.0e6) as i32;
    let (x0, y0) = (cx - wd / 2 + sway(t), near - (ROWS - 1));
    for (dx, dy, k) in cells(wd) {
        c.put(x0 + dx, y0 + dy, bubble_colour(e, y0 + dy, k));
    }
}
```

  `after_bubbles` calls `ring::draw(c, e, state);` after `lid::bubble`.

- [ ] **Step 3:** `cargo test` green (`pixel.txt` unchanged), no warning.
- [ ] **Step 4: look.** Render docked seed 1 at ring + 0.5 s, + 3 s, + 6 s and + 10 s (T = 493.0, 495.5, 498.5,
  502.5), noon and 23:00: `target/release/fishlock render-png --fixture docked --seed 1 --resident lid --resident ring
  --secs T --hour H --out ~/.cache/fishlock-renders/residents-02/ring-H-T`; crop the vent's column (`-crop 120x400+X+Y +repage -scale 300%`) and hand
  them to the controller. Do not commit before the controller has looked.
- [ ] **Step 5: commit** `feat(render): vents now and then blow a bubble ring`.

### Task 4: Cost gate and recorder

**Files:** `tests/cost.rs`.

- [ ] **Step 1:** add `const DRAWN: [ResidentKind; 5] = [ResidentKind::Starfish, ResidentKind::Seahorses,
  ResidentKind::Ghost, ResidentKind::Lid, ResidentKind::Ring];` (doc: the kinds drawn so far; phases 03-04 add theirs)
  and use it in `resident_cases` and `record_resident_cost` instead of their literal lists. In `resident_cases`'s match,
  add the two kinds, each at noon and 23:00, the run starting 1 s before the first window:

```rust
                ResidentKind::Lid | ResidentKind::Ring => {
                    let w = if kind == ResidentKind::Lid { r.lid.as_ref().unwrap().burps[0] } else { r.ring.as_ref().unwrap().rings[0] };
                    out.push((kind, 12.0, seed, w.start_step - 30));
                    out.push((kind, 23.0, seed, w.start_step - 30));
                }
```

  Update the function's doc comment (spec 5: lid and ring from 1 s before their first window, both hours).
- [ ] **Step 2:** `cargo test --release --test cost drawn_residents_stay_inside_the_cost_gates -- --nocapture` passes;
  keep its table for the progress file. Then `cargo test --release --test cost -- --ignored --nocapture
  record_resident` and keep the lid and ring rows (forced vs Off) for `FACTS.md`. If a gate fails, report the numbers to
  the controller; never raise a limit.
- [ ] **Step 3:** `cargo test` (debug) green; commit `test: lid and ring in the resident cost gate`.

### Task 5: Look, docs, gate, install

The controller does this task (with a reviewer subagent for the gate).

- [ ] **By eye** (spec 7): forced `--resident lid --resident ring` renders at noon and 23:00 on `docked`, `row3` and
  `mobile`, mid-burp (lid open, bubble just out, bubble high) and mid-ring (low, middle, high), times from
  `fishlock residents`; zoomed crops in `~/.cache/fishlock-renders/residents-02/`. Judge against the tank's bubbles,
  the chest and the 11:11 lid. Tune only the Numbers (and the ring's `cells`); a change re-runs `cargo test`.
- [ ] **Docs:** README "Hidden residents" (five kinds draw now: add the lid and ring bullets, "the other five", the
  example `--resident` list); `00-index.md` "Phase 02 deviations" (the Decisions above plus any tuning);
  `FACTS.md` (cost rows of lid and ring, seed facts worth keeping).
- [ ] **Gate:** an Opus reviewer gets `git diff <plan commit>..HEAD`, this file, spec 2.5, 2.10, 3.1, 3.2, 3.4, 5, 7,
  and the crops. Fix what is real. Re-run: `cargo test`, `cargo test --release --test cost`, `cargo clippy --all-targets`
  (no new warning in touched files), `fishlock smoke --secs 10`.
- [ ] **Install:** `scripts/install.sh`. A failure installs nothing: fix, or mark the phase blocked.
- [ ] **Progress:** phase 02 `done` with commits, numbers, handover (renders folder; installed tanks now show lid and
  ring, still invisible: flounder, octopus, hermit, cleaner, baby). Commit `docs: hidden residents lid and ring`, push
  with `GH_TOKEN=$(gh auth token -u israelglar) git push`.
