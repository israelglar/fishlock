# Phase 03 — Floor walkers: flounder, hermit crab, octopus

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:subagent-driven-development. Tasks run in order, one implementer
> each, with the model named in its title. Steps use checkbox (`- [ ]`) syntax.

Spec sections: 2.1 (flounder), 2.2 (octopus), 2.6 (hermit crab), 3 (rendering), 5 (cost), 7 (testing). Read the
`00-index.md` ground rules and its phase 01-02 deviations first.

**Goal:** draw the three residents that phase 01 already places and times.

**Architecture:** phase 01 built `Flounder { spots, moves }`, `Hermit { x0, x1, legs, spare_x, swap }` and `Octopus { den,
peeks, crawl }` in `Scene::residents`. A new pure module `sim::residents::acts` turns a plan and a step into "where it is
and what it is doing" in mm; three small render files draw that. No new `State`, no RNG lane, no hash field.

**Tech stack:** Rust, no new dependency.

The code below was compiled and tested in a scratch copy of HEAD `78bc680`: every debug test green except
`pixel_snapshots`, as expected (see "Snapshots"); the state after task 3 was also built and tested on its own. **Sim, test and plumbing code: use as written.** **The three
sprites (rows, colours, small offsets) are working starters, not the finished look:** the opus tasks redesign them.

## Measured before writing this plan

- `~/.cargo/bin/fishlock` equals `target/release/fishlock` (the phase 02 install). Task 0 copies it as the "before" binary.
- **Repeated slots are real.** In the flounder's draws, `FloorPlan::slots` often returned one x twice (7 offers for 6
  places, 4 for 3, ...). The hermit draws from the same function. Removing them moves places and swap times but, over
  300 docked seeds, not which seeds can hold a flounder (41) or a hermit (52).
- **Glides are longer than the spec assumed.** Any spot can follow any other, so a glide is up to 249 mm on docked and 472 mm
  on row3 (spec: 50-150). 3 s flat would be up to 157 mm/s.
- Between two spots there was never a cliff (300 seeds x 6 fixtures). A set piece stands between them in 24 of 41 docked
  flounder scenes, a boulder in 14: the glide passes in front of them. The ground strays at most 13.3 mm from a straight line.
- **89% of crawls start exactly 25.0 s into the scene** (123 of 138 on docked): the first gap nearly always fits.
- Crawl legs run straight between points up to 8.7 mm off the ground: draw on the ground row, not at the leg's y.
- Forced together, a crawl's stretch touches the hermit's range in 1 of 23 docked scenes that hold both (8 of 67 on
  row3) and a flounder's spot in 7 of 12 (20 of 125). It never met the scene's crab on docked; on mobile 10 of 38 did.
- The hull's hole is 234 cells, as FACTS says.
- Good docked cases (after task 1; seconds from the segment start):
  - seed 10, all three forced: flounder spots 217, 457, moves 575.3, 1009.5, 1589.7; hermit range 779-849, swap 727.7;
    octopus in chest 2 (x 903), crawl 25.0-76.5 to x 975.4, first peek 187.9.
  - seed 14, octopus forced: wreck 1 (x 350), crawl 25.0-107.5 to x 530.7, first peek 172.9.
  - seed 4, flounder forced: spots 795, 1023 (laptop), moves 408.7, 991.3, 1470.2.
- Fast-forward gate (`tests/budget.rs`, release) passes with this code.

### The cost gate has a problem that is not the residents'

`docked` seeds 1-10 hold only two flounders (4, 10) and one hermit (10), so `resident_cases` must look further than ten
seeds. The first three flounder seeds are 4, 10, 18. Seed 10 then **fails the 8% limit on screen 1, where the flounder
is not**:

| Case (10 s from 1 s before the first move) | Screen 0 | Screen 1 | Screen 2 |
|---|---|---|---|
| seed 10, 12:00, flounder forced / `Mode::Off` | 2.65 / 2.60 | **8.08 / 8.08** | 5.98 / 5.98 |
| seed 10, 23:00, flounder forced / `Mode::Off` | 3.11 / 3.06 | **8.27 / 8.27** | 6.22 / 6.22 |

The old tank does this by itself; the existing gate never saw it because it runs seeds 1-6 only. In 240 `Mode::Off` runs
at 23:00 (seeds 1-40, three starts, both externals) one was over 8% (8.52%, seed 23, step 3000, screen 1). The three
residents add at most 0.10 points to a screen's recorder mean (flounder, laptop; octopus 0.03, hermit 0.01) and at most
0.16 in a single case. Every other new case passes: worst external 7.77%, worst laptop 8.66%.
Two p99 misses in one run (one of them on the already gated starfish) were gone in the next run.

`scripts/install.sh` runs `cargo test --release`, so this red gate also blocks the install. **Do not raise the limit, drop
seed 10 or choose other seeds: each hides a real number.** Task 6 says what to do.

## Decisions taken in this phase (task 7 copies them to `00-index.md`, "Phase 03 deviations")

- **Dedup in the callers, not in `slots`.** `place::distinct` is applied to the flounder's and the hermit's slots.
  `FloorPlan::slots` also feeds pieces, reef and bottom animals: changing it would change the old tank and break
  `mode_off_is_the_old_tank`. The hermit is included because it has the same fault and also becomes visible now.
- **Glide:** 90 mm/s on average, at least 2 s, eased, 18 mm high at its middle (spec: 3 s flat). The second puff bursts on
  landing and lasts 1.2 s more. The longest takes about 7 s in all, inside the 30 s kept free at the segment's end.
- **The shell swap cannot be drawn as planned:** phase 01 parks the hermit on the very point where the spare lies. So
  the spare starts `SPARE_SIDE` (7.5 mm, 5 cells) beyond `spare_x`, away from the walking zone. The hermit stops at
  `spare_x`, leaves its shell there, crosses naked to the spare (2 s), then walks back past the old one. From then on
  the old shell lies at `spare_x`, as the spec says. `SPARE_INSET` grows from 8 to 12 mm so the spare stays in the
  claimed range; the zone's other end keeps 8 mm (`END_INSET`).
- **Coat:** its own colour while over the den's piece, not just for 1.5 s (reddish brown suits the hull and the chest;
  sand colour there would stand out), sand from the piece's edge, rock from 10 mm before the flank. Each change is 3
  steps of 20 (2 s).
- **Out of the den:** it shows from the top down over the first 1.5 s and goes back the same way. The spec had no
  entrance, so the whole animal popped into view.
- **Eyes are 2 x 2** (rim round a low pupil) for the flounder, the crack and the hole. Tried on renders: 2 x 1 on the sand
  reads as notches in the skyline, and "1 cell, pale with a dark pupil" cannot be drawn.
- **Chest peek:** the lid is raised two rows (`PEEK_OPEN`), not one, to make room for those eyes.
- **During 11:11** the chest peek is not drawn; the wreck peek and the crawl are (the calendar draws no detail on the hole).
- **Kept as planned:** a crawl may pass in front of the hermit, a buried flounder or the crab (it is drawn last); claiming
  its floor would change which residents scenes hold. The crawl also keeps starting at 25 s; see "For the controller".

## Snapshots

Seed 7 at step 900: docked picks none of these three. **wide-right** holds an octopus (crawling, by the chest at x 553) and
a hermit (x 57), both on screen 0. So the first wide-right hash in `tests/snapshots/pixel.txt` changes in task 4 and
again in task 5, and must not change in tasks 1-3. The docked hashes and the second wide-right hash never change in
this phase. Re-bless only after opening the render, in the same commit.

## Files

| File | Responsibility | Task |
|---|---|---|
| `src/sim/residents/place.rs`, `tests.rs` | `distinct`, `SPARE_INSET`/`END_INSET`, `CRAWL_SPEED` visible to `acts` | 1, 2 |
| `src/sim/residents/timeline.rs` | `Walk`, `walk_at` | 2 |
| Create `src/sim/residents/acts.rs` | `Flounder::{at, puffs}`, `Hermit::at`, `Crawl::at`, their types and tests | 2 |
| `src/cli.rs` | flounder moves printed as start-end | 2 |
| Create `src/render/pixel/residents/flounder.rs` | buried eyes, glide, puffs | 3 |
| Create `src/render/pixel/residents/hermit.rs` | empty shells, the crab | 4 |
| Create `src/render/pixel/residents/octopus.rs` | peek, crawl | 5 |
| Create `src/render/pixel/residents/floor_tests.rs` | render tests of all three | 3-5 |
| `src/render/pixel/residents/mod.rs`, `src/render/pixel/mod.rs` | hooks `after_eels`, `after_crab` | 3-5 |
| `src/render/pixel/residents/tests.rs`, `lid_ring_tests.rs` | shared `forced_sim`, `edited` | 3 |
| `src/render/pixel/props/wreck.rs` | `Part`, `hole()` | 5 |
| `tests/cost.rs` | three kinds in `DRAWN` | 6 |

**Reused, do not write again:** sim `leg_at`, `Leg::{walk, pause}`, `den_point`, `Window::contains`; render `residents::{put, tone,
elevens_on}`, `elevens::{chest_lid, crack}`, `props::{anchor, place}`, `Env::{pl, sees, col_round, ground_row}`,
`Frame::first_row`, `ground::{ROCK, SAND}`, `light::{hex, mix}`, `rng::{mix, Rng}`; tests `canvas`, `differing`, `vp_of`,
`with_env`, `world_of`, `incremental_equals_full_with`.

## How to look (tasks 3-5)

A scratch crate outside the repo gives zoomed strips; task 3 creates it, tasks 4-5 reuse it. `/tmp/fishlock-p03/look/Cargo.toml` has
`fishlock = { path = "/home/israel/projects/fishlock" }` as its only dependency; build it with its own `CARGO_TARGET_DIR`
under `/tmp`. `src/main.rs`, which stacks one crop per time, `hw` mm each side of `x` and from `up` mm over the ground:

