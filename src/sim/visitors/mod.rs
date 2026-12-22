//! Visitors: now and then a whale or a turtle crosses the whole tank at 33 mm/s, and a slot sometimes holds a
//! rare kind instead: a manta ray, a swordfish, a message in a bottle, a boat, a pod of dolphins, a shark or a tiny
//! diver. The schedule of a segment is fixed when its scene is built (`Scene::visits`), and where a visitor is at a step is a
//! pure function of that schedule, so there is no sim state, nothing to hash twice and a saver started
//! half way through a crossing draws the same picture as one that watched it from the start.
//! The renderer animates the body by the seconds since the start (`visitor_at` gives the position of a
//! straight crossing; `bottle_at`, `boat_at`, `dolphin_at` and `diver_at` the others).

mod acts;
mod place;

pub use acts::{anchor_window, boat_at, bottle_at, dive_starts, diver_at, dolphin_at, lid_window, BoatAt, BottleAt, DiverAt, DolphinAt};

use super::{Scene, DT, SEGMENT_STEPS, STEP_HZ};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::{Screen, World, ART_MM};

const VISITOR_LANE: u64 = 0xF15B_0005;
/// One roll per slot says whether it holds a rare kind. Chosen so that all of seed 7's slots stay common: the
/// pinned hashes and pixels of that seed cover its whole schedule.
const RARE_LANE: u64 = 0xF15B_0020;
/// Details of a rare visit, a stream per slot.
const DETAIL_LANE: u64 = 0xF15B_0016;
/// Crossing speed of the whale and the turtle, mm/s.
pub const SPEED: f64 = 33.0;
const MANTA_SPEED: f64 = 26.0;
const SHARK_SPEED: f64 = 45.0;
/// A narrower tank holds no shark, mm.
const SHARK_MIN_WIDTH: f64 = 500.0;
/// The fish feel the shark from this far, mm, and are wholly afraid this much nearer than that.
const FEAR_REACH: f64 = 260.0;
const FEAR_FADE: f64 = 104.0;
/// The swordfish crosses any tank in this many steps.
const SWORDFISH_STEPS: u64 = 27;
/// Steps its line of bubbles stays after it has left.
const SWORDFISH_LINE_STEPS: u64 = 45;
/// A tank narrower than this (x_max - x_min, mm) holds no manta, swordfish or boat; a screen, no dolphins.
const RARE_MIN_WIDTH: f64 = 320.0;
const SWORDFISH_MAX_WIDTH: f64 = 2500.0;
/// A rare kind that takes longer than this to cross or sink is unfit, so the next visit never meets it.
const MAX_RARE_STEPS: u64 = 200 * STEP_HZ;
/// Share of the boats that drop their anchor, where one fits, and how long it lies, seconds.
const ANCHOR_CHANCE: f64 = 0.4;
const ANCHOR_STAY_SECS: (f64, f64) = (40.0, 70.0);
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
    Manta,
    Swordfish,
    Bottle,
    Boat,
    Dolphins,
    Shark,
    Diver,
}

/// Where a boat drops its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The column, mm.
    pub x: f64,
    /// Steps it lies on the floor.
    pub stay: u64,
}

