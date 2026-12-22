//! The birthday heart (spec 3.4): at the start of a scheduled window the sim picks a schooling species, a centre and up
//! to 30 fish and gives each fish a point on a heart curve; the fish gather there, hold, then scatter. The run lives in
//! `State::heart` (hashed) until its hold ends. Pure: decided from the fish positions, no RNG.
use super::step::{confine, turn_to};
use super::water::Water;
use super::{Fish, Species, State, DT, STEP_HZ};
use crate::geom::{RectMm, V2};
use crate::terrain::Terrain;
use std::f64::consts::TAU;

/// The gather (6 s) and the hold (5 s): a window is their sum.
pub const HEART_GATHER_STEPS: u64 = 6 * STEP_HZ;
pub const HEART_HOLD_STEPS: u64 = 5 * STEP_HZ;
const GATHER_SPEED: f64 = 4.0; // x cruise, the gather's cap (spec 3.4)
const REACH_SHARE: f64 = 0.7; // reach = REACH_SHARE * GATHER_SPEED * cruise * 6 s
const MIN_FISH: usize = 12;
const MAX_FISH: usize = 30;
const WIDTH: f64 = 105.0; // mm
const MARGIN: f64 = 15.0; // mm inside the screen's visible area
const MIN_WIDTH: f64 = 45.0; // mm
const GRID: (usize, usize) = (7, 5);
const CLEAR: f64 = 6.0; // mm of open water under an outline point (Water::open_near)
const LINE_STEP: f64 = 4.0; // mm between clear-line samples
const LINE_GAP: f64 = 2.0; // mm kept under the line (step.rs's M)
pub(super) const SETTLE: f64 = 0.5; // s: a gather arrives this long before its aim
const WOBBLE: f64 = 0.6; // mm, vertical bob in the hold (spec: at most 1)
const WOBBLE_PERIOD: f64 = 1.6; // s
const TURN_MIN: f64 = 2.0; // mm/s: slower than this sideways, a gathering fish does not turn
const SAMPLES: usize = 720; // heart curve samples
const FIT_ROUNDS: usize = 3; // drop-and-refit rounds when a fish cannot reach its own point

/// A birthday heart in progress: who swims to which point, decided once at gather start.
#[derive(Clone, Debug, PartialEq)]
pub struct HeartRun {
    /// Local step the gather started (the schedule's window start).
    pub start_step: u64,
    /// Centre of the heart's bounding box, and its width, mm.
    pub centre: V2,
    pub width: f64,
    /// (index into `State::fish`, its point on the outline), never reassigned.
    pub spots: Vec<(usize, V2)>,
}

impl HeartRun {
    pub fn hold_start(&self) -> u64 {
        self.start_step.saturating_add(HEART_GATHER_STEPS)
    }
    pub fn end_step(&self) -> u64 {
        self.hold_start().saturating_add(HEART_HOLD_STEPS)
    }
    /// The fish sit on their points at this local step.
    pub fn holding(&self, local_step: u64) -> bool {
        (self.hold_start()..self.end_step()).contains(&local_step)
    }
    /// Fish `i` takes part.
    pub fn has(&self, i: usize) -> bool {
        self.spots.iter().any(|s| s.0 == i)
    }
}

/// The heart curve `x = 16 sin^3 t, y = 13 cos t - 5 cos 2t - 2 cos 3t - cos 4t`, flipped to y down, its bounding box
/// 1 wide and centred on 0; `along[k]` is the arc length up to sample k. Sample 0 is the top dip.
struct Curve {
    pts: Vec<V2>,
    along: Vec<f64>,
    /// Height over width.
    aspect: f64,
}

