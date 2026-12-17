//! Jellyfish: slow drifters that rise through one column of the tank and start again at the bottom.
//! Where they live is fixed when the scene is built; `step` moves them on the 10 Hz plant tick, so
//! position and pulse change on the same frame. Motion is the mockup's `step` (rise 3 + 4 max(0, sin
//! (2t + p)) px/s times 0.6, sideways sin(0.3t + p) * 2 px/s), with the sideways part integrated
//! exactly so it is a bounded swing, and the wrap hidden by a fade instead of a pop.

use super::place::shown_width;
use super::population::trench_top;
use crate::geom::{RectMm, V2};
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;
use crate::world::{World, ART_MM};

const JELLY_LANE: u64 = 0xF15B_0006;
/// One jellyfish per this much shown width, at most `MAX_JELLIES`, mm.
const PER_JELLY_MM: f64 = 250.0;
const MAX_JELLIES: usize = 6;
/// Mockup's top of the water for a jelly: 18 px under the surface, mm.
const TOP_BELOW_SURFACE: f64 = 18.0 * ART_MM;
/// Sideways swing: amplitude of 3 mm/s at 0.3 rad/s, mm.
pub const SWING: f64 = 2.0 * ART_MM / 0.3;
/// The widest the animal gets around `pos.x` (bell at full pulse, tentacle sway), mm.
pub const HALF_W: f64 = 14.0;
/// Bell height above `pos` at full pulse and tentacle length below it, mm.
pub const BELL_H: f64 = 12.5;
pub const TENT_LEN: f64 = 32.0;
/// Clearance kept from the ground when working out the lowest `pos.y`, mm.
const FLOOR_GAP: f64 = 4.0;
/// A range shorter than this has no room for a jelly, mm.
const MIN_RANGE: f64 = 50.0;
/// Fade in at the bottom / out at the top over this much of the range (a third of it at most), mm.
const FADE_MM: f64 = 30.0;
/// Candidate columns tried per jelly before it is skipped.
const TRIES: usize = 12;
/// The plant tick, seconds.
const TICK: f64 = super::PLANT_DIV as f64 * super::DT;

#[derive(Clone, Debug)]
pub struct Jelly {
    /// Centre of the bell's lower edge, mm.
    pub pos: V2,
    pub phase: f64,
    /// Colour set 0..=2.
    pub palette: u8,
    /// Lives in a deep zone: visible by day too.
    pub deep: bool,
    /// Centre of the sideways swing, mm.
    pub xc: f64,
    /// Highest and lowest `pos.y`, mm. At `top` it wraps to `bottom`.
    pub top: f64,
    pub bottom: f64,
}

impl Jelly {
    /// 0 at the ends of the range, 1 in the middle, smooth: what the renderer multiplies opacity by.
    pub fn fade(&self) -> f64 {
        let l = FADE_MM.min((self.bottom - self.top) / 3.0);
        if l.is_nan() || l <= 0.0 || !self.pos.y.is_finite() {
            return 1.0;
        }
        let f = ((self.pos.y - self.top) / l).min((self.bottom - self.pos.y) / l).clamp(0.0, 1.0);
        f * f * (3.0 - 2.0 * f)
    }
}

/// x of the swing at plant time `t`.
fn swing_x(xc: f64, phase: f64, t: f64) -> f64 {
    xc - SWING * (0.3 * t + phase).cos()
}

/// Points of the animal below which / beside which nothing may be solid, relative to `pos`: bell
/// edges and top, tentacle ends and middle. (dx, dy) in mm.
pub const BODY: [(f64, f64); 11] = [
    (-HALF_W, 0.0),
    (HALF_W, 0.0),
    (0.0, -BELL_H),
    (-HALF_W, -BELL_H / 2.0),
    (HALF_W, -BELL_H / 2.0),
    (-HALF_W, TENT_LEN),
    (HALF_W, TENT_LEN),
    (0.0, TENT_LEN),
    (-HALF_W, TENT_LEN / 2.0),
    (HALF_W, TENT_LEN / 2.0),
    (0.0, 0.0),
];