```rust
use fishlock::{fixtures, world::World, sim::*, calendar::LocalClock, render::{*, pixel::PixelRenderer}};
// crop FIXTURE SEED KINDS HOUR X HALFW UP OUT secs...
fn main(){ let a:Vec<String>=std::env::args().collect(); let (m,c)=fixtures::by_name(&a[1]).unwrap(); let w=World::build(&m,&c);
 let force:Vec<_>=a[3].split(',').filter_map(ResidentKind::parse).collect(); let hour:f64=a[4].parse().unwrap(); let x:f64=a[5].parse().unwrap(); let hw:f64=a[6].parse().unwrap(); let up:f64=a[7].parse().unwrap();
 let mut rows:Vec<Vec<u32>>=vec![]; let mut width=0;
 for t in &a[9..] { let t:f64=t.parse().unwrap(); let sim=Sim::with_residents(w.clone(),a[2].parse().unwrap(),(t*30.) as u64,LocalClock::none(),Picks{force:force.clone(),..Picks::default()});
  let gy=sim.state.terrain.ground(x); let i=w.screens.iter().position(|s|!s.mirror&&s.visible.contains_x(x)&&gy>=s.visible.y&&gy<=s.visible.bottom()).unwrap(); let s=&w.screens[i];
  let vp=Viewport::new(s,s.px.w,s.px.h); let mut r=PixelRenderer::default(); r.prepare(&w,&vp); let mut fb=Framebuffer::new(vp.w,vp.h); r.draw(&sim.state,hour,&mut fb);
  let k=s.px.w as f64/s.visible.w; let (x0,y0)=(((x-hw-s.visible.x)*k) as i32,((gy-up-s.visible.y)*k) as i32); let (cw,ch)=((2.*hw*k) as i32,((up+14.)*k) as i32); width=cw;
  for y in y0..y0+ch { rows.push((x0..x0+cw).map(|q| if q>=0&&q<vp.w&&y>=0&&y<vp.h {fb.px[(y*vp.w+q) as usize]} else {0}).collect()); } }
 let mut o=format!("P6 {} {} 255\n",width,rows.len()).into_bytes(); for r in rows {for p in r {o.extend([(p>>16) as u8,(p>>8) as u8,p as u8]);}} std::fs::write(&a[8],o).unwrap(); }
```

Example: `look docked 4 flounder 12 910 170 40 f.ppm 400 409.2 409.9 410.6 411.4`, then `convert f.ppm f.png` and open it with
Read. Put the crops for Israel in `~/.cache/fishlock-renders/residents-03/`. Always look at noon and 23:00. If a fish
covers the creature, change the time, not the drawing.

---

### Task 0: Commit this plan (controller)

- [ ] Commit this file and the progress file: `docs: hidden residents plan, phase 03`.
- [ ] `mkdir -p /tmp/fishlock-p03 && cp ~/.cargo/bin/fishlock /tmp/fishlock-p03/fishlock.before`, before any code change.

### Task 1: Each place counts once (model: `sonnet`)

**Files:** `src/sim/residents/place.rs`, `src/sim/residents/tests.rs`.
**Interface:** `pub(super) fn distinct(xs: Vec<f64>) -> Vec<f64>`: sorted, without repeats nearer than 1e-6 mm.

- [ ] **Step 1: failing test.** Append to `tests.rs`, and add `distinct` to its `use super::place::{...}`:

```rust
#[test]
fn a_place_offered_twice_counts_once() {
    assert_eq!(distinct(vec![9.0, 3.0, 6.0, 9.0, 3.0 + 1e-9]), vec![3.0, 6.0, 9.0]);
    assert!(distinct(Vec::new()).is_empty());
}
```

  `cargo test --lib a_place_offered_twice` → does not compile (`distinct` not found).
- [ ] **Step 2: implement** in `place.rs`, above `fn flounder`:

```rust
/// Slots nearer than this are one place, mm.
const SAME_X: f64 = 1e-6;

/// `FloorPlan::slots` without its repeats, left to right: it offers a position once from its scan and again when that
/// position is flush against something, which would weigh the draw. Done here, not in `slots`: the pieces and the reef
/// draw from it too, and their draws are the old tank.
pub(super) fn distinct(mut xs: Vec<f64>) -> Vec<f64> {
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|b, a| (*b - *a).abs() < SAME_X);
    xs
}
```

  In `flounder`: `distinct(plan.slots(SPOT, 0.0, None, &ok)).into_iter()...`. In `hermit`:
  `let slots = distinct(plan.slots(HERMIT_W, 0.0, None, &ok));`.
- [ ] **Step 3:** `cargo test` green, `git diff --stat tests/snapshots` empty (nothing drawn moved, so nothing to
  re-bless). Commit `fix(sim): a floor slot offered twice counts once for the flounder and the hermit`.

### Task 2: What each walker is doing at a step (model: `sonnet`)

**Files:** create `src/sim/residents/acts.rs`; modify `timeline.rs`, `mod.rs`, `place.rs`, `tests.rs` in the same folder, and
`src/cli.rs`.

**Interfaces** (tasks 3-5 use exactly these):

```rust
timeline: pub struct Walk { pub pos: V2, pub dir: f64, pub walking: bool }
          pub fn walk_at(legs: &[Leg], step: u64) -> Option<Walk>
acts:     pub const PUFF_STEPS: u64;  pub const SPARE_SIDE: f64;  pub fn glide_steps(dist: f64) -> u64
          pub struct FlounderAt { pub x: f64, pub up: f64, pub dir: f64, pub gliding: bool }
          Flounder::at(&self, step) -> Option<FlounderAt>
          Flounder::puffs(&self, step) -> [Option<(f64 /* x */, u64 /* steps in */, u64 /* key */)>; 2]
          pub struct HermitAt { pub x: f64, pub dir: f64, pub walking: bool, pub wears: Option<u8>, pub lying: [Option<(f64, u8)>; 2] }
          Hermit::at(&self, step) -> Option<HermitAt>
          pub enum Coat { Own, Sand, Rock }
          pub struct CrawlAt { pub pos: V2, pub dir: f64, pub walking: bool, pub climbing: bool, pub out: f64, pub coat: (Coat, Coat, u8) }
          Crawl::at(&self, step) -> Option<CrawlAt>   // None outside the crawl
```

- [ ] **Step 1: failing tests.** Add the test at the end of the `timeline.rs` diff below, and `acts.rs` with only its
  `mod tests` block, plus `pub mod acts;` in `mod.rs`. `cargo test --lib residents` → does not compile (`walk_at` and
  `at` not found).
- [ ] **Step 2: `timeline.rs`.**

```diff
@@ -74,4 +74,23 @@
 }
 
+/// Where a walk is, which way it faces (-1 or 1) and whether it is moving sideways.
+#[derive(Clone, Copy, Debug, PartialEq)]
+pub struct Walk {
+    pub pos: V2,
+    pub dir: f64,
+    pub walking: bool,
+}
+
+/// `leg_at` with the way the walker faces: the way of the leg it is on, or while it stands (or climbs) the way it last
+/// walked, or before its first walk the way it will.
+pub fn walk_at(legs: &[Leg], step: u64) -> Option<Walk> {
+    let pos = leg_at(legs, step)?;
+    let i = legs.partition_point(|l| l.start_step <= step).checked_sub(1)?;
+    let way = |l: &Leg| (l.to.x != l.from.x).then(|| (l.to.x - l.from.x).signum());
+    let walking = legs.get(i).is_some_and(|l| way(l).is_some() && step < l.end_step);
+    let dir = legs.iter().take(i + 1).rev().find_map(way).or_else(|| legs.iter().skip(i + 1).find_map(way)).unwrap_or(1.0);
+    Some(Walk { pos, dir, walking })
+}
+
 #[cfg(test)]
 mod tests {
@@ -121,3 +140,13 @@
         }
     }
+
+    #[test]
+    fn a_walker_faces_the_way_it_goes_or_last_went() {
+        let (a, b, up) = (V2::new(10.0, 5.0), V2::new(40.0, 5.0), V2::new(10.0, 0.0));
+        let legs = [Leg::walk(0, up, a, 3.0), Leg::walk(50, a, b, 3.0), Leg::pause(350, b, 30), Leg::walk(380, b, a, 3.0)];
+        let at = |s| walk_at(&legs, s).map(|w| (w.dir, w.walking));
+        assert_eq!([0, 60, 360, 400, 5000].map(at), [Some((1.0, false)), Some((1.0, true)), Some((1.0, false)), Some((-1.0, true)), Some((-1.0, false))]);
+        assert_eq!(walk_at(&[], 5), None);
+        assert_eq!(walk_at(&legs[2..3], 360).map(|w| w.dir), Some(1.0));
+    }
 }
```

- [ ] **Step 3: `acts.rs`** (whole file, tests included):