/// What a kind needs beyond the common fields of its visit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detail {
    None,
    /// The column the bottle sinks in, mm.
    Bottle { x: f64 },
    /// None: the boat just passes.
    Boat { anchor: Option<Anchor> },
    /// The centres of the three dives, mm, in the order they are dived.
    Dolphins { cx: [f64; 3] },
    /// The chest he comes to (`Scene::pieces`), where he enters the surface, where he hovers beside the chest and where
    /// he leaves the surface, mm.
    Diver { piece: usize, enter: V2, hover: V2, leave: V2 },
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
    pub const ALL: [VisitorKind; 9] = [
        VisitorKind::Whale,
        VisitorKind::Turtle,
        VisitorKind::Manta,
        VisitorKind::Swordfish,
        VisitorKind::Bottle,
        VisitorKind::Boat,
        VisitorKind::Dolphins,
        VisitorKind::Shark,
        VisitorKind::Diver,
    ];

    /// The CLI name.
    pub fn name(self) -> &'static str {
        match self {
            VisitorKind::Whale => "whale",
            VisitorKind::Turtle => "turtle",
            VisitorKind::Manta => "manta",
            VisitorKind::Swordfish => "swordfish",
            VisitorKind::Bottle => "bottle",
            VisitorKind::Boat => "boat",
            VisitorKind::Dolphins => "dolphins",
            VisitorKind::Shark => "shark",
            VisitorKind::Diver => "diver",
        }
    }

    pub fn parse(s: &str) -> Option<VisitorKind> {
        VisitorKind::ALL.into_iter().find(|k| k.name() == s)
    }

    pub fn extent(self) -> Extent {
        match self {
            VisitorKind::Whale => Extent { half_w: 175.0, up: 48.0, down: 72.0 },
            VisitorKind::Turtle => Extent { half_w: 60.0, up: 18.0, down: 48.0 },
            VisitorKind::Manta => Extent { half_w: 75.0, up: 42.0, down: 42.0 },
            VisitorKind::Swordfish => Extent { half_w: 75.0, up: 14.0, down: 12.0 },
            // Round its lowest point.
            VisitorKind::Bottle => Extent { half_w: 15.0, up: 16.0, down: 2.0 },
            // The hull, round the surface.
            VisitorKind::Boat => Extent { half_w: 80.0, up: 0.0, down: 45.0 },
            // One body, round its centre.
            VisitorKind::Dolphins => Extent { half_w: 38.0, up: 38.0, down: 38.0 },
            VisitorKind::Shark => Extent { half_w: 95.0, up: 34.0, down: 26.0 },
            // Round the middle of the body.
            VisitorKind::Diver => Extent { half_w: 16.0, up: 16.0, down: 16.0 },
        }
    }

    /// Largest vertical bob (mm) and its angular speed (rad/s): the mockup's slow rise and fall.
    fn bob(self) -> (f64, f64) {
        match self {
            VisitorKind::Whale => (8.0 * ART_MM, 0.35),
            VisitorKind::Turtle => (22.0 * ART_MM, 0.5),
            VisitorKind::Manta => (10.0, 0.4),
            VisitorKind::Shark => (6.0, 0.3),
            VisitorKind::Swordfish | VisitorKind::Bottle | VisitorKind::Boat | VisitorKind::Dolphins | VisitorKind::Diver => (0.0, 0.0),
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
    pub detail: Detail,
}

impl Visit {
    /// Steps from the start to the last one at which anything of the visit changes on screen: the bottle
    /// lies to the end of the segment.
    pub fn steps(&self, terrain: &Terrain) -> u64 {
        match self.kind {
            VisitorKind::Bottle => (SEGMENT_STEPS - 1).saturating_sub(self.start_step),
            VisitorKind::Swordfish => SWORDFISH_STEPS + SWORDFISH_LINE_STEPS,
            VisitorKind::Boat => acts::boat_steps(self, terrain),
            VisitorKind::Dolphins => acts::DOLPHIN_VISIT_STEPS,
            VisitorKind::Diver => acts::diver_steps(self),
            kind => crossing_steps(kind, terrain),
        }
    }

    /// `steps` without the bottle's lying still.
    pub(crate) fn moving_steps(&self, terrain: &Terrain) -> u64 {
        match self.detail {
            Detail::Bottle { x } => acts::sink_steps(terrain, x).unwrap_or(u64::MAX),
            Detail::None | Detail::Boat { .. } | Detail::Dolphins { .. } | Detail::Diver { .. } => self.steps(terrain),
        }
    }
}

/// Mm the centre travels from wholly outside one side of the tank to wholly outside the other.
fn travel(kind: VisitorKind, terrain: &Terrain) -> f64 {
    terrain.x_max - terrain.x_min + 2.0 * kind.extent().half_w
}

/// Steps from the first position to the last one, both with the body wholly outside the tank.
/// A tank that is not a finite size takes forever (`u64::MAX`), which no segment can hold.
pub fn crossing_steps(kind: VisitorKind, terrain: &Terrain) -> u64 {
    let speed = match kind {
        // A constant: going through a speed and `ceil` could give one step more.
        VisitorKind::Swordfish => return SWORDFISH_STEPS,
        VisitorKind::Manta => MANTA_SPEED,
        VisitorKind::Shark => SHARK_SPEED,
        _ => SPEED,
    };
    let n = (travel(kind, terrain) / (speed * DT)).ceil();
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

/// The screens the depth rule is about: the non-deep ones, or every one when all are deep.
fn rule_screens<'a>(world: &'a World, t: &Terrain) -> Vec<&'a Screen> {
    let real: Vec<&Screen> = world.screens.iter().filter(|s| !s.mirror).collect();
    let rule: Vec<&Screen> = real.iter().copied().filter(|s| shallow(t, s)).collect();
    if rule.is_empty() { real } else { rule }
}

