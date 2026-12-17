//! Visitors: now and then a whale or a turtle crosses the whole tank at 33 mm/s. The schedule of a
//! segment is fixed when its scene is built (`Scene::visits`), and where a visitor is at a step is a
//! pure function of that schedule, so there is no sim state, nothing to hash twice and a saver started
//! half way through a crossing draws the same picture as one that watched it from the start.
//! The renderer animates the body by the seconds since the start (`visitor_at` gives the position).

use super::{DT, SEGMENT_STEPS, STEP_HZ};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::{Screen, World, ART_MM};

const VISITOR_LANE: u64 = 0xF15B_0005;
/// Crossing speed, mm/s.
pub const SPEED: f64 = 33.0;
/// A tank at least this wide (x_max - x_min, mm) can hold a whale.
pub const WHALE_MIN_WIDTH: f64 = 800.0;
/// Share of the visits that are whales in a tank wide enough for one.
const WHALE_CHANCE: f64 = 0.6;
/// First start, seconds into the segment; start-to-start gaps; nothing starts in the last `END_FREE`.
const FIRST_SECS: (f64, f64) = (20.0, 90.0);
const GAP_SECS: (f64, f64) = (240.0, 480.0);
const END_FREE_SECS: f64 = 60.0;
/// Most visits one segment can hold: 30 min with gaps of 4 min or more.
const MAX_VISITS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisitorKind {
    Whale,
    Turtle,
}

/// How far a visitor reaches round its swim line, mm: sideways each way (tail, flippers and head
/// included), up and down at the extremes of its animation (fin, flukes, bend, flippers), bob not included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub half_w: f64,
    pub up: f64,
    pub down: f64,
}

impl VisitorKind {
    pub fn extent(self) -> Extent {
        match self {
            VisitorKind::Whale => Extent { half_w: 175.0, up: 48.0, down: 72.0 },
            VisitorKind::Turtle => Extent { half_w: 60.0, up: 18.0, down: 48.0 },
        }
    }