```rust
//! What a floor walker is doing at a step (spec 2.1, 2.2, 2.6): pure functions of its plan and the step, in mm, so the
//! renderer only has to draw. No state: a saver that starts mid-glide shows the same frame as one that ran all along.
use super::super::STEP_HZ;
use super::timeline::{walk_at, Walk};
use super::{Crawl, Flounder, Hermit};
use crate::geom::V2;

/// The flounder's glide: this fast on average, at least this long, this high at its middle, mm/s, steps, mm.
const GLIDE_SPEED: f64 = 90.0;
const GLIDE_MIN: u64 = 2 * STEP_HZ;
const GLIDE_UP: f64 = 18.0;
/// A puff of sand lasts 1.2 s: one where it lifts off, one where it settles.
pub const PUFF_STEPS: u64 = 36;

/// Where the flounder is: at `x`, `up` mm over the ground, facing `dir` (-1 or 1); `gliding` or buried to the eyes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlounderAt {
    pub x: f64,
    pub up: f64,
    pub dir: f64,
    pub gliding: bool,
}

/// Steps a glide over `dist` mm takes.
pub fn glide_steps(dist: f64) -> u64 {
    ((dist.abs() / GLIDE_SPEED * STEP_HZ as f64).ceil() as u64).max(GLIDE_MIN)
}

impl Flounder {
    /// The last move that has started by `step`: its start, its ends (mm) and how many steps it takes.
    fn last_move(&self, step: u64) -> Option<(u64, f64, f64, u64)> {
        let m = self.moves.get(self.moves.partition_point(|m| m.start_step <= step).checked_sub(1)?)?;
        let (a, b) = (*self.spots.get(usize::from(m.from))?, *self.spots.get(usize::from(m.to))?);
        Some((m.start_step, a, b, glide_steps(b - a)))
    }

    /// Where it is at `step`; None only for a plan without spots.
    pub fn at(&self, step: u64) -> Option<FlounderAt> {
        let Some((s, a, b, n)) = self.last_move(step) else {
            return self.spots.first().map(|&x| FlounderAt { x, up: 0.0, dir: 1.0, gliding: false });
        };
        let dir = if b < a { -1.0 } else { 1.0 };
        if step >= s + n {
            return Some(FlounderAt { x: b, up: 0.0, dir, gliding: false });
        }
        let t = (step - s) as f64 / n as f64;
        let ease = t * t * (3.0 - 2.0 * t);
        Some(FlounderAt { x: a + (b - a) * ease, up: GLIDE_UP * (std::f64::consts::PI * t).sin(), dir, gliding: true })
    }

    /// The puffs in the water at `step`: (x, steps since it burst, a key of its own for its grains).
    pub fn puffs(&self, step: u64) -> [Option<(f64, u64, u64)>; 2] {
        let Some((s, a, b, n)) = self.last_move(step) else { return [None; 2] };
        let puff = |x: f64, from: u64| step.checked_sub(from).filter(|&k| k < PUFF_STEPS).map(|k| (x, k, from));
        [puff(a, s), puff(b, s + n)]
    }
}

/// The shell swap (6 s, `SWAP_SECS`): from these steps on the hermit is out of its old shell, in the new one, and
/// walking back past the old one. The new shell lay `SPARE_SIDE` mm beyond `spare_x`, away from its walking zone.
const SWAP_OUT: u64 = STEP_HZ;
const SWAP_IN: u64 = 3 * STEP_HZ;
const SWAP_BACK: u64 = 4 * STEP_HZ;
const SWAP_END: u64 = 6 * STEP_HZ;
pub const SPARE_SIDE: f64 = 7.5;

/// Where the hermit crab is: `wears` shell 0 or 1, or None while it is out; `lying` are the empty shells (x, kind).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HermitAt {
    pub x: f64,
    pub dir: f64,
    pub walking: bool,
    pub wears: Option<u8>,
    pub lying: [Option<(f64, u8)>; 2],
}

impl Hermit {
    pub fn at(&self, step: u64) -> Option<HermitAt> {
        let Walk { pos, dir, walking } = walk_at(&self.legs, step)?;
        let away = if self.spare_x < (self.x0 + self.x1) / 2.0 { -1.0 } else { 1.0 };
        let (here, beside) = (self.spare_x, self.spare_x + away * SPARE_SIDE);
        let (old, new) = (Some((here, 0)), Some((beside, 1)));
        let at = |x, dir, walking, wears, lying| Some(HermitAt { x, dir, walking, wears, lying });
        let Some(k) = self.swap.and_then(|s| step.checked_sub(s)) else {
            return at(pos.x, dir, walking, Some(0), [new, None]);
        };
        let between = |a: f64, b: f64, from: u64, to: u64| a + (b - a) * (k - from) as f64 / (to - from) as f64;
        match k {
            _ if k < SWAP_OUT => at(here, away, false, Some(0), [new, None]),
            _ if k < SWAP_IN => at(between(here, beside, SWAP_OUT, SWAP_IN), away, true, None, [old, new]),
            _ if k < SWAP_BACK => at(beside, away, false, Some(1), [old, None]),
            _ if k < SWAP_END => at(between(beside, here, SWAP_BACK, SWAP_END), -away, true, Some(1), [old, None]),
            _ => at(pos.x, dir, walking, Some(1), [old, None]),
        }
    }
}

/// The octopus's coats: its own near the den and over the den's piece, the sand's, the rock's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Coat {
    Own,
    Sand,
    Rock,
}
/// It turns the rock's colour this near its flank, mm, at the crawl's speed; a change takes 3 steps of 20 (2 s).
const ROCK_NEAR: f64 = 10.0;
const COAT_STEP: u64 = 20;
/// It slides out of the den, and back into it, over 1.5 s.
const OUT_STEPS: u64 = 45;

/// Where the crawling octopus is. `climbing`: on the den's face (`pos.y` holds), else on the ground under `pos.x`.
/// `out`: how much of it is out of the den, 0..1. `coat`: thirds (1..=3) of the way from one coat to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrawlAt {
    pub pos: V2,
    pub dir: f64,
    pub walking: bool,
    pub climbing: bool,
    pub out: f64,
    pub coat: (Coat, Coat, u8),
}

impl Crawl {
    /// None outside the crawl (then the octopus is in its den).
    pub fn at(&self, step: u64) -> Option<CrawlAt> {
        // Down, along the piece, to the rock, the pause, back to the piece, along it, up (`place::crawl`).
        let [down, _, over, _, back, _, up] = self.legs.as_slice() else { return None };
        if step < down.start_step || step >= up.end_step {
            return None;
        }
        let Walk { pos, dir, walking } = walk_at(&self.legs, step)?;
        let k = (step - down.start_step + 1).min(up.end_step - step);
        let near = (ROCK_NEAR / super::place::CRAWL_SPEED * STEP_HZ as f64) as u64;
        let changes = [
            (over.start_step, Coat::Own, Coat::Sand),
            (over.end_step.saturating_sub(near), Coat::Sand, Coat::Rock),
            (back.start_step + near, Coat::Rock, Coat::Sand),
            (back.end_step, Coat::Sand, Coat::Own),
        ];
        let coat = changes.iter().rev().find(|c| step >= c.0).map_or((Coat::Own, Coat::Own, 3), |&(s, a, b)| (a, b, ((step - s) / COAT_STEP + 1).min(3) as u8));
        let climbing = step < down.end_step || step >= up.start_step;
        Some(CrawlAt { pos, dir, walking: walking || climbing, climbing, out: (k as f64 / OUT_STEPS as f64).min(1.0), coat })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Leg, Move};
    use super::*;

    #[test]
    fn the_flounder_glides_low_between_its_spots_and_is_buried_otherwise() {
        let f = Flounder { spots: vec![100.0, 300.0], moves: vec![Move { start_step: 1000, from: 0, to: 1 }, Move { start_step: 9000, from: 1, to: 0 }] };
        assert_eq!((glide_steps(50.0), glide_steps(-200.0)), (60, 67));
        assert_eq!(f.at(999), Some(FlounderAt { x: 100.0, up: 0.0, dir: 1.0, gliding: false }));
        assert_eq!(f.at(1067), Some(FlounderAt { x: 300.0, up: 0.0, dir: 1.0, gliding: false }));
        assert_eq!(f.at(20_000), Some(FlounderAt { x: 100.0, up: 0.0, dir: -1.0, gliding: false }));
        let mut prev = f.at(999).unwrap();
        let mut top = 0.0f64;
        for step in 1000..1067 {
            let p = f.at(step).unwrap();
            assert!(p.gliding && p.x >= prev.x && p.x - prev.x < 5.0 && (0.0..=18.0).contains(&p.up), "step {step}: {p:?}");
            top = top.max(p.up);
            prev = p;
        }
        assert!(top > 17.9 && 300.0 - prev.x < 1.0, "peak {top}, last {prev:?}");
    }

    #[test]
    fn a_puff_bursts_at_each_end_of_a_glide_and_settles_in_1_2_s() {
        let f = Flounder { spots: vec![100.0, 300.0], moves: vec![Move { start_step: 1000, from: 0, to: 1 }] };
        assert_eq!(f.puffs(999), [None, None]);
        assert_eq!(f.puffs(1000), [Some((100.0, 0, 1000)), None]);
        assert_eq!(f.puffs(1036), [None, None]);
        assert_eq!(f.puffs(1067), [None, Some((300.0, 0, 1067))]);
        assert_eq!(f.puffs(1102), [None, Some((300.0, 35, 1067))]);
        assert_eq!(f.puffs(1103), [None, None]);
    }

    #[test]
    fn the_hermit_swaps_into_the_spare_shell_and_leaves_its_old_one() {
        let at = |x: f64| V2::new(x, 400.0);
        // Spare on the left: the walking zone is to its right, the new shell to its left.
        let legs = vec![Leg::walk(0, at(142.0), at(112.0), 3.0), Leg::pause(300, at(112.0), 180), Leg::walk(480, at(112.0), at(130.0), 3.0)];
        let h = Hermit { x0: 100.0, x1: 170.0, legs, spare_x: 112.0, swap: Some(300) };
        let (new, old) = (Some((112.0 - SPARE_SIDE, 1)), Some((112.0, 0)));
        let look = |s: u64| h.at(s).map(|a| (a.wears, a.lying));
        assert_eq!(look(0), Some((Some(0), [new, None])));
        assert_eq!(look(329), Some((Some(0), [new, None])));
        assert_eq!(look(330), Some((None, [old, new])));
        assert_eq!(look(389), Some((None, [old, new])));
        assert_eq!(look(390), Some((Some(1), [old, None])));
        assert_eq!(look(10_000), Some((Some(1), [old, None])));
        assert!(h.at(100).is_some_and(|a| a.dir == -1.0 && a.walking) && h.at(500).is_some_and(|a| a.dir == 1.0 && a.walking));
        assert!(h.at(300).is_some_and(|a| !a.walking && a.dir == -1.0));
        for s in 1..600 {
            let (a, b) = (h.at(s - 1).unwrap(), h.at(s).unwrap());
            assert!((a.x - b.x).abs() <= 0.2, "step {s}: {:.2} -> {:.2}", a.x, b.x);
        }
        let never = Hermit { swap: None, ..h };
        assert!((0..600).all(|s| never.at(s).is_some_and(|a| a.wears == Some(0) && a.lying == [new, None])));
    }

    #[test]
    fn the_octopus_changes_coat_on_the_sand_and_at_the_rock() {
        let (den, exit, edge, rock) = (V2::new(100.0, 380.0), V2::new(100.0, 400.0), V2::new(130.0, 400.0), V2::new(190.0, 402.0));
        let mut legs: Vec<Leg> = Vec::new();
        for (a, b) in [(den, exit), (exit, edge), (edge, rock), (rock, rock), (rock, edge), (edge, exit), (exit, den)] {
            let s = legs.last().map_or(750, |l| l.end_step);
            legs.push(if a == b { Leg::pause(s, a, 300) } else { Leg::walk(s, a, b, 6.0) });
        }
        let (over, back, up) = (legs[2], legs[4], legs[6]);
        let c = Crawl { exit, target_x: rock.x, legs };
        let coat = |s: u64| c.at(s).map(|a| a.coat);
        assert_eq!((coat(749), coat(up.end_step)), (None, None));
        assert_eq!(coat(over.start_step - 1), Some((Coat::Own, Coat::Own, 3)));
        assert_eq!([0, 19, 20, 40, 100].map(|k| coat(over.start_step + k)), [1, 1, 2, 3, 3].map(|t| Some((Coat::Own, Coat::Sand, t))));
        assert_eq!(coat(over.end_step - 50), Some((Coat::Sand, Coat::Rock, 1)));
        assert_eq!(coat(back.start_step), Some((Coat::Sand, Coat::Rock, 3)));
        assert_eq!(coat(back.start_step + 50), Some((Coat::Rock, Coat::Sand, 1)));
        assert_eq!(coat(up.end_step - 1), Some((Coat::Sand, Coat::Own, 3)));
        // It slides out of the den and back in, and only climbs on the den's face.
        let at = |s: u64| c.at(s).unwrap();
        assert!(at(750).out < 0.03 && at(794).out == 1.0 && at(up.end_step - 1).out < 0.03 && at(up.end_step - 45).out == 1.0);
        assert!(at(750).climbing && !at(over.start_step).climbing && at(up.start_step).climbing);
        assert!(at(over.start_step).dir == 1.0 && at(back.start_step).dir == -1.0 && !at(over.end_step + 5).walking);
    }
}
```