/// The line in the band `lo..=hi` at `roll` (0..1), and its bob: (y, bob).
fn line_in(kind: VisitorKind, (lo, hi): (f64, f64), roll: f64) -> (f64, f64) {
    let bob = kind.bob().0.min((hi - lo) / 3.0);
    (lo + bob + roll * (hi - lo - 2.0 * bob), bob)
}

/// Where it swims, from a roll in 0..1: (y, bob). All the non-deep screens if some y keeps the whole
/// body inside all of them, else the widest one, else centred on the widest. Either may swim above the
/// highest ground; a whale passes behind the ground anyway, so it does without when that leaves no room.
fn place(world: &World, t: &Terrain, kind: VisitorKind, roll: f64) -> Option<(f64, f64)> {
    let rule = rule_screens(world, t);
    let widest = rule.iter().copied().max_by(|a, b| a.visible.w.total_cmp(&b.visible.w))?;
    let fits = |(lo, hi): (f64, f64)| lo <= hi;
    let whale = kind == VisitorKind::Whale;
    let choices = [(&rule[..], true), (&rule[..], !whale), (&[widest][..], true), (&[widest][..], !whale)];
    let b = choices.into_iter().map(|(screens, ground)| band(kind, t, screens, ground)).find(|&b| fits(b));
    // A whale is seen behind the reef: the upper half of its band keeps its belly and fin clear of it.
    let roll = if whale { roll * 0.5 } else { roll };
    match b {
        Some(b) => Some(line_in(kind, b, roll)),
        None => {
            let e = kind.extent();
            let v = widest.visible;
            Some((v.y + v.h / 2.0 + (e.up - e.down) / 2.0, 0.0))
        }
    }
}

/// The rare kind a roll in 0..1 asks for; the rest of the rolls leave the common visit.
fn rare_kind(roll: f64) -> Option<VisitorKind> {
    match roll {
        r if (0.0..0.09).contains(&r) => Some(VisitorKind::Manta),
        r if (0.09..0.18).contains(&r) => Some(VisitorKind::Dolphins),
        r if (0.18..0.27).contains(&r) => Some(VisitorKind::Boat),
        r if (0.27..0.31).contains(&r) => Some(VisitorKind::Shark),
        r if (0.31..0.35).contains(&r) => Some(VisitorKind::Bottle),
        r if (0.35..0.36).contains(&r) => Some(VisitorKind::Diver),
        r if (0.36..0.37).contains(&r) => Some(VisitorKind::Swordfish),
        _ => None,
    }
}

