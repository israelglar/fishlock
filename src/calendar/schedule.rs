//! Per-segment event schedule: what the calendar asks of this segment's scene. Built once in
//! `new_scene`, after plants and fish, from the clock and the segment; stored in `Scene::events`.
//! Empty events add nothing to the scene's hash, so an ordinary day is exactly the old tank.
use super::clock::{civil_from_days, Date, LocalClock, DAY};
use super::fireworks::{fireworks, Burst};
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::sim::{fnv, Plant, PlantKind, Scene, HEART_GATHER_STEPS, HEART_HOLD_STEPS, SEGMENT_STEPS, STEP_HZ};
use crate::world::World;

/// The advent kelp: `plant` indexes `State::plants`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Advent {
    pub plant: usize,
    pub baubles: u8,
    pub star: bool,
}

/// Steps local to the segment (0..SEGMENT_STEPS), like `Visit::start_step`. End exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub start_step: u64,
    pub end_step: u64,
}

impl Window {
    pub fn contains(&self, step: u64) -> bool {
        (self.start_step..self.end_step).contains(&step)
    }
}

/// What the calendar adds to one segment's scene; empty on an ordinary day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Events {
    pub advent: Option<Advent>,
    /// The crab wears the Santa hat.
    pub hat: bool,
    /// New Year fireworks, sorted by start step.
    pub bursts: Vec<Burst>,
    /// 0..1 extra moonlight, constant for the segment.
    pub moon: f64,
    /// Coral spawning episodes.
    pub spawns: Vec<Window>,
    /// The 11:11 and 23:11 minutes inside this segment.
    pub elevens: Vec<Window>,
    /// The birthday heart: gather start to hold end; the rest is decided in the sim.
    pub heart: Option<Window>,
}

impl Events {
    pub fn is_empty(&self) -> bool {
        *self == Events::default()
    }
    pub fn hash_into(&self, h: &mut u64) {
        if self.is_empty() {
            return;
        }
        match self.advent {
            Some(a) => {
                fnv(h, 1);
                fnv(h, a.plant as u64);
                fnv(h, u64::from(a.baubles));
                fnv(h, u64::from(a.star));
            }
            None => fnv(h, 0),
        }
        fnv(h, u64::from(self.hat));
        if !self.bursts.is_empty() {
            fnv(h, self.bursts.len() as u64);
            for b in &self.bursts {
                fnv(h, b.start_step);
                for v in [b.x, b.y0, b.top, b.radius] {
                    fnv(h, v.to_bits());
                }
                fnv(h, b.seed);
            }
        }
        if self.moon != 0.0 {
            fnv(h, 0x4d4f_4f4e);
            fnv(h, self.moon.to_bits());
        }
        for (tag, ws) in [(0x5350_4157u64, &self.spawns), (0x1111, &self.elevens)] {
            if ws.is_empty() {
                continue;
            }
            fnv(h, tag);
            fnv(h, ws.len() as u64);
            for w in ws {
                fnv(h, w.start_step);
                fnv(h, w.end_step);
            }
        }
        if let Some(w) = self.heart {
            fnv(h, 0x4845_4152);
            fnv(h, w.start_step);
            fnv(h, w.end_step);
        }
    }
}

/// Baubles and star for a date: Dec 1-24 one per day, 24 on Dec 25-26, the star Dec 24-26.
fn advent_for(d: Date) -> Option<(u8, bool)> {
    match (d.m, d.d) {
        (12, 1..=24) => Some((d.d as u8, d.d == 24)),
        (12, 25..=26) => Some((24, true)),
        _ => None,
    }
}