- [ ] **Step 4: `mod.rs`.**

```diff
@@ -4,2 +4,3 @@
 //! stay as they are). `Mode::Off` gives nothing and hashes nothing: the old tank.
+pub mod acts;
 mod place;
@@ -8,3 +9,3 @@
 pub use place::den_point;
-pub use timeline::{leg_at, windows, Leg, FIRST_STEP, LAST_STEP};
+pub use timeline::{leg_at, walk_at, windows, Leg, Walk, FIRST_STEP, LAST_STEP};
 
```

- [ ] **Step 5: `place.rs`.** Make `CRAWL_SPEED` `pub(super)`. Replace `const SPARE_INSET: f64 = 8.0;` by

```rust
pub(super) const SPARE_INSET: f64 = 12.0;
const END_INSET: f64 = 8.0;
```

  with a doc comment for each (the spare shell's middle from the range's end, room for the shell `SPARE_SIDE` beyond it;
  the walking zone's other end). Compute the zone as

```rust
let (lo, hi) = if spare_left { (spare_x + SPARE_ROOM, x1 - END_INSET) } else { (x0 + END_INSET, spare_x - SPARE_ROOM) };
```

  Run `cargo test --lib the_hermit_walks` → **red** (it asserts the 8 mm inset). In `tests.rs` import `SPARE_INSET` and
  replace the two `8.0` of that assertion with it. This follows the placement change; the rest of the test stays.
- [ ] **Step 6: `cli.rs`** prints the real end of each glide:

```diff
@@ -245,3 +245,3 @@
     use crate::calendar::Window;
-    use crate::sim::residents::Den;
+    use crate::sim::residents::{acts::glide_steps, Den, Move};
     use std::fmt::Write as _;
@@ -256,4 +256,5 @@
         let spots: Vec<String> = f.spots.iter().map(|x| format!("{x:.1}")).collect();
-        let moves: Vec<String> = f.moves.iter().map(|m| format!("{:.1}", secs(m.start_step))).collect();
-        let _ = writeln!(o, "flounder spots {} moves {} (3 s each)", spots.join(" "), moves.join(" "));
+        let end = |m: &Move| m.start_step + glide_steps(f.spots[usize::from(m.to)] - f.spots[usize::from(m.from)]);
+        let moves: Vec<String> = f.moves.iter().map(|m| format!("{:.1}-{:.1}", secs(m.start_step), secs(end(m)))).collect();
+        let _ = writeln!(o, "flounder spots {} moves {}", spots.join(" "), moves.join(" "));
     }
```

- [ ] **Step 7:** `cargo test` green, `tests/snapshots` unchanged, no build warning. `cargo run --release -- residents --fixture
  docked --seed 10 --resident flounder` prints `flounder spots 217.0 457.0 moves 575.3-578.0 1009.5-1012.2 1589.7-1592.3`.
  Commit `feat(sim): what the flounder, hermit crab and octopus are doing at a step`.

### Task 3: The flounder (model: `opus`)

**Files:** create `flounder.rs` and `floor_tests.rs` in `src/render/pixel/residents/`; modify `mod.rs`, `tests.rs`,
`lid_ring_tests.rs` there, and `src/render/pixel/mod.rs`.

- [ ] **Step 1: share the test helpers.** Move `edited` from `lid_ring_tests.rs` to `tests.rs` and add `forced_sim`.

  `tests.rs`:

```diff
@@ -11,3 +11,3 @@
 use crate::render::{Framebuffer, Renderer};
-use crate::sim::{Picks, ResidentKind, Residents, Sim, STEP_HZ};
+use crate::sim::{Picks, ResidentKind, Residents, Scene, Sim, STEP_HZ};
 use crate::world::World;
@@ -28,2 +28,16 @@
 }
+
+/// The scene of `seed` at `step` with `kinds` forced into it.
+pub(super) fn forced_sim(world: &World, seed: u64, step: u64, kinds: &[ResidentKind]) -> Sim {
+    Sim::with_residents(world.clone(), seed, step, LocalClock::none(), Picks { force: kinds.to_vec(), ..Picks::default() })
+}
+
+/// `state` with its scene edited.
+pub(super) fn edited(state: &State, edit: impl FnOnce(&mut Scene)) -> State {
+    let mut s = state.clone();
+    let mut scene = (*s.scene).clone();
+    edit(&mut scene);
+    s.scene = Arc::new(scene);
+    s
+}
 
```

  `lid_ring_tests.rs`:

```diff
@@ -3,4 +3,4 @@
 use super::ring::{at, cells, width};
-use super::tests::incremental_equals_full_with;
-use crate::calendar::{LocalClock, Window};
+use super::tests::{edited, forced_sim, incremental_equals_full_with};
+use crate::calendar::Window;
 use crate::render::pixel::events::tests::{canvas, differing};
@@ -8,5 +8,4 @@
 use crate::render::pixel::props::anchor;
-use crate::sim::{Picks, ResidentKind, Scene, Sim, State, SEGMENT_STEPS};
+use crate::sim::{ResidentKind, Sim, SEGMENT_STEPS};
 use crate::world::World;
-use std::sync::Arc;
 
@@ -17,13 +16,3 @@
 fn forced(world: &World, seed: u64, step: u64) -> Sim {
-    let picks = Picks { force: vec![ResidentKind::Lid, ResidentKind::Ring], ..Picks::default() };
-    Sim::with_residents(world.clone(), seed, step, LocalClock::none(), picks)
-}
-
-/// `state` with its scene edited.
-fn edited(state: &State, edit: impl FnOnce(&mut Scene)) -> State {
-    let mut s = state.clone();
-    let mut scene = (*s.scene).clone();
-    edit(&mut scene);
-    s.scene = Arc::new(scene);
-    s
+    forced_sim(world, seed, step, &[ResidentKind::Lid, ResidentKind::Ring])
 }
```

  `cargo test --lib lid_ring_tests` stays green.
- [ ] **Step 2: failing tests.** In `residents/mod.rs` add `mod flounder;` (a file with only its `//!` line) and
  `#[cfg(test)] mod floor_tests;`. Create `floor_tests.rs`:

```rust
//! Render tests for the floor walkers: flounder, hermit crab, octopus (phase 03).
use super::tests::{edited, forced_sim, incremental_equals_full_with};
use crate::render::pixel::events::tests::{canvas, differing};
use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
use crate::sim::{ResidentKind, State};
use crate::world::World;

/// Docked seed 10 holds all three when forced (`fishlock residents --fixture docked --seed 10 --resident flounder
/// --resident hermit --resident octopus`): the octopus in the chest, with a crawl, and a hermit that swaps.
const SEED: u64 = 10;
const ALL: [ResidentKind; 3] = [ResidentKind::Flounder, ResidentKind::Octopus, ResidentKind::Hermit];

/// Cells that change on each screen when `kind` is taken out of `on`.
fn changed(world: &World, on: &State, kind: ResidentKind) -> Vec<Vec<(i32, i32)>> {
    let off = edited(on, |s| match kind {
        ResidentKind::Flounder => s.residents.flounder = None,
        ResidentKind::Hermit => s.residents.hermit = None,
        _ => s.residents.octopus = None,
    });
    (0..world.screens.len()).map(|i| differing(&canvas(world, i, on, 12.0), &canvas(world, i, &off, 12.0))).collect()
}

/// Every changed cell lies within `reach` columns of `x` (mm), from `up` rows over the ground to 3 under it, on the one
/// screen whose canvas holds the ground row there. Returns how many cells changed on that screen.
fn only_near(world: &World, on: &State, kind: ResidentKind, x: f64, reach: i32, up: i32) -> usize {
    let mut own = 0;
    for (i, diff) in changed(world, on, kind).into_iter().enumerate() {
        let (cx, g, h, w) = with_env(on, &vp_of(world, i), |c, e| (e.col_round(x), e.ground_row(e.col_round(x)), c.h, c.w));
        if !(0..h).contains(&g) || !(0..w).contains(&cx) {
            assert!(diff.is_empty(), "{kind:?} screen {i} step {}: {} cells of a ghost", on.local_step, diff.len());
            continue;
        }
        for &(px, py) in &diff {
            assert!((px - cx).abs() <= reach && (g - up..=g + 3).contains(&py), "{kind:?} screen {i} step {}: ({px},{py}) away from ({cx},{g})", on.local_step);
        }
        own += diff.len();
    }
    own
}

/// Incremental frames equal full redraws through `ranges` on every screen that sees `x`.
fn incremental_near(world: &World, x: f64, ranges: &[(u64, u64)]) {
    let n = incremental_equals_full_with(world, 12.0, ranges, |e| e.sees(x, 10.0), &|s| forced_sim(world, SEED, s, &ALL));
    assert!(n >= ranges.len(), "no screen shows x {x}");
}

#[test]
fn the_flounder_shows_only_eyes_until_it_glides() {
    let world = world_of("docked");
    let first = forced_sim(&world, SEED, 0, &ALL).state;
    let f = first.scene.residents.flounder.clone().expect("a flounder");
    let m = f.moves[0];
    let (mut buried, mut glide) = (0, 0);
    for step in [m.start_step - 1, m.start_step + 30, m.start_step + 45, m.start_step + 300] {
        let on = forced_sim(&world, SEED, step, &ALL).state;
        let p = f.at(step).unwrap();
        if p.gliding {
            // 45 steps in, the first puff has settled and the second has not burst: only the body, up to 18 mm high.
            let n = if step == m.start_step + 45 { only_near(&world, &on, ResidentKind::Flounder, p.x, 13, 20) } else { changed(&world, &on, ResidentKind::Flounder).iter().map(Vec::len).sum() };
            assert!(n >= 40, "step {step}: {n} cells of a gliding flounder");
            glide += 1;
        } else {
            let n = only_near(&world, &on, ResidentKind::Flounder, p.x, 5, 2);
            assert!((1..=16).contains(&n), "step {step}: {n} cells show of a buried flounder");
            buried += 1;
        }
    }
    assert_eq!((buried, glide), (2, 2));
}

#[test]
fn incremental_equals_full_through_a_glide() {
    let world = world_of("docked");
    let f = forced_sim(&world, SEED, 0, &ALL).state.scene.residents.flounder.clone().expect("a flounder");
    let s = f.moves[0].start_step;
    incremental_near(&world, f.spots[0], &[(s - 3, s + 130)]);
}
```

  `cargo test --lib floor_tests` → `the_flounder_shows_only_eyes_until_it_glides` fails ("0 cells show").
  `incremental_equals_full_through_a_glide` is a guard: it passes before the code and must keep passing.
- [ ] **Step 3: the hooks.** In `residents/mod.rs` (tasks 4 and 5 add their lines):

```rust
/// Right after `creatures::eels`: what lies on the sand.
pub(super) fn after_eels(c: &mut Canvas, e: &Env, state: &State) {
    flounder::buried(c, e, state);
}

/// Right after `creatures::crab` (drawn or not), before the tufts: the walkers, in front of the fish.
pub(super) fn after_crab(c: &mut Canvas, e: &Env, state: &State) {
    flounder::gliding(c, e, state);
}
```

  In `render/pixel/mod.rs` call `residents::after_eels(&mut cur, &env, state);` right after `creatures::eels(...)`, and
  `residents::after_crab(&mut cur, &env, state);` right before `plants::tufts(...)`, **outside** the `if let Some(crab)`.
- [ ] **Step 4: `flounder.rs`**, the starter:

```rust
//! Flounder (spec 2.1): hidden in the sand with only its two eyes out; now and then it lifts off in a puff of sand,
//! glides low to another spot and settles. Where it is comes from `Flounder::at`, so this only draws.
use super::{put, tone, Canvas, Env, State};
use crate::render::pixel::ground::SAND;
use crate::rng::{mix, Rng};
use crate::sim::residents::acts::{FlounderAt, PUFF_STEPS};

/// (dark, base, light): the sand's own tones, a step darker than the sand it lies on.
const TONES: [u32; 3] = [SAND[1], SAND[2], SAND[4]];
const PUPIL: u32 = 0x1a1410;
const RIM: u32 = 0xfff6d8;
/// The body facing right, 22 x 5; `e` eyes, `c` their light rims. The fringe (last row) has two frames.
const BODY: [&str; 4] = ["...........ce..ce.....", ".....lllllllllllll....", "d..bblbbdbbblbbbdbbbl.", "ddbbbbdbbbbbbdbbbbbbbb"];
const FRINGE: [&str; 2] = ["d..d.dd.dd.dd.dd.dd.d.", "d.d.dd.dd.dd.dd.dd.d.."];
const W: i32 = 22;
const H: i32 = 5;
/// Steps per fringe frame (10 Hz).
const FRINGE_STEPS: u64 = 3;
/// The buried eyes, facing right: (columns ahead of the spot, rows over the sand's top row, colour). Each is 2 x 2 with
/// the pupil low and its light rim round it: a pupil on the skyline would read as a notch in the sand.
const EYES: [(i32, i32, u32); 8] = [(-3, 1, RIM), (-2, 1, RIM), (-3, 0, RIM), (-2, 0, PUPIL), (1, 1, RIM), (2, 1, RIM), (1, 0, RIM), (2, 0, PUPIL)];
/// A puff: this many grains, up to this far to the side and this high, in cells.
const GRAINS: u64 = 10;
const PUFF_SIDE: f64 = 13.0;
const PUFF_UP: f64 = 6.0;

/// The flounder and its ground row, on the screen whose canvas holds that row (`sees` checks x only).
fn here(c: &Canvas, e: &Env, state: &State) -> Option<(FlounderAt, i32, i32)> {
    let p = state.scene.residents.flounder.as_ref()?.at(state.local_step)?;
    let cx = e.col_round(p.x);
    let g = e.ground_row(cx);
    (e.sees(p.x, 40.0) && (0..c.h).contains(&g)).then_some((p, cx, g))
}

/// Mirrored column: `dx` cells ahead of `cx` for something facing `dir`.
fn ahead(cx: i32, dx: i32, dir: f64) -> i32 {
    if dir < 0.0 { cx - dx } else { cx + dx }
}

/// Buried: two eyes at the sand's top row, nothing else.
pub(super) fn buried(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, cx, g)) = here(c, e, state).filter(|h| !h.0.gliding) else { return };
    for (dx, up, col) in EYES {
        put(c, e, ahead(cx, dx, p.dir), g - up, col);
    }
}