/// A visit of a rare `kind` starting at step 0, or None when the tank cannot hold it. A crossing uses `y_roll`
/// in the whole of its band and never `place`'s fallbacks. `rolls` are its details: the bottle's column; whether the
/// boat anchors, where and how long; where each dive of the dolphins is. `earlier` are the visits of the slots before.
#[allow(clippy::too_many_arguments)]
fn rare_visit(world: &World, terrain: &Terrain, scene: &Scene, earlier: &[Visit], kind: VisitorKind, left_to_right: bool, y_roll: f64, rolls: [f64; 3]) -> Option<Visit> {
    let width = terrain.x_max - terrain.x_min;
    let (y, bob, detail) = match kind {
        VisitorKind::Bottle => {
            let x = place::bottle_column(world, terrain, scene, rolls[0])?;
            (terrain.surface, 0.0, Detail::Bottle { x })
        }
        VisitorKind::Manta | VisitorKind::Swordfish | VisitorKind::Shark => {
            let max = if kind == VisitorKind::Swordfish { SWORDFISH_MAX_WIDTH } else { f64::INFINITY };
            let min = if kind == VisitorKind::Shark { SHARK_MIN_WIDTH } else { RARE_MIN_WIDTH };
            let screens = rule_screens(world, terrain);
            if !(min..=max).contains(&width) || screens.is_empty() {
                return None;
            }
            let (lo, hi) = band(kind, terrain, &screens, true);
            if !(lo <= hi) {
                return None;
            }
            // The shark is seen behind the reef, high up like the whale.
            let roll = if kind == VisitorKind::Shark { y_roll * 0.5 } else { y_roll };
            let (y, bob) = line_in(kind, (lo, hi), roll);
            (y, bob, Detail::None)
        }
        VisitorKind::Boat => {
            if !(width >= RARE_MIN_WIDTH && world.screens.iter().any(|s| place::shows_surface(terrain, s))) {
                return None;
            }
            let [chance, column, stay] = rolls;
            let anchor = (chance < ANCHOR_CHANCE)
                .then(|| place::anchor_column(world, terrain, scene, earlier, left_to_right, column))
                .flatten()
                .map(|x| Anchor { x, stay: ((ANCHOR_STAY_SECS.0 + stay * (ANCHOR_STAY_SECS.1 - ANCHOR_STAY_SECS.0)) * STEP_F) as u64 });
            let mut v = Visit { kind, start_step: 0, y: terrain.surface, left_to_right, bob: 0.0, detail: Detail::Boat { anchor } };
            // Too long with the anchor: it passes without one.
            if v.steps(terrain) > MAX_RARE_STEPS {
                v.detail = Detail::Boat { anchor: None };
            }
            (v.y, v.bob, v.detail)
        }
        VisitorKind::Dolphins => {
            let cx = place::dive_centres(world, terrain, left_to_right, rolls)?;
            (terrain.surface, 0.0, Detail::Dolphins { cx })
        }
        VisitorKind::Diver => {
            let (from_left, detail) = place::diver_way(terrain, scene, left_to_right)?;
            // His side may be blocked: then he comes from the other.
            let v = Visit { kind, start_step: 0, y: terrain.surface, left_to_right: from_left, bob: 0.0, detail };
            return (v.moving_steps(terrain) <= MAX_RARE_STEPS).then_some(v);
        }
        VisitorKind::Whale | VisitorKind::Turtle => return None,
    };
    let v = Visit { kind, start_step: 0, y, left_to_right, bob, detail };
    (v.moving_steps(terrain) <= MAX_RARE_STEPS).then_some(v)
}

/// The visits of a segment, ascending by start: the first 20 to 90 s in, then every 4 to 8 min, none
/// in the last minute and none that would still be moving when the segment ends. The rolls of each
/// visit are drawn whether or not it fits, so the stream never depends on the tank. A slot whose rare roll
/// asks for a kind that is not used yet and fits holds that kind instead of its whale or turtle.
pub fn schedule(world: &World, terrain: &Terrain, scene: &Scene, scene_seed: u64) -> Vec<Visit> {
    let mut rng = Rng::new(mix(scene_seed, VISITOR_LANE));
    let mut rare = Rng::new(mix(scene_seed, RARE_LANE));
    let mut out: Vec<Visit> = Vec::new();
    let width = terrain.x_max - terrain.x_min;
    if !(width.is_finite() && width > 0.0) {
        return out;
    }
    let steps = |(a, b): (f64, f64), rng: &mut Rng| rng.range(a * STEP_F, b * STEP_F) as u64;
    let last_start = SEGMENT_STEPS - (END_FREE_SECS * STEP_F) as u64;
    let mut start = steps(FIRST_SECS, &mut rng);
    for slot in 0..MAX_VISITS {
        let (kind_roll, dir_roll, y_roll) = (rng.f64(), rng.f64(), rng.f64());
        let gap = steps(GAP_SECS, &mut rng);
        let rare_roll = rare.f64();
        let left_to_right = dir_roll < 0.5;
        if start <= last_start {
            let special = rare_kind(rare_roll).filter(|&k| out.iter().all(|v| v.kind != k)).and_then(|k| {
                let mut detail = Rng::new(mix(mix(scene_seed, DETAIL_LANE), slot as u64));
                let rolls = [detail.f64(), detail.f64(), detail.f64()];
                let mut v = rare_visit(world, terrain, scene, &out, k, left_to_right, y_roll, rolls)?;
                v.start_step = start;
                (start.saturating_add(v.moving_steps(terrain)) < SEGMENT_STEPS).then_some(v)
            });
            if let Some(v) = special {
                out.push(v);
            } else {
                let kind = if width >= WHALE_MIN_WIDTH && kind_roll < WHALE_CHANCE { VisitorKind::Whale } else { VisitorKind::Turtle };
                if start.saturating_add(crossing_steps(kind, terrain)) < SEGMENT_STEPS {
                    if let Some((y, bob)) = place(world, terrain, kind, y_roll) {
                        out.push(Visit { kind, start_step: start, y, left_to_right, bob, detail: Detail::None });
                    }
                }
            }
        }
        start += gap;
        if start > last_start {
            break;
        }
    }
    out
}