impl Curve {
    fn new() -> Curve {
        let raw: Vec<V2> = (0..SAMPLES)
            .map(|k| {
                let t = k as f64 / SAMPLES as f64 * TAU;
                let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
                V2::new(16.0 * t.sin().powi(3), -y)
            })
            .collect();
        let (x0, x1) = raw.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.x), a.1.max(p.x)));
        let (y0, y1) = raw.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.y), a.1.max(p.y)));
        let w = x1 - x0;
        let mid = V2::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let pts: Vec<V2> = raw.iter().map(|&p| (p - mid) * (1.0 / w)).collect();
        let mut along = vec![0.0; SAMPLES + 1];
        for k in 0..SAMPLES {
            along[k + 1] = along[k] + (pts[(k + 1) % SAMPLES] - pts[k]).len();
        }
        Curve { pts, along, aspect: (y1 - y0) / w }
    }

    /// `n` points spaced evenly by arc length from the top dip, on a heart `width` wide centred on `c`.
    fn points(&self, n: usize, c: V2, width: f64) -> Vec<V2> {
        let total = self.along[SAMPLES];
        let mut k = 0;
        (0..n)
            .map(|j| {
                let s = j as f64 / n as f64 * total;
                while k + 1 < SAMPLES && self.along[k + 1] < s {
                    k += 1;
                }
                let (a, b) = (self.pts[k], self.pts[(k + 1) % SAMPLES]);
                let seg = self.along[k + 1] - self.along[k];
                let f = if seg > 0.0 { ((s - self.along[k]) / seg).clamp(0.0, 1.0) } else { 0.0 };
                c + (a + (b - a) * f) * width
            })
            .collect()
    }
}

/// Water all along the straight line from `a` to `b`, every `LINE_STEP` mm and `LINE_GAP` under it: a fish behind rock
/// is not within reach (the probe found docked's trench fish picked for hearts on the externals without this).
pub(super) fn clear_line(t: &Terrain, a: V2, b: V2) -> bool {
    let n = ((b - a).len() / LINE_STEP).ceil().clamp(1.0, 1000.0) as usize;
    (0..=n).all(|k| {
        let p = a + (b - a) * (k as f64 / n as f64);
        !t.solid(p.x, p.y) && !t.solid(p.x, p.y + LINE_GAP)
    })
}

/// The fish of `sp` that can reach a heart at `c`: within `REACH_SHARE * GATHER_SPEED * cruise * gather` of it along a
/// clear line, nearest first, at most `MAX_FISH`.
fn reachable(t: &Terrain, fish: &[Fish], sp: Species, c: V2) -> Vec<usize> {
    let gather = HEART_GATHER_STEPS as f64 / STEP_HZ as f64;
    let mut near: Vec<(f64, usize)> = fish
        .iter()
        .enumerate()
        .filter(|(_, f)| f.species == sp)
        .map(|(i, f)| ((f.pos - c).len(), i))
        .filter(|&(d, i)| d <= REACH_SHARE * GATHER_SPEED * fish[i].cruise * gather)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    near.into_iter().map(|(_, i)| i).filter(|&i| clear_line(t, fish[i].pos, c)).take(MAX_FISH).collect()
}