/// Gliding: the body, its lowest row on the sand at both ends of the arc, and the puffs of sand.
pub(super) fn gliding(c: &mut Canvas, e: &Env, state: &State) {
    if let Some((p, cx, g)) = here(c, e, state).filter(|h| h.0.gliding) {
        let top = g - (p.up / e.f.ky).round() as i32 - (H - 1);
        let fringe = FRINGE[((state.local_step / FRINGE_STEPS) % 2) as usize];
        for (row, line) in BODY.iter().chain([&fringe]).enumerate() {
            for (col, &ch) in line.as_bytes().iter().enumerate() {
                if let Some(hex) = tone(ch, TONES, PUPIL, RIM) {
                    put(c, e, ahead(cx, col as i32 - W / 2, p.dir), top + row as i32, hex);
                }
            }
        }
    }
    let Some(f) = state.scene.residents.flounder.as_ref() else { return };
    for (x, k, key) in f.puffs(state.local_step).into_iter().flatten() {
        let cx = e.col_round(x);
        if !e.sees(x, 40.0) || !(0..c.h).contains(&e.ground_row(cx)) {
            continue;
        }
        let t = k as f64 / PUFF_STEPS as f64;
        for i in 0..GRAINS {
            // Every grain flies its own arc: out to the side, up and back down.
            let mut rng = Rng::new(mix(key, i));
            let (side, up, tone) = (rng.range(-PUFF_SIDE, PUFF_SIDE), rng.range(0.4, 1.0) * PUFF_UP, 2 + (rng.next_u64() % 3) as usize);
            let gx = cx + (side * (0.3 + 0.7 * t)).round() as i32;
            put(c, e, gx, e.ground_row(gx) - (up * 4.0 * t * (1.0 - t)).round() as i32, SAND[tone]);
        }
    }
}
```

  `cargo test --lib floor_tests` → green.
- [ ] **Step 5: design it.** What the starter gets wrong on renders: in flight it is a flat grey-brown plank that blends
  into the leaves, without a tail or a readable eye end; the puff is too thin to notice. Aim for a flat oval with a
  tapering tail, mottled sand tones a step darker than the sand, an edge fin that ripples, both eyes on the top edge at the
  front, and a puff that hides the moment the body appears and disappears. Buried, the eyes must read as eyes on a second
  look and as nothing on the first. You may change the rows, tones, `EYES` (within 5 columns and 2 rows of the spot), the
  puff's numbers and the fringe frames. Keep `W` at 22 or less and use the poses from `Flounder::at`.
  Look at docked seed 4 (400, 408.7-413 s, x 795 to 1023) and seed 10 (575-580 s), noon and 23:00.
- [ ] **Step 6:** `cargo test` green with `pixel.txt` unchanged, no warning; crops to the controller; then commit
  `feat(render): a flounder hides in the sand and glides to another spot`.

### Task 4: The hermit crab (model: `opus`)

**Files:** create `src/render/pixel/residents/hermit.rs`; modify `residents/mod.rs`, `residents/floor_tests.rs`,
`tests/snapshots/pixel.txt`.

- [ ] **Step 1: failing tests.** `mod hermit;` (doc-only file) in `residents/mod.rs`; append to `floor_tests.rs`:

```rust
#[test]
fn the_hermit_and_its_shells_stay_on_their_floor() {
    let world = world_of("docked");
    let first = forced_sim(&world, SEED, 0, &ALL).state;
    let h = first.scene.residents.hermit.clone().expect("a hermit");
    let swap = h.swap.expect("a swap");
    for step in [3000, swap + 15, swap + 60, swap + 100, swap + 150, swap + 400] {
        let on = forced_sim(&world, SEED, step, &ALL).state;
        let reach = ((h.x1 - h.x0) / 2.0 / 1.35) as i32 + 6;
        let n = only_near(&world, &on, ResidentKind::Hermit, (h.x0 + h.x1) / 2.0, reach, 16);
        assert!(n >= 25, "step {step}: only {n} cells of a hermit and a shell");
    }
}

#[test]
fn incremental_equals_full_through_a_shell_swap() {
    let world = world_of("docked");
    let h = forced_sim(&world, SEED, 0, &ALL).state.scene.residents.hermit.clone().expect("a hermit");
    let s = h.swap.expect("a swap");
    incremental_near(&world, h.spare_x, &[(s - 10, s + 190)]);
}
```

  `cargo test --lib floor_tests` → `the_hermit_and_its_shells_stay_on_their_floor` fails ("only 0 cells"). The incremental
  test is a guard.
- [ ] **Step 2: `hermit.rs`**, the starter. `after_eels` also calls `hermit::shells(c, e, state);`, `after_crab` also calls
  `hermit::crab(c, e, state);` after the flounder.

```rust
//! Hermit crab (spec 2.6): a shell with a small crab in front, walking the sand; once in a while it swaps into the
//! spare shell. Where it is and what it wears come from `Hermit::at`.
use super::{put, tone, Canvas, Env, State};
use crate::sim::STEP_HZ;