/// Tallest kelp rooted on the largest visible screen, else the tallest anywhere.
pub(crate) fn tree(world: &World, plants: &[Plant]) -> Option<usize> {
    let big = world.screens.iter().filter(|s| !s.mirror).max_by(|a, b| (a.visible.w * a.visible.h).total_cmp(&(b.visible.w * b.visible.h)));
    let on_big = |p: &Plant| big.is_some_and(|s| s.visible.contains_x(p.x) && p.base_y >= s.visible.y && p.base_y <= s.visible.bottom());
    let mut best: Option<(usize, bool, f64)> = None;
    for (i, p) in plants.iter().enumerate() {
        if !matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp) {
            continue;
        }
        let key = (on_big(p), p.height);
        if best.is_none_or(|(_, b, h)| key.0 && !b || key.0 == b && key.1 > h) {
            best = Some((i, key.0, key.1));
        }
    }
    best.map(|b| b.0)
}

/// The calendar events of `segment`, dated at the segment's start; empty without a clock.
pub fn schedule(clock: &LocalClock, world: &World, terrain: &Terrain, plants: &[Plant], scene: &Scene, scene_seed: u64, segment: u64) -> Events {
    let Some(date) = clock.date_at(segment.saturating_mul(SEGMENT_STEPS)) else { return Events::default() };
    let advent = advent_for(date).and_then(|(baubles, star)| Some(Advent { plant: tree(world, plants)?, baubles, star }));
    Events { advent, hat: date.m == 12 && (24..=26).contains(&date.d), bursts: fireworks(clock, world, terrain, &scene.vents, scene_seed, segment),
        moon: super::moon::moonlight(clock, segment),
        spawns: super::moon::spawns(clock, !scene.corals.is_empty(), scene_seed, segment),
        elevens: elevens(clock, segment),
        heart: heart_window(clock, scene_seed, segment),
    }
}

/// The local minutes 11:11 and 23:11 inside `segment`, clipped to it (spec 3.5).
pub fn elevens(clock: &LocalClock, segment: u64) -> Vec<Window> {
    let Some(l0) = clock.secs_at(segment.saturating_mul(SEGMENT_STEPS)) else { return Vec::new() };
    let len = (SEGMENT_STEPS / STEP_HZ) as i64;
    let mut out = Vec::new();
    for day in l0.div_euclid(DAY)..=(l0 + len).div_euclid(DAY) {
        for m in [11 * 3600 + 11 * 60, 23 * 3600 + 11 * 60] {
            let (a, b) = ((day * DAY + m).max(l0), (day * DAY + m + 60).min(l0 + len));
            if a < b {
                out.push(Window { start_step: (a - l0) as u64 * STEP_HZ, end_step: (b - l0) as u64 * STEP_HZ });
            }
        }
    }
    out
}

const HEART_LANE: u64 = 0x4EA2_0001;
/// The gather never starts in a segment's first 20 s; the hold is over 30 s before it ends (spec 3.4).
const HEART_FIRST_SECS: u64 = 20;
const HEART_LAST_SECS: u64 = 30;

