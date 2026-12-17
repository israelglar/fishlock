//! Preferred depths. Every school and every loner (clownfish and anglers keep to their own spot)
//! likes some depth for 2-4 minutes, then picks another, so over half an hour the fish use the whole
//! height of the water instead of sinking where the hidden bands push them. Pure: the choice is a
//! function of the scene seed, who is asking and the epoch, so it needs no state beyond a cache.

use super::water::Water;
use super::{Fish, Species};
use crate::geom::{RectMm, V2};
use crate::rng::{mix, Rng};
use crate::terrain::Terrain;

const LANE: u64 = 0xF15B_0004;
/// An epoch lasts 120 to 240 s, in steps; each fish or school starts at its own offset.
const EPOCH_MIN: u64 = 3600;
const EPOCH_SPAN: u64 = 3600;
/// Tries to find a shown water point before giving up (no preference).
const TRIES: usize = 30;
/// The target stays this far above the ground and this far inside the shown water, mm.
const FLOOR_GAP: f64 = 32.0;
const TOP_GAP: f64 = 20.0;
/// The pull: nothing within `DEAD` mm of the target, then `GAIN` per mm up to `MAX` (mm/s^2).
/// Weak on purpose: schooling and avoidance (tens of mm/s^2) win, and a dive takes many seconds.
const DEAD: f64 = 25.0;
const GAIN: f64 = 0.2;
const MAX: f64 = 10.0;

/// Whose preference a fish follows: its school's, or its own (by index). None for residents.
pub fn key(f: &Fish, index: usize) -> Option<u64> {
    match (f.species, f.school) {
        (Species::Clown | Species::Angler, _) => None,
        (_, 0) => Some(1_000_000 + index as u64),
        (_, id) => Some(u64::from(id)),
    }
}

/// The epoch `step` falls in for `key`: epochs last `EPOCH_MIN..=EPOCH_MIN + EPOCH_SPAN` steps, each key at its own offset.
pub fn epoch_of(seed: u64, key: u64, step: u64) -> u64 {
    let h = mix(mix(seed, LANE), key);
    let len = EPOCH_MIN + h % (EPOCH_SPAN + 1);
    (step + (h >> 20) % len) / len
}

/// The preferred y of `epoch` for `key`: a random shown, non-solid water point of `home`, screens
/// weighted by their water in it (None: no preference).
pub fn preferred_y(w: &Water, t: &Terrain, home: &RectMm, seed: u64, key: u64, epoch: u64) -> Option<f64> {
    let mut rng = Rng::new(mix(mix(mix(seed, LANE), key), epoch));
    let parts: Vec<(RectMm, f64)> = w
        .views()
        .iter()
        .filter_map(|v| {
            let (x, y) = (v.x.max(home.x), v.y.max(home.y));
            let (r, b) = (v.right().min(home.right()), v.bottom().min(home.bottom()));
            (r > x && b > y).then(|| (RectMm { x, y, w: r - x, h: b - y }, (r - x) * (b - y)))
        })
        .collect();
    let total: f64 = parts.iter().map(|p| p.1).sum();
    if !(total > 0.0) {
        return None;
    }
    for _ in 0..TRIES {
        let mut left = rng.f64() * total;
        let r = parts.iter().find(|p| {
            left -= p.1;
            left < 0.0
        });
        let r = r.unwrap_or(&parts[parts.len() - 1]).0;
        let x = rng.range(r.x, r.right());
        let (lo, hi) = (r.y.max(t.surface) + TOP_GAP, (r.bottom() - TOP_GAP).min(t.ground(x) - FLOOR_GAP));
        if hi <= lo {
            continue;
        }
        let y = rng.range(lo, hi);
        if !t.solid(x, y) {
            return Some(y);
        }
    }
    None
}