/// (dark, base, light) of the two shells: the tan spiral it starts in, and the violet round one.
const SHELLS: [[u32; 3]; 2] = [[0x7a4e2c, 0xc08a52, 0xf0cf98], [0x6a3a72, 0xb06ab4, 0xf0b8e0]];
/// Facing right, 6 x 5; `c` the mouth's dark.
const SHELL: [[&str; 5]; 2] = [[".ll...", "dbbll.", ".dbbbl", "..dbbc", "...ddc"], ["..ll..", ".blbl.", "dbblbb", "dbbbbc", ".dddc."]];
const MOUTH: u32 = 0x2a1a18;
/// Claw, face and legs ahead of the shell, in two walking frames, 3 x 5; `e` the eye.
const CRAB: [u32; 3] = [0x9c3c22, 0xdc6a3a, 0xffa86a];
const FRONT: [[&str; 5]; 2] = [[".e.", ".b.", "bbl", "bbb", "d.d"], [".e.", ".b.", "bbl", "bbb", ".d."]];
/// Out of its shell: the soft pink body behind the same front, 4 x 2.
const SOFT: [u32; 3] = [0xc86a6a, 0xf0a0a0, 0xffd0c8];
const TAIL: [&str; 2] = [".lbb", "dbbb"];
const EYE: u32 = 0x120c10;
const SINK: i32 = 1;
/// Steps per walking frame (4 Hz).
const LEG_STEPS: u64 = STEP_HZ / 4;

/// Draws `rows` facing `dir`, its first column `dx` cells ahead of `cx`, its last row on `y`.
#[allow(clippy::too_many_arguments)]
fn sprite(c: &mut Canvas, e: &Env, rows: &[&str], cx: i32, dx: i32, y: i32, dir: f64, tones: [u32; 3]) {
    for (row, line) in rows.iter().enumerate() {
        for (col, &ch) in line.as_bytes().iter().enumerate() {
            let Some(hex) = tone(ch, tones, EYE, MOUTH) else { continue };
            let d = dx + col as i32;
            put(c, e, if dir < 0.0 { cx - d } else { cx + d }, y - (rows.len() as i32 - 1 - row as i32), hex);
        }
    }
}

/// The feet row under `x`, if this screen's canvas holds the ground there (`sees` checks x only).
fn foot(c: &Canvas, e: &Env, x: f64) -> Option<(i32, i32)> {
    let cx = e.col_round(x);
    let g = e.ground_row(cx);
    (e.sees(x, 20.0) && (0..c.h).contains(&g)).then_some((cx, (g + SINK).min(c.h - 1)))
}

/// The empty shells on the sand.
pub(super) fn shells(c: &mut Canvas, e: &Env, state: &State) {
    let Some(h) = state.scene.residents.hermit.as_ref().and_then(|h| h.at(state.local_step)) else { return };
    for (x, kind) in h.lying.into_iter().flatten() {
        let (Some((cx, y)), Some(rows), Some(&tones)) = (foot(c, e, x), SHELL.get(usize::from(kind)), SHELLS.get(usize::from(kind))) else { continue };
        sprite(c, e, rows, cx, -3, y, 1.0, tones);
    }
}

/// The crab, in its shell or out of it.
pub(super) fn crab(c: &mut Canvas, e: &Env, state: &State) {
    let Some(h) = state.scene.residents.hermit.as_ref().and_then(|h| h.at(state.local_step)) else { return };
    let Some((cx, y)) = foot(c, e, h.x) else { return };
    let frame = if h.walking { ((state.local_step / LEG_STEPS) % 2) as usize } else { 0 };
    match h.wears.map(usize::from).and_then(|k| Some((SHELL.get(k)?, SHELLS.get(k)?))) {
        Some((rows, &tones)) => sprite(c, e, rows, cx, -3, y, h.dir, tones),
        None => sprite(c, e, &TAIL, cx, -1, y, h.dir, SOFT),
    }
    sprite(c, e, &FRONT[frame], cx, 3, y, h.dir, CRAB);
}
```

  Tests green. The ground-row test in `foot` matters: without it a hermit on the laptop shows on the bottom row of the
  screen above (checked: the test fails).
- [ ] **Step 3: design it.** On renders the starter's size and the swap work, but the shells are hard to tell from pebbles
  and the crab's front is an orange blob. Aim for a clear spiral on the tan shell, a clearly different violet round one,
  a visible eye stalk and claw, legs that step, and a soft pink body that reads as naked during the 2 s crossing. Shell at
  most 6 x 5, whole animal at most 10 wide. Look at docked seed 10, x 830: 20, 728.5, 729.5, 731, 731.6, 733 and 745 s.
- [ ] **Step 4: re-bless.** `cargo test --test snapshot` fails on the first wide-right hash only (any other change is a
  bug). Render `cargo run --release -- render-png --fixture wide-right --seed 7 --secs 30 --hour 12 --out
  /tmp/fishlock-p03/snap-hermit`, open `screen0.png` round x 57 mm (about column 246 of 3440), then
  `UPDATE_SNAPSHOTS=1 cargo test --test snapshot`.
- [ ] **Step 5:** `cargo test` green, no warning; crops to the controller; commit
  `feat(render): a hermit crab walks the sand and swaps shells`.

### Task 5: The octopus (model: `opus`)

**Files:** create `src/render/pixel/residents/octopus.rs`; modify `src/render/pixel/props/wreck.rs`, `residents/mod.rs`,
`residents/floor_tests.rs`, `tests/snapshots/pixel.txt`.

- [ ] **Step 1: the hull says which cells are its hole.** In `wreck.rs`, without changing a pixel:

```diff
@@ -73,2 +73,16 @@
 
+/// The hole's cells, walked once per process like `glass`.
+pub fn hole() -> &'static [(i32, i32)] {
+    static ALL: std::sync::OnceLock<Vec<(i32, i32)>> = std::sync::OnceLock::new();
+    ALL.get_or_init(|| {
+        let mut out = Vec::new();
+        hull(&mut |x, y, _, part| {
+            if part == Part::Hole {
+                out.push((x - CENTRE as i32, y));
+            }
+        });
+        out
+    })
+}
+
 /// The four porthole glasses, in local cells (the module's `off` applied): the cells where the hull
@@ -77,4 +91,4 @@
     let mut out: [Vec<(i32, i32)>; 4] = Default::default();