/// The birthday heart's window in `segment` (spec 3.4), gather start to hold end: one at a random step on a birthday,
/// the whole window on that local date, so a segment crossing midnight only uses its birthday side.
pub fn heart_window(clock: &LocalClock, scene_seed: u64, segment: u64) -> Option<Window> {
    if clock.birthdays.is_empty() {
        return None;
    }
    let l0 = clock.secs_at(segment.saturating_mul(SEGMENT_STEPS))?;
    let len = HEART_GATHER_STEPS + HEART_HOLD_STEPS;
    let (first, last) = (HEART_FIRST_SECS * STEP_HZ, SEGMENT_STEPS - HEART_LAST_SECS * STEP_HZ - len);
    let secs = (SEGMENT_STEPS / STEP_HZ) as i64;
    // Inclusive ranges of allowed gather starts, one per birthday the segment touches (at most two).
    let mut spans: Vec<(u64, u64)> = Vec::new();
    for day in l0.div_euclid(DAY)..=l0.saturating_add(secs).div_euclid(DAY) {
        if !clock.is_birthday(civil_from_days(day)) {
            continue;
        }
        let from = (day.saturating_mul(DAY) - l0).max(0) as u64 * STEP_HZ;
        let to = (day.saturating_add(1).saturating_mul(DAY) - l0).max(0) as u64 * STEP_HZ;
        let (lo, hi) = (from.max(first), to.saturating_sub(len).min(last));
        if lo <= hi {
            spans.push((lo, hi));
        }
    }
    let total: u64 = spans.iter().map(|&(lo, hi)| hi - lo + 1).sum();
    if total == 0 {
        return None;
    }
    let mut k = ((Rng::new(mix(scene_seed, HEART_LANE)).f64() * total as f64) as u64).min(total - 1);
    for (lo, hi) in spans {
        if k <= hi - lo {
            return Some(Window { start_step: lo + k, end_step: lo + k + len });
        }
        k -= hi - lo + 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::{days_from_civil, DAY};
    use crate::fixtures;
    use crate::calendar::MonthDay;
    use crate::sim::{new_scene, Sim};
    use crate::world::World;

    fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }
    fn noon(m: u32, d: u32) -> LocalClock {
        LocalClock::at(days_from_civil(2026, m, d) * DAY + 12 * 3600)
    }

    #[test]
    fn advent_counts_follow_the_date() {
        let w = world_of("docked");
        let st = new_scene(&w, 1, 0);
        let plants = &st.plants;
        assert!(plants.iter().any(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)), "docked seed 1 has no kelp: pick another seed");
        let count = |m, d| schedule(&noon(m, d), &w, &st.terrain, plants, &st.scene, st.scene_seed, 0).advent.map(|a| (a.baubles, a.star));
        assert_eq!(count(11, 30), None);
        assert_eq!(count(12, 1), Some((1, false)));
        assert_eq!(count(12, 19), Some((19, false)));
        assert_eq!(count(12, 23), Some((23, false)));
        assert_eq!(count(12, 24), Some((24, true)));
        assert_eq!(count(12, 26), Some((24, true)));
        assert_eq!(count(12, 27), None);
        assert_eq!(count(6, 15), None);
    }

    #[test]
    fn the_hat_is_for_christmas_only() {
        let w = world_of("docked");
        let st = new_scene(&w, 1, 0);
        let plants = &st.plants;
        for (d, want) in [(23, false), (24, true), (25, true), (26, true), (27, false)] {
            assert_eq!(schedule(&noon(12, d), &w, &st.terrain, plants, &st.scene, st.scene_seed, 0).hat, want, "Dec {d}");
        }
    }

    #[test]
    fn the_date_is_the_segment_start() {
        let w = world_of("docked");
        let st = new_scene(&w, 1, 0);
        let plants = &st.plants;
        // 23:50 on Nov 30: segment 0 is November, segment 1 starts on Dec 1 at 00:20
        let c = LocalClock::at(days_from_civil(2026, 11, 30) * DAY + 23 * 3600 + 50 * 60);
        assert!(schedule(&c, &w, &st.terrain, plants, &st.scene, st.scene_seed, 0).advent.is_none());
        assert_eq!(schedule(&c, &w, &st.terrain, plants, &st.scene, st.scene_seed, 1).advent.map(|a| a.baubles), Some(1));
    }

    #[test]
    fn the_tree_is_the_tallest_kelp_on_the_biggest_screen() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            let big = w.screens.iter().filter(|s| !s.mirror)
                .max_by(|a, b| (a.visible.w * a.visible.h).total_cmp(&(b.visible.w * b.visible.h))).unwrap();
            // docked has two equal externals; `max_by` keeps the last of equal maxima, so screen 1.
            if name == "docked" {
                assert_eq!(w.screens.iter().position(|s| std::ptr::eq(s, big)), Some(1));
            }
            let mut with_tree = 0;
            for seed in 0..50u64 {
                let st = new_scene(&w, seed, 0);
        let plants = &st.plants;
                let Some(a) = schedule(&noon(12, 19), &w, &st.terrain, plants, &st.scene, st.scene_seed, 0).advent else {
                    assert!(!plants.iter().any(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)), "{name} {seed}");
                    continue;
                };
                with_tree += 1;
                let p = &plants[a.plant];
                assert!(matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp));
                let on = |q: &crate::sim::Plant| big.visible.contains_x(q.x) && q.base_y >= big.visible.y && q.base_y <= big.visible.bottom();
                let rivals = plants.iter().filter(|q| matches!(q.kind, PlantKind::Kelp | PlantKind::GiantKelp));
                if rivals.clone().any(on) {
                    assert!(on(p), "{name} seed {seed}: tree not on the biggest screen");
                    assert!(rivals.filter(|q| on(q)).all(|q| q.height <= p.height), "{name} seed {seed}: not the tallest");
                } else {
                    assert!(rivals.clone().all(|q| q.height <= p.height), "{name} seed {seed}: fallback is not the tallest kelp");
                }
            }
            if ["docked", "row3", "wide-right", "wide-left", "wide-only"].contains(&name) {
                assert!(with_tree >= 45, "{name}: a tree in only {with_tree} of 50 seeds");
            }
        }
    }

    fn kelp(x: f64, height: f64) -> Plant {
        Plant { kind: PlantKind::Kelp, x, base_y: 300.0, height, phase: 0.0, palette: 0, seed: 0 }
    }

    #[test]
    fn equal_kelp_on_the_big_screen_pick_the_lower_index() {
        let w = world_of("docked");
        // both rooted on docked's screen 1 (x 613..1210, y 0..336), equal height
        assert_eq!(tree(&w, &[kelp(700.0, 200.0), kelp(900.0, 200.0)]), Some(0));
        assert_eq!(tree(&w, &[kelp(900.0, 200.0), kelp(700.0, 200.0)]), Some(0));
        // a taller one on the big screen still wins over the earlier one
        assert_eq!(tree(&w, &[kelp(700.0, 200.0), kelp(900.0, 250.0)]), Some(1));
    }

    fn bday(m: u32, d: u32, secs: i64, list: &[(u32, u32)]) -> LocalClock {
        LocalClock::at(days_from_civil(2026, m, d) * DAY + secs).with_birthdays(list.iter().map(|&(m, d)| MonthDay { m, d }).collect())
    }
    const LEN: u64 = HEART_GATHER_STEPS + HEART_HOLD_STEPS;

    #[test]
    fn a_birthday_gives_each_segment_one_heart_window() {
        let c = bday(3, 14, 12 * 3600, &[(3, 14)]);
        let mut starts = std::collections::BTreeSet::new();
        for seed in 0..200u64 {
            for s in 0..4u64 {
                let w = heart_window(&c, mix(seed, s), s).expect("a window on the birthday");
                assert_eq!(w.end_step - w.start_step, LEN);
                assert!(w.start_step >= 20 * STEP_HZ && w.end_step <= SEGMENT_STEPS - 30 * STEP_HZ, "{w:?}");
                starts.insert(w.start_step);
            }
        }
        assert!(starts.len() > 700, "{} distinct starts", starts.len());
        assert_eq!(heart_window(&bday(3, 15, 12 * 3600, &[(3, 14)]), 1, 0), None);
        assert_eq!(heart_window(&bday(3, 14, 12 * 3600, &[]), 1, 0), None);
        assert_eq!(heart_window(&LocalClock::none().with_birthdays(vec![MonthDay { m: 3, d: 14 }]), 1, 0), None);
    }

    #[test]
    fn a_feb_29_birthday_has_its_heart_on_feb_28_in_other_years() {
        let at = |y, m, d| LocalClock::at(days_from_civil(y, m, d) * DAY + 12 * 3600).with_birthdays(vec![MonthDay { m: 2, d: 29 }]);
        assert!(heart_window(&at(2027, 2, 28), 1, 0).is_some());
        assert!(heart_window(&at(2028, 2, 28), 1, 0).is_none());
        assert!(heart_window(&at(2028, 2, 29), 1, 0).is_some());
        assert!(heart_window(&at(2027, 3, 1), 1, 0).is_none());
    }

    #[test]
    fn a_heart_stays_on_the_birthday_side_of_midnight() {
        let eve = bday(3, 13, 23 * 3600 + 50 * 60, &[(3, 14)]); // the birthday starts 600 s in
        let last = bday(3, 14, 23 * 3600 + 50 * 60, &[(3, 14)]); // the birthday ends 600 s in
        let late = bday(3, 14, 23 * 3600 + 59 * 60 + 50, &[(3, 14)]); // 10 s of it left
        for seed in 0..200u64 {
            let w = heart_window(&eve, seed, 0).expect("after midnight");
            assert!(w.start_step >= 600 * STEP_HZ, "{w:?}");
            let w = heart_window(&last, seed, 0).expect("before midnight");
            assert!(w.end_step <= 600 * STEP_HZ, "{w:?}");
            assert_eq!(heart_window(&late, seed, 0), None);
        }
        // two birthdays in a row: either side, never across midnight
        let both = bday(3, 14, 23 * 3600 + 50 * 60, &[(3, 14), (3, 15)]);
        let after = (0..200u64).filter(|&s| heart_window(&both, s, 0).unwrap().start_step >= 600 * STEP_HZ).count();
        assert!(after > 100 && after < 200, "{after}");
        assert!((0..200u64).all(|s| { let w = heart_window(&both, s, 0).unwrap(); w.end_step <= 600 * STEP_HZ || w.start_step >= 600 * STEP_HZ }));
    }

    #[test]
    fn no_events_leave_the_hash_as_it_was() {
        let w = world_of("docked");
        assert!(Sim::new(w.clone(), 7, 3000).state.plants.iter().any(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)), "docked seed 7 has no kelp: pick another seed");
        let plain = Sim::new(w.clone(), 7, 3000).state.hash();
        assert_eq!(Sim::with_clock(w.clone(), 7, 3000, LocalClock::none()).state.hash(), plain);
        assert_eq!(Sim::with_clock(w.clone(), 7, 3000, noon(6, 15)).state.hash(), plain);
        let full = Sim::with_clock(w.clone(), 7, 3000, noon(11, 24));
        assert_eq!(full.state.scene.events.moon, 1.0);
        assert_ne!(full.state.hash(), plain);
        assert_ne!(Sim::with_clock(w.clone(), 7, 3000, noon(12, 19)).state.hash(), plain);
        assert_ne!(Sim::with_clock(w.clone(), 7, 3000, noon(12, 19)).state.hash(),
                   Sim::with_clock(w.clone(), 7, 3000, noon(12, 20)).state.hash());
        let pi = |list: &[(u32, u32)]| Sim::with_clock(w.clone(), 7, 3000, bday(3, 14, 12 * 3600, list)).state.hash();
        assert_eq!(pi(&[]), plain);
        assert_eq!(pi(&[(5, 1)]), plain);
        assert_ne!(pi(&[(3, 14)]), plain);
    }

    #[test]
    fn eleven_eleven_is_one_minute_twice_a_day() {
        let at = |h: i64, m: i64, sec: i64| LocalClock::at(days_from_civil(2026, 6, 15) * DAY + h * 3600 + m * 60 + sec);
        let w = |a, b| vec![Window { start_step: a, end_step: b }];
        assert_eq!(elevens(&at(11, 0, 0), 0), w(19800, 21600));
        assert_eq!(elevens(&at(23, 0, 0), 0), w(19800, 21600));
        assert_eq!(elevens(&at(11, 10, 30), 0), w(900, 2700));
        assert_eq!(elevens(&at(11, 11, 30), 0), w(0, 900));
        assert!(elevens(&at(12, 0, 0), 0).is_empty());
        assert!(elevens(&at(0, 0, 0), 0).is_empty());
        assert_eq!(elevens(&at(10, 41, 0), 1), w(0, 1800));
        assert!(elevens(&LocalClock::none(), 0).is_empty());
    }
}