/// The segments a-b and c-d cross (touching does not count).
fn crosses(a: V2, b: V2, c: V2, d: V2) -> bool {
    let side = |p: V2, q: V2, r: V2| (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Points to fish by angle round the fish's centre and the heart's (spec 3.4), the rotation with the least squared
/// distance; then two paths that cross swap points (each swap shortens the total, at most 4n passes).
fn assign(fish: &[Fish], ids: &[usize], pts: &[V2], centre: V2) -> Vec<(usize, V2)> {
    let n = ids.len().min(pts.len());
    if n == 0 {
        return Vec::new();
    }
    let mid = ids[..n].iter().fold(V2::ZERO, |a, &i| a + fish[i].pos) * (1.0 / n as f64);
    let angle = |d: V2| d.y.atan2(d.x);
    let mut by_fish: Vec<(f64, usize)> = ids[..n].iter().map(|&i| (angle(fish[i].pos - mid), i)).collect();
    by_fish.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut by_point: Vec<(f64, V2)> = pts[..n].iter().map(|&p| (angle(p - centre), p)).collect();
    by_point.sort_by(|a, b| a.0.total_cmp(&b.0));
    let cost = |r: usize| {
        (0..n)
            .map(|j| {
                let d = fish[by_fish[j].1].pos - by_point[(j + r) % n].1;
                d.x * d.x + d.y * d.y
            })
            .sum::<f64>()
    };
    let r = (0..n).min_by(|&a, &b| cost(a).total_cmp(&cost(b))).unwrap_or(0);
    let mut spots: Vec<(usize, V2)> = by_fish.iter().enumerate().map(|(j, &(_, i))| (i, by_point[(j + r) % n].1)).collect();
    for _ in 0..4 * n {
        let mut swapped = false;
        for i in 0..n {
            for j in i + 1..n {
                if crosses(fish[spots[i].0].pos, spots[i].1, fish[spots[j].0].pos, spots[j].1) {
                    let p = spots[i].1;
                    spots[i].1 = spots[j].1;
                    spots[j].1 = p;
                    swapped = true;
                }
            }
        }
        if !swapped {
            break;
        }
    }
    spots
}

/// The spots of a heart `width` wide at `c` on the screen `v`, or None. Every participant must reach its own point
/// along a clear line (spec 3.4: "within reach of their point"): fish whose line is blocked are dropped and the
/// points re-spaced, at most `FIT_ROUNDS` times. Every point open water, on `v`, in every participant's home. The count
/// is kept even (an odd one puts two fish on the tip): the farthest fish goes. `ids` is nearest first.
// One private call site: a parameter struct would only rename these.
#[allow(clippy::too_many_arguments)]
fn fit(curve: &Curve, water: &Water, terrain: &Terrain, fish: &[Fish], mut ids: Vec<usize>, v: &RectMm, c: V2, width: f64) -> Option<Vec<(usize, V2)>> {
    // One more pass than rounds, so the set left by the last drop is checked too (it returns on the last pass).
    for _ in 0..=FIT_ROUNDS {
        if ids.len() % 2 == 1 {
            ids.pop();
        }
        if ids.len() < MIN_FISH {
            return None;
        }
        let pts = curve.points(ids.len(), c, width);
        if !pts.iter().all(|&p| v.contains(p) && water.open_near(p, CLEAR) && ids.iter().all(|&i| fish[i].home.contains(p))) {
            return None;
        }
        let spots = assign(fish, &ids, &pts, c);
        let blocked: Vec<usize> = spots.iter().filter(|&&(i, p)| !clear_line(terrain, fish[i].pos, p)).map(|s| s.0).collect();
        if blocked.is_empty() {
            return Some(spots);
        }
        ids.retain(|i| !blocked.contains(i));
    }
    None
}

/// The best candidate so far: ((fish, screen area, minus the summed distances), centre, width, spots); larger keys win.
type Best = ((usize, f64, f64), V2, f64, Vec<(usize, V2)>);

/// The run for a window opening at `start_step` (spec 3.4), from where the fish are now; None when no centre works.
/// Species: tetra or silver, whichever has more fish (a tie: tetra). Centres: a `GRID` on each screen, the heart
/// shrunk to fit inside its 15 mm margin. Best: most fish, then the larger screen, then the least swimming in all.
pub(super) fn plan(water: &Water, terrain: &Terrain, fish: &[Fish], start_step: u64) -> Option<HeartRun> {
    let count = |sp: Species| fish.iter().filter(|f| f.species == sp).count();
    let sp = if count(Species::Silver) > count(Species::Tetra) { Species::Silver } else { Species::Tetra };
    let curve = Curve::new();
    let mut best: Option<Best> = None;
    for v in water.views() {
        let width = WIDTH.min(v.w - 2.0 * MARGIN).min((v.h - 2.0 * MARGIN) / curve.aspect);
        if width.is_nan() || width < MIN_WIDTH {
            continue;
        }
        let (mx, my) = (width / 2.0 + MARGIN, width * curve.aspect / 2.0 + MARGIN);
        let area = v.w * v.h;
        for gy in 0..GRID.1 {
            for gx in 0..GRID.0 {
                let c = V2::new(
                    v.x + mx + (v.w - 2.0 * mx) * gx as f64 / (GRID.0 - 1) as f64,
                    v.y + my + (v.h - 2.0 * my) * gy as f64 / (GRID.1 - 1) as f64,
                );
                let ids = reachable(terrain, fish, sp, c);
                // Dropping fish only lowers the count: a centre that cannot beat the best even with all of them is skipped.
                if ids.len() < MIN_FISH || best.as_ref().is_some_and(|b| (ids.len(), area) < (b.0 .0, b.0 .1)) {
                    continue;
                }
                let Some(spots) = fit(&curve, water, terrain, fish, ids, v, c, width) else { continue };
                // Larger is better in each place: fish, screen area, then less swimming in all.
                let key = (spots.len(), area, -spots.iter().map(|&(i, _)| (fish[i].pos - c).len()).sum::<f64>());
                if best.as_ref().is_none_or(|b| key > b.0) {
                    best = Some((key, c, width, spots));
                }
            }
        }
    }
    let (_, centre, width, spots) = best?;
    Some(HeartRun { start_step, centre, width, spots })
}

/// After every step (`local_step` already advanced): a run whose hold is over ends, and a run is planned when the
/// schedule's window opens at this step. So a State has its run exactly at the window's local steps.
pub(super) fn update(s: &mut State) {
    if s.heart.as_ref().is_some_and(|h| s.local_step >= h.end_step()) {
        if let Some(h) = s.heart.take() {
            scatter(&h, &mut s.fish);
        }
    }
    if s.heart.is_none() {
        if let Some(w) = s.scene.events.heart {
            if w.start_step == s.local_step {
                s.heart = plan(&s.water, &s.terrain, &s.fish, w.start_step);
            }
        }
    }
}

/// The hold's vertical bob for fish `k`, `t` seconds into the hold.
fn bob_at(k: usize, t: f64) -> V2 {
    V2::new(0.0, WOBBLE * (TAU * t / WOBBLE_PERIOD + k as f64 * 0.9).sin())
}

/// Swims `f` for one step at `want`, capped at `cap` mm/s; rock and home still apply (`confine`).
fn swim(f: &mut Fish, want: V2, cap: f64, t: &Terrain, w: &Water) {
    let prev = f.pos;
    let len = want.len();
    f.vel = if len > cap { want * (cap / len) } else { want };
    f.pos = f.pos + f.vel * DT;
    confine(t, w, f, prev);
}

/// Finishes any half turn.
pub(super) fn turn_whole(f: &mut Fish) {
    turn_to(f, if f.facing < 0.0 { -1.0 } else { 1.0 });
}

/// One step of a gather onto `target`, also the cleaner host's approach: an ease-out, on time for a fish that can keep
/// up and slowing as it arrives. `left` is the time to the aim less `SETTLE`, s. It turns the way it swims; once
/// `left` is gone, a fish too slow to turn by its swim finishes any half turn.
pub(super) fn gather(f: &mut Fish, target: V2, left: f64, cap: f64, t: &Terrain, w: &Water) {
    let want = (target - f.pos) * if left <= 2.0 * DT { 1.0 / DT } else { 2.0 / left };
    swim(f, want, cap, t, w);
    if f.vel.x.abs() > TURN_MIN {
        turn_to(f, f.vel.x.signum());
    } else if left <= 0.0 {
        turn_whole(f);
    }
}

/// Moves the run's fish for the step at `local_step` (spec 3.4): in the gather an ease-out to the point, on time for a
/// fish that can keep up and slowing as it arrives, `SETTLE` before the hold, capped at `GATHER_SPEED` x cruise; in
/// the hold the point plus a small bob, facing kept. Rock and home still apply (`confine`). In the last `SETTLE` a fish
/// too slow to turn by its swim finishes any half turn, so none holds the heart squashed.
pub(super) fn drive(h: &HeartRun, t: &Terrain, w: &Water, fish: &mut [Fish], local_step: u64) {
    let since = local_step.saturating_sub(h.start_step);
    let gathering = since < HEART_GATHER_STEPS;
    for (k, &(i, p)) in h.spots.iter().enumerate() {
        let Some(f) = fish.get_mut(i) else { continue };
        let cap = GATHER_SPEED * f.cruise;
        if gathering {
            let left = (HEART_GATHER_STEPS - since) as f64 * DT - SETTLE;
            // Aim at where the hold's bob starts (t = 0), so the gather ends exactly where the hold begins.
            gather(f, p + bob_at(k, 0.0), left, cap, t, w);
        } else {
            let secs = (since - HEART_GATHER_STEPS) as f64 * DT;
            swim(f, (p + bob_at(k, secs) - f.pos) * (1.0 / DT), cap, t, w);
        }
    }
}

/// The run is over: each fish leaves at its cruise speed straight away from the centre (spec 3.4).
fn scatter(h: &HeartRun, fish: &mut [Fish]) {
    for &(i, _) in &h.spots {
        let Some(f) = fish.get_mut(i) else { continue };
        let d = f.pos - h.centre;
        let len = d.len();
        let dir = if len > 1e-9 { d * (1.0 / len) } else { V2::new(if f.facing < 0.0 { -1.0 } else { 1.0 }, 0.0) };
        f.vel = dir * f.cruise;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, LocalClock, MonthDay, Window, DAY};
    use crate::fixtures;
    use crate::sim::testkit::world_of;
    use crate::sim::Sim;
    use crate::world::World;
    use std::sync::Arc;

    /// 2026-03-14 noon with a birthday that day: an ordinary day otherwise (no moon, spawning or 11:11).
    fn birthday() -> LocalClock {
        LocalClock::at(days_from_civil(2026, 3, 14) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 3, d: 14 }])
    }

    /// A birthday sim whose segment-0 heart window starts at `start` instead of the scheduled step, so a test need
    /// not fast-forward far (as `with_forced_visit` replaces visits).
    fn with_window(world: &World, seed: u64, start: u64) -> Sim {
        let mut sim = Sim::with_clock(world.clone(), seed, 0, birthday());
        let mut scene = (*sim.state.scene).clone();
        scene.events.heart = Some(Window { start_step: start, end_step: start + HEART_GATHER_STEPS + HEART_HOLD_STEPS });
        sim.state.scene = Arc::new(scene);
        sim
    }

    /// Spec 6: the outline is open water on one screen and inside every participant's home; 12-30 distinct fish of
    /// one schooling species.
    fn check_plan(name: &str, seed: u64, world: &World, st: &State, h: &HeartRun) {
        let n = h.spots.len();
        assert!((MIN_FISH..=MAX_FISH).contains(&n), "{name} {seed}: {n} fish");
        assert_eq!(n % 2, 0, "{name} {seed}: an odd count puts two fish on the tip");
        let mut ids: Vec<usize> = h.spots.iter().map(|s| s.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "{name} {seed}: a fish has two points");
        let sp = st.fish[ids[0]].species;
        assert!(matches!(sp, Species::Tetra | Species::Silver) && ids.iter().all(|&i| st.fish[i].species == sp), "{name} {seed}: mixed or not schooling");
        assert!((MIN_WIDTH..=WIDTH).contains(&h.width), "{name} {seed}: width {}", h.width);
        assert!(world.screens.iter().filter(|s| !s.mirror).any(|s| h.spots.iter().all(|&(_, p)| s.visible.contains(p))), "{name} {seed}: not on one screen");
        for &(_, p) in &h.spots {
            assert!(!st.terrain.solid(p.x, p.y) && !st.terrain.solid(p.x, p.y + 3.0), "{name} {seed}: point {p:?} not open water");
            assert!(ids.iter().all(|&i| st.fish[i].home.contains(p)), "{name} {seed}: point {p:?} outside a home");
        }
    }

    /// Spec 6 (heart), all fixtures x 50 seeds on a birthday. Hearts form in at least 80% of seeds on docked and row3.
    #[test]
    fn hearts_follow_the_spec_on_every_fixture() {
        for name in fixtures::scene_worlds() {
            let world = world_of(name);
            let mut formed = 0;
            for seed in 0..50u64 {
                let start = 600 + (seed * 997) % 5400;
                let end = start + HEART_GATHER_STEPS + HEART_HOLD_STEPS;
                let mut sim = with_window(&world, seed, start);
                sim.advance_to(start - 1);
                assert!(sim.state.heart.is_none(), "{name} {seed}: a run before its window");
                sim.advance_to(start);
                let Some(h) = sim.state.heart.clone() else { continue };
                formed += 1;
                check_plan(name, seed, &world, &sim.state, &h);
                let (mut arrived, mut facing) = (Vec::new(), Vec::new());
                let mut before: std::collections::BTreeMap<usize, V2> = Default::default();
                for step in start + 1..=end {
                    if step == start + HEART_GATHER_STEPS + 1 {
                        before = h.spots.iter().map(|&(i, _)| (i, sim.state.fish[i].pos)).collect();
                    }
                    sim.advance_to(step);
                    let st = &sim.state;
                    for &(i, _) in &h.spots {
                        let f = &st.fish[i];
                        let r = f.home;
                        let home = f.pos.x >= r.x && f.pos.x <= r.right() && f.pos.y >= r.y && f.pos.y <= r.bottom();
                        assert!(!st.terrain.solid(f.pos.x, f.pos.y) && home, "{name} {seed} step {step}: fish {i} in rock or out of its home at {:?}", f.pos);
                    }
                    let gap = |i: usize, p: V2| (st.fish[i].pos - p).len();
                    if step == start + HEART_GATHER_STEPS {
                        arrived = h.spots.iter().filter(|&&(i, p)| gap(i, p) <= 3.0).map(|s| s.0).collect();
                        assert!(arrived.len() * 5 >= h.spots.len() * 4, "{name} {seed}: {} of {} arrived", arrived.len(), h.spots.len());
                        facing = h.spots.iter().map(|&(i, _)| st.fish[i].facing).collect();
                        for &i in &arrived {
                            assert_eq!(st.fish[i].facing.abs(), 1.0, "{name} {seed}: fish {i} holds mid-turn");
                        }
                    }
                    if step == start + HEART_GATHER_STEPS + 1 {
                        for &i in &arrived {
                            let moved = (st.fish[i].pos - before[&i]).len();
                            assert!(moved < 0.2, "{name} {seed}: fish {i} hops {moved:.2} mm on the hold's first step");
                        }
                    }
                    if step > start + HEART_GATHER_STEPS && step < end {
                        assert_eq!(st.heart.as_ref(), Some(&h), "{name} {seed} step {step}: the run changed");
                        for (k, &(i, p)) in h.spots.iter().enumerate() {
                            if arrived.contains(&i) {
                                assert!(gap(i, p) <= 1.0, "{name} {seed} step {step}: fish {i} {:.2} mm off its point", gap(i, p));
                            }
                            assert_eq!(st.fish[i].facing, facing[k], "{name} {seed} step {step}: fish {i} turned in the hold");
                        }
                    }
                }
                let st = &sim.state;
                assert!(st.heart.is_none(), "{name} {seed}: run outlived its hold");
                for &(i, _) in &h.spots {
                    let f = &st.fish[i];
                    let away = (f.pos.x - h.centre.x) * f.vel.x + (f.pos.y - h.centre.y) * f.vel.y;
                    assert!(away > 0.0 && (f.vel.len() - f.cruise).abs() < 1e-6, "{name} {seed}: fish {i} does not scatter: {:?}", f.vel);
                }
            }
            println!("{name}: hearts in {formed} of 50 seeds");
            if ["docked", "row3"].contains(&name) {
                assert!(formed >= 40, "{name}: hearts formed in {formed} of 50 seeds");
            }
        }
    }

    /// The schedule's own window, not a hand-set one.
    #[test]
    fn the_scheduled_window_runs_a_heart() {
        let world = world_of("docked");
        let (seed, w) = (0..10u64)
            .find_map(|s| {
                let w = Sim::with_clock(world.clone(), s, 0, birthday()).state.scene.events.heart?;
                Sim::with_clock(world.clone(), s, w.start_step, birthday()).state.heart.is_some().then_some((s, w))
            })
            .expect("a heart in seeds 0..10");
        let mut sim = Sim::with_clock(world.clone(), seed, w.start_step - 1, birthday());
        assert!(sim.state.heart.is_none());
        sim.advance_to(w.end_step - 1);
        assert!(sim.state.heart.is_some());
        sim.advance_to(w.end_step);
        assert!(sim.state.heart.is_none());
        assert_eq!(sim.state.hash(), Sim::with_clock(world, seed, w.end_step, birthday()).state.hash());
    }

    #[test]
    fn the_curve_is_a_heart_spaced_evenly_from_its_dip() {
        let curve = Curve::new();
        assert!((0.89..0.92).contains(&curve.aspect), "{}", curve.aspect);
        let c = V2::new(500.0, 200.0);
        for n in [12usize, 24, 30] {
            let p = curve.points(n, c, 90.0);
            assert_eq!(p.len(), n);
            let (x0, x1) = p.iter().fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.x), a.1.max(q.x)));
            assert!(x1 - x0 > 85.0 && x1 - x0 <= 90.0 + 1e-9, "n {n}: width {}", x1 - x0);
            // the first point is the top dip, on the axis; the lowest point is the tip, under the centre
            assert!((p[0].x - c.x).abs() < 1e-3 && p[0].y < c.y, "{:?}", p[0]);
            let tip = p.iter().cloned().fold(p[0], |a, q| if q.y > a.y { q } else { a });
            assert!((tip.x - c.x).abs() < 1e-3 && (tip.y - (c.y + 45.0 * curve.aspect)).abs() < 1.0, "{tip:?}");
            // mirror image across the axis
            assert!(p.iter().all(|q| p.iter().any(|r| (r.x - (2.0 * c.x - q.x)).abs() < 1e-3 && (r.y - q.y).abs() < 1e-3)));
            let gaps: Vec<f64> = (0..n).map(|i| (p[(i + 1) % n] - p[i]).len()).collect();
            let mean = gaps.iter().sum::<f64>() / n as f64;
            assert!(gaps.iter().all(|g| (g / mean - 1.0).abs() < 0.1), "n {n}: {gaps:?}");
        }
    }

    #[test]
    fn points_go_one_to_one_and_paths_do_not_cross() {
        let curve = Curve::new();
        let c = V2::new(500.0, 200.0);
        for n in [12usize, 19, 30] {
            let pts = curve.points(n, c, 90.0);
            // a school off to one side, as tanks have them
            let fish: Vec<Fish> = (0..n).map(|i| Fish::new(Species::Tetra, V2::new(800.0 + (i % 6) as f64 * 15.0, 300.0 + (i / 6) as f64 * 12.0), V2::new(30.0, 0.0))).collect();
            let ids: Vec<usize> = (0..n).collect();
            let spots = assign(&fish, &ids, &pts, c);
            let mut used: Vec<usize> = spots.iter().map(|s| s.0).collect();
            used.sort_unstable();
            assert_eq!(used, ids);
            assert!(pts.iter().all(|p| spots.iter().filter(|s| s.1 == *p).count() == 1));
            for i in 0..n {
                for j in i + 1..n {
                    let (a, b) = (fish[spots[i].0].pos, spots[i].1);
                    let (q, r) = (fish[spots[j].0].pos, spots[j].1);
                    assert!(!crosses(a, b, q, r), "n {n}: paths {i} and {j} cross");
                }
            }
        }
    }

    #[test]
    fn eleven_fish_make_no_heart() {
        let st = Sim::new(world_of("docked"), 1, 0).state;
        assert!(plan(&st.water, &st.terrain, &st.fish, 0).is_some(), "docked seed 1 makes a heart with all its fish: pick another seed");
        let tetras: Vec<Fish> = st.fish.iter().filter(|f| f.species == Species::Tetra).take(11).cloned().collect();
        assert!(plan(&st.water, &st.terrain, &tetras, 0).is_none());
        assert!(plan(&st.water, &st.terrain, &[], 0).is_none());
    }
}