/// The point of a straight crossing's line `k` steps after its start, bob included; `k` may be before it or past its end.
fn line_at(visit: &Visit, terrain: &Terrain, k: f64) -> V2 {
    let t = k * DT;
    let half = visit.kind.extent().half_w;
    let d = match visit.kind {
        VisitorKind::Swordfish => travel(visit.kind, terrain) * k / SWORDFISH_STEPS as f64,
        VisitorKind::Manta => MANTA_SPEED * t,
        VisitorKind::Shark => SHARK_SPEED * t,
        _ => SPEED * t,
    };
    let x = if visit.left_to_right { terrain.x_min - half + d } else { terrain.x_max + half - d };
    let (_, omega) = visit.kind.bob();
    V2::new(x, visit.y + visit.bob * (omega * t).sin())
}

/// Where the visit's body centre is at `local_step`, bob included; None outside the crossing and for a
/// visitor that does not just cross the tank (bottle, boat, dolphins, diver).
pub fn visitor_at(visit: &Visit, terrain: &Terrain, local_step: u64) -> Option<V2> {
    let k = local_step.checked_sub(visit.start_step)?;
    if matches!(visit.kind, VisitorKind::Bottle | VisitorKind::Boat | VisitorKind::Dolphins | VisitorKind::Diver) || k > crossing_steps(visit.kind, terrain) {
        return None;
    }
    Some(line_at(visit, terrain, k as f64))
}

/// Where the shark is for the fish: on its line, also before and after the visit while its centre is less than the
/// fear's reach outside the tank, so that nothing is frightened from one step to the next.
pub fn shark_at(visits: &[Visit], terrain: &Terrain, local_step: u64) -> Option<V2> {
    let v = visits.iter().find(|v| v.kind == VisitorKind::Shark)?;
    let p = line_at(v, terrain, local_step as f64 - v.start_step as f64);
    (terrain.x_min - FEAR_REACH..=terrain.x_max + FEAR_REACH).contains(&p.x).then_some(p)
}

/// How afraid something at `p` is of the shark, 0..=1.
pub fn fear(shark: Option<V2>, p: V2) -> f64 {
    shark.map_or(0.0, |s| ((FEAR_REACH - (s - p).len()) / FEAR_FADE).clamp(0.0, 1.0))
}

/// A visit that is at `progress` (0..=1) of its `steps` (the bottle: of its sinking and 10 s more) at the
/// returned step, which is `min_step` or later when the segment has not run that long yet, and always inside
/// the segment. For `render-png --visitor`. It goes where the roll 0.5 puts it: the middle of its band, the
/// middle free column; a boat anchors there whenever it can. None when the tank cannot hold the kind, never for the whale and the turtle.
pub fn forced(world: &World, terrain: &Terrain, scene: &Scene, kind: VisitorKind, progress: f64, min_step: u64) -> Option<(Visit, u64)> {
    let p = if progress.is_finite() { progress.clamp(0.0, 1.0) } else { 0.5 };
    let mut visit = match kind {
        VisitorKind::Whale | VisitorKind::Turtle => {
            let (y, bob) = place(world, terrain, kind, 0.5).unwrap_or((terrain.surface + 100.0, 0.0));
            Visit { kind, start_step: 0, y, left_to_right: true, bob, detail: Detail::None }
        }
        _ => {
            let chance = if kind == VisitorKind::Boat { 0.0 } else { 0.5 };
            rare_visit(world, terrain, scene, &[], kind, true, 0.5, [chance, 0.5, 0.5])?
        }
    };
    let span = match visit.detail {
        Detail::Bottle { .. } => visit.moving_steps(terrain).saturating_add(10 * STEP_HZ),
        Detail::None | Detail::Boat { .. } | Detail::Dolphins { .. } | Detail::Diver { .. } => visit.steps(terrain),
    };
    let last = SEGMENT_STEPS - 1;
    let offset = (p * span.min(last) as f64).round() as u64;
    let step = min_step.min(last).max(offset);
    visit.start_step = step - offset;
    Some((visit, step))
}

const STEP_F: f64 = STEP_HZ as f64;

#[cfg(test)]
mod tests;