    /// Largest vertical bob (mm) and its angular speed (rad/s): the mockup's slow rise and fall.
    fn bob(self) -> (f64, f64) {
        match self {
            VisitorKind::Whale => (8.0 * ART_MM, 0.35),
            VisitorKind::Turtle => (22.0 * ART_MM, 0.5),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Visit {
    pub kind: VisitorKind,
    /// Step of the segment at which the centre is `Extent::half_w` outside the tank.
    pub start_step: u64,
    /// The line it swims on, mm; `bob` rises and falls round it.
    pub y: f64,
    pub left_to_right: bool,
    /// Amplitude of the vertical bob, mm: the mockup's, less where the band it may swim in is small.
    pub bob: f64,
}

/// Mm the centre travels from wholly outside one side of the tank to wholly outside the other.
fn travel(kind: VisitorKind, terrain: &Terrain) -> f64 {
    terrain.x_max - terrain.x_min + 2.0 * kind.extent().half_w
}

/// Steps from the first position to the last one, both with the body wholly outside the tank.
/// A tank that is not a finite size takes forever (`u64::MAX`), which no segment can hold.
pub fn crossing_steps(kind: VisitorKind, terrain: &Terrain) -> u64 {
    let n = (travel(kind, terrain) / (SPEED * DT)).ceil();
    if n.is_finite() && n >= 0.0 && n < SEGMENT_STEPS as f64 * 4.0 { n as u64 } else { u64::MAX }
}

/// A screen is shallow when some of the water it shows lies over a floor that is not a deep zone: a
/// tall screen beside a lower laptop still has its own floor on either side of the deep part.
fn shallow(t: &Terrain, s: &Screen) -> bool {
    let (a, b) = (s.visible.x, s.visible.right());
    t.zones().iter().any(|z| !z.deep && z.x0.max(a) < z.x1.min(b))
}

/// The window of y (mm) a body of `kind` may swim on so that it stays inside every one of `screens`'
/// visible rows, below the waterline and, with `ground`, above the highest ground: (lo, hi), empty
/// when lo > hi. Bob not included.
fn band(kind: VisitorKind, t: &Terrain, screens: &[&Screen], ground: bool) -> (f64, f64) {
    let e = kind.extent();
    let mut lo = t.surface + e.up;
    let mut hi = f64::INFINITY;
    for s in screens {
        lo = lo.max(s.visible.y + e.up);
        hi = hi.min(s.visible.bottom() - e.down);
    }
    if ground {
        let n = (t.x_max - t.x_min).clamp(0.0, 1.0e5) as i32;
        let top = (0..n).map(|i| t.ground(t.x_min + f64::from(i) + 0.5)).fold(f64::INFINITY, f64::min);
        hi = hi.min(top - e.down);
    }
    (lo, hi)
}

/// Where it swims, from a roll in 0..1: (y, bob). All the non-deep screens if some y keeps the whole
/// body inside all of them, else the widest one, else centred on the widest. Either may swim above the
/// highest ground; a whale passes behind the ground anyway, so it does without when that leaves no room.
fn place(world: &World, t: &Terrain, kind: VisitorKind, roll: f64) -> Option<(f64, f64)> {
    let real: Vec<&Screen> = world.screens.iter().filter(|s| !s.mirror).collect();
    let mut rule: Vec<&Screen> = real.iter().copied().filter(|s| shallow(t, s)).collect();
    if rule.is_empty() {
        rule = real;
    }
    let widest = rule.iter().copied().max_by(|a, b| a.visible.w.total_cmp(&b.visible.w))?;
    let fits = |(lo, hi): (f64, f64)| lo <= hi;
    let whale = kind == VisitorKind::Whale;
    let choices = [(&rule[..], true), (&rule[..], !whale), (&[widest][..], true), (&[widest][..], !whale)];
    let b = choices.into_iter().map(|(screens, ground)| band(kind, t, screens, ground)).find(|&b| fits(b));
    // A whale is seen behind the reef: the upper half of its band keeps its belly and fin clear of it.
    let roll = if whale { roll * 0.5 } else { roll };
    match b {
        Some((lo, hi)) => {
            let bob = kind.bob().0.min((hi - lo) / 3.0);
            Some((lo + bob + roll * (hi - lo - 2.0 * bob), bob))
        }
        None => {
            let e = kind.extent();
            let v = widest.visible;
            Some((v.y + v.h / 2.0 + (e.up - e.down) / 2.0, 0.0))
        }
    }
}

/// The visits of a segment, ascending by start: the first 20 to 90 s in, then every 4 to 8 min, none
/// in the last minute and none that would still be crossing when the segment ends. The rolls of each
/// visit are drawn whether or not it fits, so the stream never depends on the tank.
pub fn schedule(world: &World, terrain: &Terrain, scene_seed: u64) -> Vec<Visit> {
    let mut rng = Rng::new(mix(scene_seed, VISITOR_LANE));
    let mut out = Vec::new();
    let width = terrain.x_max - terrain.x_min;
    if !(width.is_finite() && width > 0.0) {
        return out;
    }
    let steps = |(a, b): (f64, f64), rng: &mut Rng| rng.range(a * STEP_F, b * STEP_F) as u64;
    let last_start = SEGMENT_STEPS - (END_FREE_SECS * STEP_F) as u64;
    let mut start = steps(FIRST_SECS, &mut rng);
    for _ in 0..MAX_VISITS {
        let (kind_roll, dir_roll, y_roll) = (rng.f64(), rng.f64(), rng.f64());
        let gap = steps(GAP_SECS, &mut rng);
        let kind = if width >= WHALE_MIN_WIDTH && kind_roll < WHALE_CHANCE { VisitorKind::Whale } else { VisitorKind::Turtle };
        let ends = start.saturating_add(crossing_steps(kind, terrain));
        if start <= last_start && ends < SEGMENT_STEPS {
            if let Some((y, bob)) = place(world, terrain, kind, y_roll) {
                out.push(Visit { kind, start_step: start, y, left_to_right: dir_roll < 0.5, bob });
            }
        }
        start += gap;
        if start > last_start {
            break;
        }
    }
    out
}

/// Where the visit's body centre is at `local_step`, bob included; None outside the crossing.
pub fn visitor_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<V2> {
    let k = local_step.checked_sub(visit.start_step)?;
    if k > crossing_steps(visit.kind, terrain) {
        return None;
    }
    let t = k as f64 * DT;
    let half = visit.kind.extent().half_w;
    let d = SPEED * t;
    let x = if visit.left_to_right { terrain.x_min - half + d } else { terrain.x_max + half - d };
    let (_, omega) = visit.kind.bob();
    Some(V2::new(x, visit.y + visit.bob * (omega * t).sin()))
}

/// A visit that is at `progress` (0..=1) of its crossing at the returned step, which is `min_step`
/// or later when the segment has not run that long yet. For `render-png --visitor`. It swims where
/// the depth rule puts it (the middle of its band).
pub fn forced(world: &World, terrain: &Terrain, kind: VisitorKind, progress: f64, min_step: u64) -> (Visit, u64) {
    let p = if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.5 };
    let offset = (p * crossing_steps(kind, terrain).min(SEGMENT_STEPS) as f64).round() as u64;
    let step = min_step.max(offset);
    let (y, bob) = place(world, terrain, kind, 0.5).unwrap_or((terrain.surface + 100.0, 0.0));
    (Visit { kind, start_step: step - offset, y, left_to_right: true, bob }, step)
}

const STEP_F: f64 = STEP_HZ as f64;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::testkit::{sized_world, world_of};

    const WORLDS: [&str; 5] = ["docked", "row3", "wide-right", "mobile", "tiny"];

    fn width(t: &Terrain) -> f64 {
        t.x_max - t.x_min
    }

    /// Written differently from the sim's: sample the screen's columns and look for a shallow one.
    fn deep(t: &Terrain, s: &Screen) -> bool {
        let n = 200;
        !(0..n).any(|i| t.zone_at(s.visible.x + s.visible.w * (f64::from(i) + 0.5) / f64::from(n)).is_some_and(|z| !z.deep))
    }

    /// The screens the depth rule is about: the non-deep ones, or every one when all are deep.
    fn rule_screens<'a>(world: &'a World, t: &Terrain) -> Vec<&'a Screen> {
        let real: Vec<&Screen> = world.screens.iter().filter(|s| !s.mirror).collect();
        let shallow: Vec<&Screen> = real.iter().copied().filter(|s| !deep(t, s)).collect();
        if shallow.is_empty() { real } else { shallow }
    }

    #[test]
    fn schedule_follows_the_spec_over_200_seeds() {
        for name in WORLDS {
            let world = world_of(name);
            let (mut whales, mut turtles) = (0, 0);
            for seed in 0..200u64 {
                let t = Terrain::new(&world, seed);
                let v = schedule(&world, &t, seed);
                assert!(!v.is_empty(), "{name} s{seed}: no visit at all");
                let first = v[0].start_step;
                assert!((20 * 30..=90 * 30).contains(&first), "{name} s{seed}: first start {first} steps");
                for w in v.windows(2) {
                    let gap = w[1].start_step - w[0].start_step;
                    assert!((4 * 60 * 30..=8 * 60 * 30).contains(&gap), "{name} s{seed}: gap {gap} steps");
                }
                for x in &v {
                    assert!(x.start_step <= SEGMENT_STEPS - 60 * 30, "{name} s{seed}: starts in the last minute");
                    assert!(x.start_step + crossing_steps(x.kind, &t) < SEGMENT_STEPS, "{name} s{seed}: still crossing at the segment's end");
                    match x.kind {
                        VisitorKind::Whale => {
                            whales += 1;
                            assert!(width(&t) >= WHALE_MIN_WIDTH, "{name} s{seed}: a whale in {} mm", width(&t));
                        }
                        VisitorKind::Turtle => turtles += 1,
                    }
                }
            }
            assert!(turtles > 0, "{name}: no turtle in 200 seeds");
            let wide = width(&Terrain::new(&world, 0)) >= WHALE_MIN_WIDTH;
            assert_eq!(whales > 0, wide, "{name}: whales {whales}, wide {wide}");
            if wide {
                let share = whales as f64 / (whales + turtles) as f64;
                assert!((0.45..0.75).contains(&share), "{name}: whale share {share}");
            }
        }
    }

    #[test]
    fn both_directions_happen() {
        let world = world_of("docked");
        let n = (0..100u64).flat_map(|s| schedule(&world, &Terrain::new(&world, s), s)).filter(|v| v.left_to_right).count();
        let all = (0..100u64).map(|s| schedule(&world, &Terrain::new(&world, s), s).len()).sum::<usize>();
        assert!(n > all / 4 && n < all * 3 / 4, "{n} of {all} go to the right");
    }

    #[test]
    fn absurd_tanks_are_bounded_and_a_crossing_that_cannot_finish_is_never_scheduled() {
        for w in [1.0e7, 1.0e300, f64::INFINITY, f64::NAN] {
            let world = sized_world(w, 300.0, 1000);
            assert!(schedule(&world, &Terrain::new(&world, 1), 1).is_empty(), "width {w}: no terrain, no visit");
        }
        // The widest terrain there is (50 m) takes 25 minutes to cross: only the early starts fit.
        let long = sized_world(49_000.0, 300.0, 1000);
        let mut counts = Vec::new();
        for seed in 0..50u64 {
            let t = Terrain::new(&long, seed);
            let v = schedule(&long, &t, seed);
            assert!(v.len() <= MAX_VISITS);
            for x in &v {
                assert!(x.start_step + crossing_steps(x.kind, &t) < SEGMENT_STEPS, "s{seed}: still crossing at the segment's end");
            }
            counts.push(v.len());
        }
        assert!(counts.iter().all(|&n| (1..=3).contains(&n)), "{counts:?}");
        let empty = World::build(&[], &crate::config::Config::default());
        assert!(schedule(&empty, &Terrain::new(&empty, 1), 1).is_empty(), "no screens, no visits");
    }

    #[test]
    fn schedule_is_a_pure_function_of_world_and_seed() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 9);
        assert_eq!(schedule(&world, &t, 9), schedule(&world, &t, 9));
        assert_ne!(schedule(&world, &t, 9), schedule(&world, &Terrain::new(&world, 10), 10));
    }

    /// Every feature draws from a stream of its own: two equal lanes would tie unrelated choices together.
    #[test]
    fn every_rng_lane_in_the_crate_is_unique() {
        let mut lanes: Vec<(String, String)> = Vec::new();
        let mut stack = vec![std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        while let Some(p) = stack.pop() {
            for e in std::fs::read_dir(&p).unwrap().flatten() {
                let path = e.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    lanes.extend(text.lines().filter_map(|l| Some((l.split_once("LANE: u64 = ")?.1.to_string(), path.display().to_string()))));
                }
            }
        }
        lanes.retain(|(v, _)| v.starts_with("0x"));
        lanes.sort();
        assert!(lanes.len() >= 10, "{lanes:?}");
        for w in lanes.windows(2) {
            assert_ne!(w[0].0, w[1].0, "{} and {} share a lane", w[0].1, w[1].1);
        }
    }

    #[test]
    fn crossings_start_and_end_wholly_outside_the_tank() {
        for name in WORLDS {
            let world = world_of(name);
            for seed in 0..40u64 {
                let t = Terrain::new(&world, seed);
                for v in schedule(&world, &t, seed) {
                    let half = v.kind.extent().half_w;
                    let n = crossing_steps(v.kind, &t);
                    let (a, b) = (visitor_at(&v, &t, v.start_step).unwrap(), visitor_at(&v, &t, v.start_step + n).unwrap());
                    let (first, last) = if v.left_to_right { (a.x, b.x) } else { (b.x, a.x) };
                    assert!(first + half <= t.x_min + 1e-6, "{name} s{seed}: starts inside the tank ({first})");
                    assert!(last - half >= t.x_max - 1e-6, "{name} s{seed}: ends inside the tank ({last})");
                    assert!(v.start_step == 0 || visitor_at(&v, &t, v.start_step - 1).is_none());
                    assert!(visitor_at(&v, &t, v.start_step + n + 1).is_none());
                    assert!(visitor_at(&v, &t, 0).is_none() || v.start_step == 0);
                }
            }
        }
    }

    #[test]
    fn x_moves_one_way_at_33_mm_a_second() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 4);
        for v in schedule(&world, &t, 4) {
            let n = crossing_steps(v.kind, &t);
            let mut last: Option<f64> = None;
            for k in (0..=n).step_by(7) {
                let p = visitor_at(&v, &t, v.start_step + k).unwrap();
                if let Some(l) = last {
                    let dx = if v.left_to_right { p.x - l } else { l - p.x };
                    assert!((dx - 7.0 * SPEED * DT).abs() < 1e-6, "dx {dx}");
                }
                last = Some(p.x);
            }
        }
    }

    #[test]
    fn the_body_stays_inside_the_visible_rows_of_every_shallow_screen() {
        for name in ["docked", "row3", "wide-right", "mobile"] {
            let world = world_of(name);
            let mut seen = 0;
            for seed in 0..60u64 {
                let t = Terrain::new(&world, seed);
                let screens = rule_screens(&world, &t);
                let highest = (0..width(&t) as i32).map(|i| t.ground(t.x_min + f64::from(i) + 0.5)).fold(f64::INFINITY, f64::min);
                for v in schedule(&world, &t, seed) {
                    let ext = v.kind.extent();
                    for k in (0..=crossing_steps(v.kind, &t)).step_by(5) {
                        let p = visitor_at(&v, &t, v.start_step + k).unwrap();
                        seen += 1;
                        assert!(p.y - ext.up >= t.surface, "{name} s{seed}: above the waterline ({})", p.y - ext.up);
                        for s in &screens {
                            assert!(p.y - ext.up >= s.visible.y - 1e-6 && p.y + ext.down <= s.visible.bottom() + 1e-6, "{name} s{seed} {:?}: {} .. {} outside {} .. {}", v.kind, p.y - ext.up, p.y + ext.down, s.visible.y, s.visible.bottom());
                        }
                        if v.kind == VisitorKind::Turtle {
                            assert!(p.y + ext.down <= highest + 1e-6, "{name} s{seed}: turtle reaches {} below the highest ground {highest}", p.y + ext.down);
                        }
                    }
                }
            }
            assert!(seen > 100, "{name}: {seen}");
        }
    }

    #[test]
    fn a_whale_swims_above_the_ground_and_high_in_its_band_where_that_fits() {
        for name in ["docked", "row3", "wide-right"] {
            let world = world_of(name);
            let mut whales = 0;
            for seed in 0..100u64 {
                let t = Terrain::new(&world, seed);
                let highest = (0..width(&t) as i32).map(|i| t.ground(t.x_min + f64::from(i) + 0.5)).fold(f64::INFINITY, f64::min);
                let ext = VisitorKind::Whale.extent();
                let lo = rule_screens(&world, &t).iter().map(|s| s.visible.y).fold(t.surface, f64::max) + ext.up;
                for v in schedule(&world, &t, seed).iter().filter(|v| v.kind == VisitorKind::Whale) {
                    whales += 1;
                    assert!(v.y + v.bob + ext.down <= highest + 1e-6, "{name} s{seed}: whale reaches below {highest}");
                    assert!(v.y <= (lo + highest - ext.down) / 2.0 + 1e-6, "{name} s{seed}: whale at {} in the lower half", v.y);
                }
            }
            assert!(whales > 100, "{name}: {whales}");
        }
    }

    #[test]
    fn a_band_too_small_falls_back_to_the_widest_screen_and_then_centres() {
        // Two screens side by side: a tall narrow one and a short wide one. The body cannot fit
        // the short one, so the widest screen decides; if even that is too short it is centred.
        for h in [60.0, 100.0, 140.0, 400.0] {
            let world = sized_world(1000.0, h, 2000);
            let t = Terrain::new(&world, 3);
            let s = &world.screens[0];
            for seed in 0..20u64 {
                for v in schedule(&world, &t, seed) {
                    let ext = v.kind.extent();
                    let mid = s.visible.y + s.visible.h / 2.0;
                    let room = s.visible.h - ext.up - ext.down;
                    if room < 0.0 {
                        assert!((v.y + (ext.down - ext.up) / 2.0 - mid).abs() < 1e-6 || v.y - ext.up >= t.surface, "h {h}: {v:?} not centred");
                        assert_eq!(v.bob, 0.0, "h {h}: bobs with no room");
                    } else {
                        assert!(v.y - ext.up - v.bob >= s.visible.y - 1e-6 && v.y + ext.down + v.bob <= s.visible.bottom() + 1e-6, "h {h}: {v:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn forced_visit_is_at_the_asked_fraction() {
        let world = world_of("docked");
        let t = Terrain::new(&world, 3);
        for kind in [VisitorKind::Whale, VisitorKind::Turtle] {
            let half = kind.extent().half_w;
            for p in [0.0, 0.25, 0.5, 0.75, 1.0] {
                for min_step in [0u64, 100_000] {
                    let (v, step) = forced(&world, &t, kind, p, min_step.min(SEGMENT_STEPS - 1));
                    assert!(step >= min_step.min(SEGMENT_STEPS - 1));
                    let x = visitor_at(&v, &t, step).expect("on screen at the step").x;
                    let frac = if v.left_to_right { x - (t.x_min - half) } else { (t.x_max + half) - x } / (width(&t) + 2.0 * half);
                    assert!((frac - p).abs() < 0.01, "{kind:?} p {p}: {frac}");
                }
            }
        }
    }
}