/// Nothing of the animal at `p` is in solid ground, with 2 mm to spare below.
fn clear(t: &Terrain, p: V2) -> bool {
    BODY.iter().all(|&(dx, dy)| !t.solid(p.x + dx, p.y + dy) && !t.solid(p.x + dx, p.y + dy + 2.0))
}

/// Every position the animal can take in `[top, bottom]` over its swing is clear.
fn range_clear(t: &Terrain, xc: f64, top: f64, bottom: f64) -> bool {
    let mut y = top;
    while y <= bottom + 1e-9 {
        for k in 0..=8 {
            let x = xc - SWING + 2.0 * SWING * f64::from(k) / 8.0;
            if !clear(t, V2::new(x, y)) {
                return false;
            }
        }
        y += 4.0;
    }
    true
}

/// Shown width of each zone, mm (1 mm columns).
fn zone_widths(world: &World, t: &Terrain) -> Vec<f64> {
    t.zones()
        .iter()
        .map(|z| {
            let (mut x, mut n) = (z.x0.ceil() + 0.5, 0.0);
            while x < z.x1 {
                n += f64::from(u8::from(world.shown(x)));
                x += 1.0;
            }
            n
        })
        .collect()
}

/// How many jellies each zone gets out of `n`: every deep zone one while any are left, then one
/// for the widest shallow zone, then the rest by shown width (largest quotient first).
fn share(zones: &[crate::terrain::Zone], widths: &[f64], n: usize) -> Vec<usize> {
    let mut c = vec![0usize; zones.len()];
    let mut left = n;
    for (i, z) in zones.iter().enumerate() {
        if z.deep && left > 0 && widths[i] > 0.0 {
            c[i] = 1;
            left -= 1;
        }
    }
    let widest = (0..zones.len()).filter(|&i| !zones[i].deep && widths[i] > 0.0).max_by(|&a, &b| widths[a].total_cmp(&widths[b]).then(b.cmp(&a)));
    if let (true, Some(i)) = (left > 0, widest) {
        c[i] += 1;
        left -= 1;
    }
    for _ in 0..left {
        let best = (0..zones.len()).filter(|&i| widths[i] > 0.0).max_by(|&a, &b| (widths[a] / (c[a] + 1) as f64).total_cmp(&(widths[b] / (c[b] + 1) as f64)).then(b.cmp(&a)));
        match best {
            Some(i) => c[i] += 1,
            None => break,
        }
    }
    c
}

/// Range of `pos.y` in column `xc` of zone `i`, or None without room: the zone's water from its
/// top (surface, or the trench's rim) to above the ground, cut to the rows some screen shows there.
/// A deep one keeps to the lowest screen: the gap above a laptop is hidden water, and deep jellies
/// are the ones that must always be in sight.
fn range_at(world: &World, t: &Terrain, i: usize, xc: f64) -> Option<(f64, f64)> {
    let z = t.zones().get(i)?;
    let rects: Vec<RectMm> = world.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(xc)).map(|s| s.visible).collect();
    let view = if z.deep { rects.into_iter().max_by(|a, b| a.bottom().total_cmp(&b.bottom()))? } else { RectMm::hull(rects.into_iter())? };
    let water_top = if z.deep { trench_top(t, i) } else { t.surface + TOP_BELOW_SURFACE };
    let mut floor = f64::INFINITY;
    let mut x = xc - SWING - HALF_W;
    while x <= xc + SWING + HALF_W + 1e-9 {
        floor = floor.min(t.ground(x));
        x += 2.0;
    }
    let top = water_top.max(view.y + 4.0);
    let bottom = (floor - TENT_LEN - FLOOR_GAP).min(view.bottom() - 4.0);
    (bottom - top >= MIN_RANGE && range_clear(t, xc, top, bottom)).then_some((top, bottom))
}