/// Vertical pull of a fish toward `pref`, in mm/s^2. It only works inside the screen the fish is
/// in now: a wish for water that screen does not show (above a short laptop, or across a hidden
/// band) pulls nothing, since aiming at the band's edge would make fish loiter there. Never closer
/// than `FLOOR_GAP` to the ground, so a fish that wants the trench cruises low over the sand.
pub fn pull(w: &Water, t: &Terrain, p: V2, pref: f64) -> f64 {
    let Some(v) = w.views().iter().find(|v| p.x >= v.x && p.x < v.right() && p.y >= v.y && p.y < v.bottom()) else { return 0.0 };
    if pref < v.y + TOP_GAP || pref > v.bottom() - TOP_GAP {
        return 0.0;
    }
    let d = pref.min(t.ground(p.x) - FLOOR_GAP) - p.y;
    (d.signum() * (d.abs() - DEAD).max(0.0) * GAIN).clamp(-MAX, MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::world::World;

    fn setup(name: &str) -> (World, Terrain, Water) {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        let t = Terrain::new(&world, 1);
        let w = Water::new(&world, &t);
        (world, t, w)
    }

    #[test]
    fn epochs_last_two_to_four_minutes_and_differ_between_fish() {
        let mut starts = Vec::new();
        for key in 0..40u64 {
            let mut changes = Vec::new();
            for step in 1..=60_000u64 {
                if epoch_of(7, key, step) != epoch_of(7, key, step - 1) {
                    changes.push(step);
                }
            }
            for pair in changes.windows(2) {
                assert!((EPOCH_MIN..=EPOCH_MIN + EPOCH_SPAN).contains(&(pair[1] - pair[0])), "key {key}: epoch of {} steps", pair[1] - pair[0]);
            }
            starts.push(changes[0]);
        }
        starts.sort();
        starts.dedup();
        assert!(starts.len() > 30, "fish change depth together");
    }

    #[test]
    fn preferred_depth_is_shown_dry_and_the_same_every_time() {
        let (world, t, w) = setup("wide-right");
        let home = RectMm { x: t.x_min, y: t.surface, w: t.x_max - t.x_min, h: 500.0 };
        let mut ys = Vec::new();
        for epoch in 0..200 {
            let a = preferred_y(&w, &t, &home, 3, 1, epoch);
            assert_eq!(a, preferred_y(&w, &t, &home, 3, 1, epoch));
            let y = a.expect("wide-right has water");
            assert!(y > world.surface && y < 400.0, "{y}");
            ys.push(y);
        }
        let (lo, hi) = (ys.iter().cloned().fold(f64::INFINITY, f64::min), ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
        assert!(hi - lo > 150.0, "depths only span {lo:.0}..{hi:.0}");
        // A home with no shown water has no preference.
        let none = RectMm { x: 900.0, y: -8.0, w: 100.0, h: 90.0 };
        assert_eq!(preferred_y(&w, &t, &none, 3, 1, 0), None);
    }

    #[test]
    fn the_pull_is_weak_stays_off_the_sand_and_inside_the_screen_it_is_on() {
        let (_, t, w) = setup("wide-right");
        let g = t.ground(300.0);
        // Over the wide screen: wants the floor, is held 32 mm above the sand; wants the top, rises.
        assert!(pull(&w, &t, V2::new(300.0, g - 33.0), g - 31.0).abs() < 1e-9);
        assert!(pull(&w, &t, V2::new(300.0, g - 100.0), g - 31.0) > 0.0);
        assert!(pull(&w, &t, V2::new(300.0, 100.0), 40.0) < 0.0);
        assert!(pull(&w, &t, V2::new(300.0, 100.0), 300.0).abs() <= MAX);
        // Over the laptop (shown only from y=118), a wish for the surface is no pull, not a pull
        // to the edge of the hidden band; a wish inside the laptop's water is.
        assert_eq!(pull(&w, &t, V2::new(1000.0, 200.0), 20.0), 0.0);
        assert!(pull(&w, &t, V2::new(1000.0, 200.0), 150.0) < 0.0);
        // A fish no screen shows is steered by `seek`, not by this.
        assert_eq!(pull(&w, &t, V2::new(1000.0, 60.0), 150.0), 0.0);
    }
}