-    hull(&mut |x, y, _, glass| {
-        if let Some(i) = glass {
+    hull(&mut |x, y, _, part| {
+        if let Part::Glass(i) = part {
             out[i].push((x - CENTRE as i32, y));
@@ -85,6 +99,14 @@
 
+/// What a hull cell shows, for the overlays: porthole glass (by index), the hole in the side (its bared ribs too), or
+/// anything else.
+#[derive(Clone, Copy, PartialEq, Eq)]
+enum Part {
+    Hull,
+    Glass(usize),
+    Hole,
+}
+
 /// Planked hull in the ship's own (u, v) frame: top edge, keel, planks, joints, hole, portholes, moss.
-/// Calls `put(x, y, colour, porthole)` for every cell, in mockup cells (before `off`); `porthole` is
-/// the index of the glass that cell shows, if it shows one.
-fn hull(put: &mut dyn FnMut(i32, i32, Rgb, Option<usize>)) {
+/// Calls `put(x, y, colour, part)` for every cell, in mockup cells (before `off`).
+fn hull(put: &mut dyn FnMut(i32, i32, Rgb, Part)) {
     let a = -0.13f64;
@@ -126,3 +148,3 @@
             let mut c = wood(s as usize);
-            let mut glass = None;
+            let mut part = if hole < 0.95 { Part::Hole } else { Part::Hull };
             for (i, pu) in [-58.0, -26.0, 42.0, 54.0].into_iter().enumerate() {
@@ -131,6 +153,6 @@
                     c = wood(0);
-                    glass = Some(i);
+                    part = Part::Glass(i);
                 } else if d < 3.3 {
                     c = hex(0xb98a3a);
-                    glass = None;
+                    part = Part::Hull;
                 }
@@ -139,5 +161,7 @@
                 c = hex(MOSS[if s > 3 { 2 } else if s > 2 { 1 } else { 0 }]);
-                glass = None;
+                if part != Part::Hole {
+                    part = Part::Hull;
+                }
             }
-            put(xx, yy, c, glass);
+            put(xx, yy, c, part);
         }
```

  Hold back `hole()` until step 3 (its first user), so this commit has no unused function.
- [ ] **Step 2: prove no pixel moved.** `cargo build --release`, then this **bash** script must print only `IDENTICAL`:

```bash
#!/usr/bin/env bash
cd /home/israel/projects/fishlock
for f in docked row3; do for s in 1 2 3 4 5 6; do for h in 12 23; do
  D=/tmp/fishlock-p03/cmp/$f-$s-$h
  for b in /tmp/fishlock-p03/fishlock.before target/release/fishlock; do
    $b render-png --fixture $f --seed $s --secs 20 --hour $h --no-residents --out $D-$(basename $b) >/dev/null || exit 1
  done
  diff -rq $D-fishlock.before $D-fishlock || exit 1
done; done; done
echo IDENTICAL
```

  `cargo test --lib props` green. Commit `refactor(render): the wreck's hull tells its hole from its glass`.
- [ ] **Step 3: failing tests.** Add `hole()`, `mod octopus;` (doc-only) and these to `floor_tests.rs`, with
  `use super::octopus::{gaze, ARM_TIP, HOLE_EYES};`, `use crate::calendar::Window;`,
  `use crate::render::pixel::props::{anchor, wreck};`, `use crate::sim::residents::{den_point, Den};` and `SEGMENT_STEPS,
  STEP_HZ` from `crate::sim`:

```rust
/// Docked seed 14: the octopus in the wreck, with a crawl.
const WRECK_SEED: u64 = 14;

#[test]
fn the_octopus_crawls_near_its_plan_and_comes_out_of_its_den_bit_by_bit() {
    let world = world_of("docked");
    for seed in [SEED, WRECK_SEED] {
        let kinds = [ResidentKind::Octopus];
        let c = forced_sim(&world, seed, 0, &kinds).state.scene.residents.octopus.clone().and_then(|o| o.crawl).expect("a crawl");
        let (start, end) = (c.legs[0].start_step, c.legs[6].end_step);
        let mut n = Vec::new();
        for step in [start - 1, start, start + 60, c.legs[2].start_step + 30, c.legs[3].start_step + 30, end] {
            let on = forced_sim(&world, seed, step, &kinds).state;
            let x = c.at(step).map_or(c.exit.x, |a| a.pos.x);
            n.push(only_near(&world, &on, ResidentKind::Octopus, x, 8, 32));
        }
        assert!(n[0] == 0 && n[5] == 0, "seed {seed}: drawn outside its crawl: {n:?}");
        assert!(n[1] < 12 && n[2] >= 25 && n[3] >= 25, "seed {seed}: {n:?}");
    }
}

#[test]
fn the_octopus_peeks_from_its_den_and_eleven_eleven_wins_on_the_chest() {
    let world = world_of("docked");
    for (seed, chest) in [(SEED, true), (WRECK_SEED, false)] {
        let o = forced_sim(&world, seed, 0, &[ResidentKind::Octopus]).state.scene.residents.octopus.clone().expect("an octopus");
        let i = match o.den {
            Den::Chest(i) => i,
            Den::Wreck(i) => i,
        };
        assert_eq!(matches!(o.den, Den::Chest(_)), chest);
        let on = forced_sim(&world, seed, o.peeks[0].start_step + 30, &[ResidentKind::Octopus]).state;
        let x = on.scene.pieces[i].x;
        assert!(only_near(&world, &on, ResidentKind::Octopus, x, 18, 40) >= 6, "seed {seed}: no eyes");
        let before = forced_sim(&world, seed, o.peeks[0].start_step - 1, &[ResidentKind::Octopus]).state;
        assert_eq!(only_near(&world, &before, ResidentKind::Octopus, x, 0, 0), 0, "seed {seed}: eyes before the peek");
        let minute = edited(&on, |s| s.events.elevens = vec![Window { start_step: 0, end_step: SEGMENT_STEPS }]);
        let n = only_near(&world, &minute, ResidentKind::Octopus, x, 18, 40);
        assert_eq!(n == 0, chest, "seed {seed}: {n} cells during 11:11");
    }
}

#[test]
fn the_gaze_shifts_a_cell_every_6_to_12_s() {
    for start in [600u64, 5005, 31_337] {
        let w = Window { start_step: start, end_step: start + 90 * STEP_HZ };
        let shifts: Vec<u64> = (start + 1..w.end_step).filter(|&s| gaze(&w, s) != gaze(&w, s - 1)).collect();
        assert!((start..w.end_step).all(|s| (0..=1).contains(&gaze(&w, s))));
        assert!(shifts.len() >= 7 && shifts[0] - start >= 6 * STEP_HZ, "{shifts:?}");
        assert!(shifts.windows(2).all(|p| (6 * STEP_HZ..=12 * STEP_HZ).contains(&(p[1] - p[0]))), "{shifts:?}");
    }
}

/// The eyes lie in the hull's hole at either gaze, the arm tip starts in it and hangs over its rim, and the sim's den
/// point (which knows nothing of the drawing) is the hole's middle.
#[test]
fn the_wrecks_den_is_the_hole_the_hull_draws() {
    let hole = wreck::hole();
    assert_eq!(hole.len(), 234);
    for dx in 0..=6 {
        for dy in 0..=1 {
            assert!(hole.contains(&(HOLE_EYES.0 + dx, HOLE_EYES.1 + dy)), "eye cell {dx},{dy} is not in the hole");
        }
    }
    assert!(hole.contains(&ARM_TIP[0].0) && !hole.contains(&ARM_TIP[1].0), "the arm tip curls over the rim");
    let world = world_of("docked");
    let s = forced_sim(&world, WRECK_SEED, 0, &[ResidentKind::Octopus]).state;
    let Some(Den::Wreck(i)) = s.scene.residents.octopus.as_ref().map(|o| o.den) else { panic!("no wreck den") };
    let (den, p) = (den_point(&s.scene, &s.terrain, Den::Wreck(i)).unwrap(), s.scene.pieces[i]);
    let k = (0..world.screens.len()).find(|&k| world.screens[k].visible.contains_x(p.x) && world.screens[k].visible.bottom() > den.y).unwrap();
    let (dx, dy) = with_env(&s, &vp_of(&world, k), |_, e| {
        let (ax, ay) = anchor(e.f, e.terrain, &p);
        (e.col_round(den.x) - ax, e.f.first_row(den.y) - ay)
    });
    let n = hole.len() as f64;
    let mid = hole.iter().fold((0.0, 0.0), |a, c| (a.0 + f64::from(c.0) / n, a.1 + f64::from(c.1) / n));
    let side = if p.flip { -1.0 } else { 1.0 };
    assert!((f64::from(dx) - side * mid.0).abs() <= 2.0 && (f64::from(dy) - mid.1).abs() <= 2.0, "den ({dx},{dy}), hole {mid:?}");
}

#[test]
fn incremental_equals_full_through_a_peek_and_a_crawl() {
    let world = world_of("docked");
    let o = forced_sim(&world, SEED, 0, &ALL).state.scene.residents.octopus.clone().expect("an octopus");
    let (c, w) = (o.crawl.expect("a crawl"), o.peeks[0]);
    let (out, home) = (c.legs[0].start_step, c.legs[6].end_step);
    incremental_near(&world, c.exit.x, &[(out - 3, out + 60), (home - 60, home + 3), (w.start_step - 3, w.start_step + 3), (w.end_step - 3, w.end_step + 3)]);
    // Its coat turns the rock's as it gets there.
    incremental_near(&world, c.target_x, &[(c.legs[2].end_step - 60, c.legs[2].end_step + 10)]);
}
```

  `cargo test --lib floor_tests` → does not compile (`gaze`, `ARM_TIP`, `HOLE_EYES`). The incremental test is a guard.
- [ ] **Step 4: `octopus.rs`**, the starter. `after_details` calls `octopus::peek(c, e, state);` right after `lid::draw` (they
  never share a chest: both claim it), `after_crab` calls `octopus::crawl(c, e, state);` last.

```rust
//! Octopus (spec 2.2): two eyes in the chest's crack or the wreck's hole, and now and then a crawl to a rock and back,
//! its colour turning to the sand's and the rock's. The crawl comes from `Crawl::at`.
use super::{elevens_on, hex, put, Canvas, Env, State};
use crate::calendar::Window;
use crate::render::pixel::elevens::{chest_lid, crack};
use crate::render::pixel::ground::{ROCK, SAND};
use crate::render::pixel::light::{mix, Rgb};
use crate::render::pixel::props::{anchor, place, wreck};
use crate::rng::mix as mix_seed;
use crate::sim::residents::acts::Coat;
use crate::sim::residents::Den;
use crate::sim::{Piece, STEP_HZ};

/// The crack's dark behind its eyes.
const CRACK_DARK: u32 = 0x120a10;
const CRACK_A: f32 = 0.9;
/// Two rows: with one, an eye has no room for a rim and a pupil (measured on renders).
const PEEK_OPEN: i32 = 2;
const EYE: u32 = 0xf4ecc8;
const PUPIL: u32 = 0x140c14;
/// (dark, base, light) of its own coat; the others are the sand's and the rock's tones.
const OWN: [u32; 3] = [0x7a2a20, 0xb8503a, 0xe88a64];
/// Two eyes of 2 x 2, 2 cells apart: (column, row down, colour) from the left eye's top-left cell, the pupil low.
const EYES: [(i32, i32, u32); 8] = [(0, 0, EYE), (1, 0, EYE), (0, 1, EYE), (1, 1, PUPIL), (4, 0, EYE), (5, 0, EYE), (4, 1, EYE), (5, 1, PUPIL)];
/// Its gaze shifts a cell every 6-12 s.
const GAZE_KEY: u64 = 0x0C70_9A2E;
/// Facing right, 11 x 10: mantle leaning back (6 rows), then the arms in two frames.
const MANTLE: [&str; 6] = ["..lll......", ".lbbbl.....", ".bbbbbl....", ".dbbbbeb...", "..dbbbbb...", "...dbbbb..."];
const ARMS: [[&str; 4]; 2] = [["..dbbbbbb..", ".db.bd.bb..", "db.db.db.b.", "d..d..d...b"], ["..dbbbbbb..", "..bd.bb.bd.", ".db.db.b..b", ".d..d...b.."]];
const H: i32 = 10;
const SINK: i32 = 1;
/// Steps per arm frame (5 Hz).
const ARM_STEPS: u64 = 6;

/// 0 or 1: which way it looks `step` into the peek `w`. At most a dozen shifts in the longest peek (90 s).
pub(super) fn gaze(w: &Window, step: u64) -> i32 {
    let (mut at, mut side) = (w.start_step, 0);
    for i in 0..16u64 {
        at += (6 + mix_seed(w.start_step ^ GAZE_KEY, i) % 7) * STEP_HZ;
        if step < at {
            break;
        }
        side ^= 1;
    }
    side
}

/// The den's piece, if this screen's canvas holds its ground row.
fn den<'a>(c: &Canvas, e: &Env, state: &'a State, i: usize) -> Option<(&'a Piece, i32, i32)> {
    let p = state.scene.pieces.get(i)?;
    let (ax, ay) = anchor(e.f, e.terrain, p);
    (e.sees(p.x, p.footprint().0 / 2.0 + 10.0) && (0..c.h).contains(&ay)).then_some((p, ax, ay))
}

/// The eyes in the den, while it peeks. In the chest the calendar's lid wins during 11:11.
pub(super) fn peek(c: &mut Canvas, e: &Env, state: &State) {
    let Some(o) = state.scene.residents.octopus.as_ref() else { return };
    let Some(w) = o.peeks.iter().find(|w| w.contains(state.local_step)) else { return };
    let g = gaze(w, state.local_step);
    match o.den {
        Den::Chest(i) => {
            let Some((p, ax, ay)) = den(c, e, state, i).filter(|_| !elevens_on(state)) else { return };
            chest_lid(c, e, p, PEEK_OPEN, (hex(CRACK_DARK), CRACK_A));
            let cells = crack(ax, ay, p.flip, PEEK_OPEN);
            for (dx, dy, col) in EYES {
                // `crack` lists each of the lid's 22 columns top cell first, `PEEK_OPEN` cells a column.
                if let Some(&(x, y)) = cells.get((PEEK_OPEN * (8 + g + dx) + dy) as usize) {
                    put(c, e, x, y, col);
                }
            }
        }
        Den::Wreck(i) => {
            let Some((p, ax, ay)) = den(c, e, state, i) else { return };
            let (x0, y0) = HOLE_EYES;
            for (dx, dy, col) in EYES {
                let cell = (x0 + g + dx, y0 + dy);
                if !wreck::hole().contains(&cell) {
                    continue;
                }
                let (x, y) = place(ax, ay, p.flip, cell);
                put(c, e, x, y, col);
            }
            for (cell, col) in ARM_TIP {
                let (x, y) = place(ax, ay, p.flip, cell);
                put(c, e, x, y, col);
            }
        }
    }
}
/// In the wreck's hole, local cells: the left eye, and the arm tip curling over its lower rim.
pub(super) const HOLE_EYES: (i32, i32) = (-8, -12);
pub(super) const ARM_TIP: [((i32, i32), u32); 2] = [((1, -8), OWN[1]), ((2, -7), OWN[2])];

fn tones(coat: Coat) -> [Rgb; 3] {
    match coat {
        Coat::Own => OWN.map(hex),
        Coat::Sand => [SAND[0], SAND[2], SAND[4]].map(hex),
        Coat::Rock => [ROCK[1], ROCK[3], ROCK[5]].map(hex),
    }
}

/// The crawl: on the den's face where the plan says, else with its arms on the sand.
pub(super) fn crawl(c: &mut Canvas, e: &Env, state: &State) {
    let Some(p) = state.scene.residents.octopus.as_ref().and_then(|o| o.crawl.as_ref()).and_then(|k| k.at(state.local_step)) else { return };
    let cx = e.col_round(p.pos.x);
    let g = e.ground_row(cx);
    if !e.sees(p.pos.x, 20.0) || !(0..c.h).contains(&g) {
        return;
    }
    let foot = if p.climbing { e.f.first_row(p.pos.y).min(g) } else { g } + SINK;
    let (a, b, k) = p.coat;
    let (ta, tb) = (tones(a), tones(b));
    let coat = [0, 1, 2].map(|i| mix(ta[i], tb[i], f64::from(k) / 3.0));
    let frame = if p.walking { ((state.local_step / ARM_STEPS) % 2) as usize } else { 0 };
    // Coming out of the den it shows from the top down.
    let shown = (p.out * f64::from(H)).ceil() as i32;
    for (row, line) in MANTLE.iter().chain(&ARMS[frame]).enumerate().take(shown.max(0) as usize) {
        for (col, &ch) in line.as_bytes().iter().enumerate() {
            let col_rgb = match ch {
                b'd' => coat[0],
                b'b' => coat[1],
                b'l' => coat[2],
                b'e' => hex(PUPIL),
                _ => continue,
            };
            let d = col as i32 - 5;
            let x = if p.dir < 0.0 { cx - d } else { cx + d };
            e.pl(c, f64::from(x), f64::from(foot - shown + 1 + row as i32), col_rgb);
        }
    }
}
```

  Tests green.
- [ ] **Step 5: design it.** On renders the wreck peek already reads well. The chest peek does not yet: the lid floats well
  above the gold, so the eyes hang under it against open water. Make them read as something looking out of the chest,
  still with `elevens::chest_lid` and your own `PEEK_OPEN` and crack colour. The crawler is a leaning blob: aim for a
  round mantle, one clear eye, and arms that spread and curl over two frames. The rock coat must almost vanish against
  the boulder. Size at most 11 x 10. Look at docked seed 10 (chest, x 903-975): 25.1, 25.7, 27, 32, 40, 45, 58, 76, 190 and
  230 s; seed 14 (wreck, x 343-531): 26, 35, 45, 60, 174 and 200 s; noon and 23:00.
- [ ] **Step 6: re-bless** as in task 4: the first wide-right hash only; the octopus is by the chest near x 547 mm.
- [ ] **Step 7:** `cargo test` green, no warning; crops to the controller; commit
  `feat(render): an octopus peeks from the wreck or the chest and crawls to a rock`.

### Task 6: Cost gate (model: `sonnet`)

**Files:** `tests/cost.rs`.

- [ ] **Step 1:** add the kinds. The start steps follow spec 5; the flounder and the hermit need seeds past 10. The
  first three seeds of the other kinds stay the same:

```diff
@@ -316,3 +316,3 @@
 /// The kinds drawn so far; phases 03-04 add theirs.
-const DRAWN: [ResidentKind; 5] = [ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost, ResidentKind::Lid, ResidentKind::Ring];
+const DRAWN: [ResidentKind; 8] = [ResidentKind::Flounder, ResidentKind::Octopus, ResidentKind::Hermit, ResidentKind::Starfish, ResidentKind::Seahorses, ResidentKind::Ghost, ResidentKind::Lid, ResidentKind::Ring];
 
@@ -327,3 +327,3 @@
         let forced = Picks { force: vec![kind], ..Picks::default() };
-        let seeds: Vec<(u64, Sim)> = (1..=10u64)
+        let seeds: Vec<(u64, Sim)> = (1..=40u64)
             .map(|seed| (seed, Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), forced.clone())))
@@ -332,3 +332,3 @@
             .collect();
-        assert_eq!(seeds.len(), 3, "{kind:?}: fewer than three of seeds 1-10 hold it");
+        assert_eq!(seeds.len(), 3, "{kind:?}: fewer than three of seeds 1-40 hold it");
         for (seed, sim) in seeds {
@@ -337,2 +337,17 @@
                 ResidentKind::Ghost => out.push((kind, 23.0, seed, r.ghost.as_ref().unwrap().glows[0].start_step - 30)),
+                ResidentKind::Flounder | ResidentKind::Hermit | ResidentKind::Octopus => {
+                    let starts = match kind {
+                        ResidentKind::Flounder => vec![r.flounder.as_ref().unwrap().moves[0].start_step - 30],
+                        ResidentKind::Hermit => vec![3_000, r.hermit.as_ref().unwrap().swap.map_or(9_000, |s| s - 30)],
+                        _ => {
+                            let o = r.octopus.as_ref().unwrap();
+                            let crawl = o.crawl.as_ref().map(|c| c.legs[2].start_step - 30);
+                            std::iter::once(o.peeks[0].start_step - 30).chain(crawl).collect()
+                        }
+                    };
+                    for start in starts {
+                        out.push((kind, 12.0, seed, start));
+                        out.push((kind, 23.0, seed, start));
+                    }
+                }
                 ResidentKind::Lid | ResidentKind::Ring => {
```

  Update the doc comments of `DRAWN` and `resident_cases` (which windows, seeds 1-40).
- [ ] **Step 2:** `cargo test --release --test cost drawn_residents_stay_inside_the_cost_gates -- --nocapture` (about 130 s). Keep
  the table. If only a p99 fails, run it once more on a quiet machine. Then `cargo test --release --test cost --
  --ignored --nocapture record_resident` for the FACTS rows.
- [ ] **Step 3: expected result: red on `Flounder ... seed 10 screen 1` only** (about 8.08% and 8.27%). Confirm it is the
  tank: the recorder's Off column, or the same run with `Mode::Off`, gives the same number on that screen. Any other mean
  over a limit is a real failure of this phase: fix the drawing.
- [ ] **Step 4:** report **BLOCKED** to the controller with the table and the proposal under "For the controller". Do not commit
  a gate that hides it. Tasks 1-5 stay committed and `cargo test` (debug) stays green.

### Task 7: Look, docs, gate, install (controller)

- [ ] **By eye:** the three kinds forced, noon and 23:00, on `docked` (seeds 4, 10, 14), `row3` (seed 2 holds all three) and
  `mobile` (seed 8 hermit, seed 18 chest crawl, seed 79 flounder and hermit). Crops in
  `~/.cache/fishlock-renders/residents-03/`.
- [ ] **Docs:** README "Hidden residents" (eight kinds draw; still missing: cleaner station, baby fish); `00-index.md` "Phase 03
  deviations" (the Decisions above, plus tuning); `FACTS.md` (cost rows, good seeds, the seed 10 finding).
- [ ] **Gate:** an opus reviewer gets `git diff <plan commit>..HEAD`, this file, spec 2.1, 2.2, 2.6, 3, 5, 7 and the crops.
  Then `cargo test`, `cargo test --release --test cost`, `cargo test --release --test budget`, `cargo clippy --all-targets`.
- [ ] **Install:** `scripts/install.sh`, only once the cost question is settled; it fails otherwise.
- [ ] **Progress:** status, commits, numbers, handover; push with `GH_TOKEN=$(gh auth token -u israelglar) git push`.

## For the controller

1. **Cost gate, needs Israel.** The quiet tank itself passes 8% in some scenes the gate never ran. Proposal: (a) the
   resident gate judges the mean only on the screen where the forced resident draws; (b) the tank's own excess becomes a
   finding of its own: widen `damage_and_draw_time_stay_inside_the_cost_gates` past seeds 1-6 and reduce the tank's
   damage (kelp and fish dominate, see FACTS). (a) changes a gate's rule and (b) changes the old tank's pinned pixels, so
   neither is an implementer's call. Until he answers, mark the phase `blocked` with tasks 1-5 done and do not install.
2. **Crawl timing.** Crawls almost always start 25 s after a scene begins, which is predictable for something meant to be
   a surprise. This plan keeps it, because the spec asks for the first gap that fits. Drawing one of the fitting gaps at
   random is a few lines in `fit_crawl` if Israel wants it.

## Review amendments (these win over the task text above)

- Task 1: also add a test that fails without the `distinct` call in the callers (e.g. pinned seed 10 docked flounder
  spots, and a pinned hermit `x0` for a seed where the repeat changes it). The `distinct` unit test alone cannot.
- Task 2: update the "A 3 s lift-off" doc comment in `sim/residents/mod.rs`; make `place::SWAP_SECS` `pub(super)` and derive
  `acts::SWAP_END` from it.
- Tasks 3-5: render-side random keys (`GAZE_KEY`, the puffs) are `*_LANE` constants with unused values, mixed with the
  scene seed, so the uniqueness test sees them and two scenes do not share grains.
- Task 6: the red diff is not committed; revert `tests/cost.rs` after recording the table. Task 7 does not install until the
  diff is reapplied and green. The plan check measured the same seed 10 numbers, and 3 of 240 `Mode::Off` runs over 8%
  (seed 8 8.16, seed 20 8.25, seed 23 8.52; seeds 1-40, starts 3000/9001/17777, 23:00).