/// The jellies of a fresh scene, from an RNG lane of their own.
pub fn spawn(world: &World, t: &Terrain, scene_seed: u64) -> Vec<Jelly> {
    let wanted = shown_width(world) / PER_JELLY_MM;
    if !wanted.is_finite() {
        return Vec::new();
    }
    let n = (wanted.round() as usize).clamp(1, MAX_JELLIES);
    let widths = zone_widths(world, t);
    let counts = share(t.zones(), &widths, n);
    let mut rng = Rng::new(mix(scene_seed, JELLY_LANE));
    let mut out = Vec::new();
    for (i, z) in t.zones().iter().enumerate() {
        let c = counts[i];
        let (lo, hi) = (z.x0 + SWING + HALF_W, z.x1 - SWING - HALF_W);
        for k in 0..c {
            // Strata across the zone, so two glows rarely sit on each other.
            let (a, b) = (lo + (hi - lo) * k as f64 / c as f64, lo + (hi - lo) * (k + 1) as f64 / c as f64);
            let found = (0..TRIES).find_map(|_| {
                let xc = if hi > lo { rng.range(a, b) } else { (z.x0 + z.x1) / 2.0 };
                let shown = [-SWING, 0.0, SWING].iter().all(|d| world.shown(xc + d));
                if !shown {
                    return None;
                }
                range_at(world, t, i, xc).map(|r| (xc, r))
            });
            let phase = rng.range(0.0, std::f64::consts::TAU);
            let palette = (rng.next_u64() % 3) as u8;
            let u = rng.f64();
            let Some((xc, (top, bottom))) = found else { continue };
            out.push(Jelly { pos: V2::new(swing_x(xc, phase, 0.0), top + (bottom - top) * u), phase, palette, deep: z.deep, xc, top, bottom });
        }
    }
    out
}

/// Move every jelly to plant time `t` (seconds), one tick of `TICK` after the last.
pub fn step(jellies: &mut [Jelly], t: f64) {
    for j in jellies {
        let rise = (3.0 + 4.0 * (2.0 * t + j.phase).sin().max(0.0)) * 0.6 * ART_MM;
        j.pos.y -= rise * TICK;
        if j.pos.y < j.top {
            j.pos.y = j.bottom;
        }
        j.pos.y = j.pos.y.clamp(j.top, j.bottom);
        j.pos.x = swing_x(j.xc, j.phase, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::{new_scene, testkit::world_of, Sim};

    fn wanted(w: &World) -> usize {
        ((shown_width(w) / PER_JELLY_MM).round() as usize).clamp(1, MAX_JELLIES)
    }

    #[test]
    fn count_follows_the_shown_width_and_is_capped() {
        let mut total = 0;
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..12u64 {
                let s = new_scene(&w, seed, 0);
                let n = s.jellies.len();
                total += n;
                assert!(n <= wanted(&w) && n <= MAX_JELLIES, "{name} seed {seed}: {n} of {}", wanted(&w));
                // A 120 x 90 mm screen has no column with room for one: skipped, not squeezed in.
                assert!(n >= 1 || name == "small", "{name} seed {seed}: none");
            }
        }
        assert!(total > 100);
        let d = world_of("docked");
        assert_eq!(wanted(&d), 6, "docked is wide enough for the cap");
        let full = (0..20u64).filter(|&s| new_scene(&d, s, 0).jellies.len() == 6).count();
        assert!(full >= 15, "docked shows its six in {full}/20 seeds");
        assert_eq!(wanted(&world_of("mobile")), 1);
    }

    #[test]
    fn a_very_wide_tank_still_gets_six() {
        let w = crate::sim::testkit::sized_world(6000.0, 300.0, 6000);
        for seed in 0..4u64 {
            let n = new_scene(&w, seed, 0).jellies.len();
            assert!((1..=6).contains(&n) && n >= 5, "seed {seed}: {n}");
        }
    }

    #[test]
    fn every_deep_zone_has_one_while_any_are_left_and_docked_laptop_has_it() {
        let w = world_of("docked");
        let (mut deep_seen, mut zones_seen) = (0, 0);
        for seed in 0..20u64 {
            let s = new_scene(&w, seed, 0);
            let deep_zones = s.terrain.zones().iter().filter(|z| z.deep).count();
            let deep = s.jellies.iter().filter(|j| j.deep).count();
            zones_seen += deep_zones;
            deep_seen += deep;
            assert!(s.jellies.iter().all(|j| j.deep == s.terrain.zone_at(j.xc).is_some_and(|z| z.deep)), "seed {seed}: deep flag wrong");
            if deep_zones > 0 {
                assert!(deep >= 1, "seed {seed}: {deep_zones} deep zones, no deep jelly");
            }
            if wanted(&w) > deep_zones {
                assert!(s.jellies.iter().any(|j| !j.deep), "seed {seed}: no shallow jelly");
            }
        }
        assert!(zones_seen >= 10, "docked has deep zones: {zones_seen}");
        assert!(deep_seen as f64 >= 0.8 * zones_seen as f64, "deep jellies {deep_seen} of {zones_seen} zones");
    }

    /// The animal's reach, written out here and not read from `BODY`: bell rim and top, hem,
    /// tentacle ends and middle, at 1 mm in from the widest.
    fn points(p: V2) -> Vec<V2> {
        let mut v = Vec::new();
        for dx in [-13.0, -9.0, 0.0, 9.0, 13.0] {
            for dy in [-12.0, -6.0, 0.0, 15.0, 31.0] {
                v.push(V2::new(p.x + dx, p.y + dy));
            }
        }
        v
    }

    #[test]
    fn deep_zones_come_first_then_the_widest_shallow_one() {
        let z = |deep| crate::terrain::Zone { x0: 0.0, x1: 1.0, floor_y: 0.0, depth: 0.0, deep };
        let zones = [z(false), z(true), z(false), z(true)];
        // The deep zones are so narrow that width alone would never give them one.
        let widths = [900.0, 60.0, 1000.0, 60.0];
        assert_eq!(share(&zones, &widths, 1), [0, 1, 0, 0]);
        assert_eq!(share(&zones, &widths, 2), [0, 1, 0, 1]);
        assert_eq!(share(&zones, &widths, 3), [0, 1, 1, 1]);
        assert_eq!(share(&zones, &widths, 6), [2, 1, 2, 1]);
    }

    #[test]
    fn an_hour_of_drifting_stays_out_of_solid_and_inside_the_range() {
        let mut jellies = 0;
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in [1u64, 2, 3, 7] {
                let s = new_scene(&w, seed, 0);
                let mut js = s.jellies.clone();
                jellies += js.len();
                for tick in 1..=36_000u64 {
                    step(&mut js, tick as f64 * TICK);
                    for j in &js {
                        assert!(j.pos.y >= j.top - 1e-9 && j.pos.y <= j.bottom + 1e-9, "{name} seed {seed} tick {tick}: y {} outside {}..{}", j.pos.y, j.top, j.bottom);
                        assert!((j.pos.x - j.xc).abs() <= SWING + 1e-9);
                        if tick % 7 == 0 {
                            for q in points(j.pos) {
                                assert!(!s.terrain.solid(q.x, q.y), "{name} seed {seed} tick {tick}: {q:?} in solid (jelly at {:?})", j.pos);
                            }
                        }
                    }
                }
            }
        }
        assert!(jellies > 100, "{jellies}");
    }

    #[test]
    fn jellies_sit_in_shown_columns_and_the_range_is_what_screens_show() {
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..6u64 {
                for j in &new_scene(&w, seed, 0).jellies {
                    for d in [-SWING, 0.0, SWING] {
                        assert!(w.shown(j.xc + d), "{name} seed {seed}: column {} hidden", j.xc + d);
                    }
                    let rows: Vec<RectMm> = w.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(j.xc)).map(|s| s.visible).collect();
                    let v = RectMm::hull(rows.into_iter()).unwrap();
                    assert!(j.top >= v.y && j.bottom <= v.bottom(), "{name} seed {seed}: range {}..{} not inside {}..{}", j.top, j.bottom, v.y, v.bottom());
                    assert!(j.bottom - j.top >= MIN_RANGE);
                }
            }
        }
    }

    #[test]
    fn a_deep_jelly_never_leaves_the_screen_that_shows_it() {
        let mut deep = 0;
        for name in fixtures::scene_worlds() {
            let w = world_of(name);
            for seed in 0..20u64 {
                for j in new_scene(&w, seed, 0).jellies.iter().filter(|j| j.deep) {
                    deep += 1;
                    let inside = |v: &RectMm| v.contains_x(j.xc) && j.top >= v.y && j.bottom <= v.bottom();
                    assert!(w.screens.iter().any(|s| inside(&s.visible)), "{name} seed {seed}: range {}..{} crosses hidden water", j.top, j.bottom);
                }
            }
        }
        assert!(deep > 20, "{deep}");
    }

    #[test]
    fn deep_ones_stay_in_their_trench_and_shallow_ones_under_the_surface() {
        let w = world_of("docked");
        let (mut deep, mut shallow) = (0, 0);
        for seed in 0..20u64 {
            let s = new_scene(&w, seed, 0);
            for j in &s.jellies {
                let i = s.terrain.zones().iter().position(|z| z.x0 <= j.xc && j.xc < z.x1).unwrap();
                if j.deep {
                    deep += 1;
                    assert!(j.top >= trench_top(&s.terrain, i) - 1e-9, "seed {seed}: deep jelly above its trench rim");
                } else {
                    shallow += 1;
                    assert!(j.top >= s.terrain.surface + TOP_BELOW_SURFACE - 1e-9);
                }
            }
        }
        assert!(deep > 0 && shallow > 0);
    }

    #[test]
    fn jellies_move_only_on_plant_ticks() {
        let mut sim = Sim::new(world_of("docked"), 3, 0);
        assert!(!sim.state.jellies.is_empty());
        let snap = |s: &crate::sim::State| s.jellies.iter().map(|j| (j.pos.x.to_bits(), j.pos.y.to_bits())).collect::<Vec<_>>();
        let (mut moved, mut held) = (0, 0);
        for step in 1..=90u64 {
            let (before, tick) = (snap(&sim.state), sim.state.plant_tick());
            sim.advance_to(step);
            let changed = snap(&sim.state) != before;
            if sim.state.plant_tick() != tick {
                assert!(changed, "step {step}: plant tick moved, jellies did not");
                moved += 1;
            } else {
                assert!(!changed, "step {step}: jellies moved between plant ticks");
                held += 1;
            }
        }
        assert_eq!((moved, held), (30, 60));
    }

    #[test]
    fn the_wrap_is_invisible_and_the_fade_is_smooth() {
        let j = |y: f64| Jelly { pos: V2::new(0.0, y), phase: 0.0, palette: 0, deep: false, xc: 0.0, top: 100.0, bottom: 400.0 };
        assert_eq!(j(100.0).fade(), 0.0);
        assert_eq!(j(400.0).fade(), 0.0);
        assert_eq!(j(250.0).fade(), 1.0);
        assert!(j(115.0).fade() > 0.0 && j(115.0).fade() < 1.0);
        assert!(j(110.0).fade() < j(120.0).fade() && j(390.0).fade() < j(380.0).fade());
        // Short range: the fade shrinks with it, and is still 0 at the ends and 1 in the middle.
        let short = Jelly { top: 100.0, bottom: 130.0, ..j(0.0) };
        let at = |y: f64| Jelly { pos: V2::new(0.0, y), ..short.clone() }.fade();
        assert_eq!((at(100.0), at(130.0), at(115.0)), (0.0, 0.0, 1.0));
        // A stepped jelly wraps while it is invisible.
        let mut js = vec![j(101.0)];
        let mut wrapped = false;
        for k in 1..400u64 {
            let prev = js[0].pos.y;
            step(&mut js, k as f64 * TICK);
            if js[0].pos.y > prev {
                assert!(js[0].fade() < 0.01 && j(prev).fade() < 0.01, "wrap seen: was {prev}, fade after {}", js[0].fade());
                wrapped = true;
                break;
            }
        }
        assert!(wrapped, "never wrapped");
    }

    #[test]
    fn spawning_is_deterministic_and_on_its_own_lane() {
        let w = world_of("docked");
        let a = new_scene(&w, 5, 0);
        let b = new_scene(&w, 5, 0);
        let key = |s: &crate::sim::State| s.jellies.iter().map(|j| (j.pos.x.to_bits(), j.pos.y.to_bits(), j.palette)).collect::<Vec<_>>();
        assert_eq!(key(&a), key(&b));
        assert_ne!(key(&a), key(&new_scene(&w, 6, 0)));
    }
}
