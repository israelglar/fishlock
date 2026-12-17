//! What the fish's rules look up about the water, built once per scene: the rects some screen
//! shows, and a per-mm table that lets a fish in open water skip every ground and wall test.

use crate::geom::{RectMm, V2};
use crate::terrain::{Terrain, WALL_MAX};
use crate::world::World;

/// The tables look this far to each side of a column: `NEAR` is what one move can touch (the
/// 2 mm margin), `FAR` the farthest any look-ahead reaches (1.5 body lengths of the longest fish,
/// 52 mm, is 79), mm.
const NEAR: usize = 3;
const FAR: usize = 90;
/// Steering aims this far inside the visible water (at most a quarter of it), so a fish that
/// just arrived does not drift straight back out over the edge, mm.
const INSET: f64 = 30.0;
/// A hidden fish heads for water at least this far above the ground, mm.
const FLOOR_GAP: f64 = 20.0;
/// A fish climbs or dives at most this much per unit of horizontal speed (the sim's vy cap).
pub const SLOPE: f64 = 0.45;

#[derive(Debug)]
pub struct Water {
    /// Visible rects of every screen that shows its own picture (mirrors excluded).
    views: Vec<RectMm>,
    x0: f64,
    /// The smallest rect holding every view: the water the screens show, bezels left out.
    bounds: RectMm,
    /// Per column: the highest solid y (smallest) within `NEAR` / `FAR` columns either side.
    near: Vec<f64>,
    far: Vec<f64>,
}

/// Smallest values within `r` columns either side. A point sits anywhere in its column, so the
/// right side reaches one column farther.
fn window_min(raw: &[f64], r: usize) -> Vec<f64> {
    let n = raw.len();
    (0..n).map(|i| raw[i.saturating_sub(r)..(i + r + 2).min(n)].iter().cloned().fold(f64::INFINITY, f64::min)).collect()
}

impl Water {
    pub fn new(world: &World, t: &Terrain) -> Water {
        let views: Vec<RectMm> = world.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect();
        let n = if t.x_max > t.x_min && (t.x_max - t.x_min) < 1e5 { (t.x_max - t.x_min).ceil() as usize + 1 } else { 0 };
        let mut raw: Vec<f64> = (0..n).map(|i| t.ground(t.x_min + i as f64)).collect();
        // Where a cliff's wall stands, its top is the highest solid point of the column: found by
        // walking down from the cliff's top, a mm at a time, with a mm to spare.
        for c in t.cliffs() {
            for (i, r) in raw.iter_mut().enumerate() {
                let x = t.x_min + i as f64;
                let d = (x - c.x) * c.low_side;
                if d < -1.0 || d > WALL_MAX + 1.0 {
                    continue;
                }
                let mut y = c.top_y;
                while y < *r && t.wall(x, y).is_none() {
                    y += 1.0;
                }
                *r = r.min(y - 1.0);
            }
        }
        let bounds = views.iter().copied().reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            RectMm { x, y, w: a.right().max(b.right()) - x, h: a.bottom().max(b.bottom()) - y }
        });
        Water { views, bounds: bounds.unwrap_or(RectMm { x: t.x_min, y: t.surface, w: 0.0, h: 0.0 }), x0: t.x_min, near: window_min(&raw, NEAR), far: window_min(&raw, FAR) }
    }

    pub fn bounds(&self) -> RectMm {
        self.bounds
    }

    pub fn views(&self) -> &[RectMm] {
        &self.views
    }

    /// Some screen shows this point (half-open rects).
    pub fn shown(&self, p: V2) -> bool {
        self.views.iter().any(|v| p.x >= v.x && p.x < v.right() && p.y >= v.y && p.y < v.bottom())
    }

    fn above(&self, table: &[f64], p: V2, clearance: f64) -> bool {
        let i = ((p.x - self.x0).max(0.0) as usize).min(table.len().saturating_sub(1));
        table.get(i).is_some_and(|&top| p.y + clearance < top)
    }

    /// True when nothing solid is within `clearance` mm below `p` or 3 mm to either side: a move
    /// there needs no ground or wall test. False only means "look closer".
    pub fn open_near(&self, p: V2, clearance: f64) -> bool {
        self.above(&self.near, p, clearance)
    }

    /// The same for 90 mm to either side, the reach of the look-ahead in `steer`.
    pub fn open_far(&self, p: V2, clearance: f64) -> bool {
        self.above(&self.far, p, clearance)
    }

    /// The nearest water some screen shows inside `home`, for a fish that has been out of sight too
    /// long. "Nearest" counts a climb as 1/`SLOPE` times a swim, since a fish dives slowly.
    pub fn nearest_view(&self, t: &Terrain, home: &RectMm, p: V2) -> Option<V2> {
        let mut best: Option<(V2, f64)> = None;
        for v in &self.views {
            let (x0, y0) = (v.x.max(home.x), v.y.max(home.y));
            let (x1, y1) = (v.right().min(home.right()), v.bottom().min(home.bottom()));
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let (ix, iy) = (INSET.min((x1 - x0) / 4.0), INSET.min((y1 - y0) / 4.0));
            let x = p.x.clamp(x0 + ix, x1 - ix);
            let lo = y0 + iy;
            let hi = (y1 - iy).min(t.ground(x) - FLOOR_GAP);
            // Water too shallow for the insets and the gap over the sand (a tank 35-72 mm tall):
            // the middle of what is shown, since any target beats leaving the fish hidden.
            let y = if hi >= lo { p.y.clamp(lo, hi) } else { (y0 + y1.min(t.ground(x)).max(y0)) / 2.0 };
            let q = V2::new(x, y);
            let cost = (q.x - p.x).abs().max((q.y - p.y).abs() / SLOPE);
            if best.is_none_or(|b| cost < b.1) {
                best = Some((q, cost));
            }
        }
        best.map(|b| b.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    /// "Open" may be pessimistic but must never be wrong: nothing solid in the area it vouches for.
    #[test]
    fn open_never_vouches_for_solid_ground_or_wall() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let world = World::build(&m, &c);
        let mut vouched = 0;
        for seed in 0..4 {
            let t = Terrain::new(&world, seed);
            let w = Water::new(&world, &t);
            let mut x = t.x_min + 0.37;
            while x < t.x_max {
                let mut y = t.surface;
                while y < 700.0 {
                    let p = V2::new(x, y);
                    if w.open_near(p, 2.0) {
                        vouched += 1;
                        for dx in [-3.0, 0.0, 3.0] {
                            assert!(!t.solid(x + dx, y) && !t.solid(x + dx, y + 2.0), "seed {seed}: near-open but solid at {x:.1} {y:.1}");
                        }
                    }
                    if w.open_far(p, 34.0) {
                        for dx in (-90..=90).step_by(10) {
                            for dy in [0.0, 10.0, 20.0, 34.0] {
                                assert!(!t.solid(x + f64::from(dx), y + dy), "seed {seed}: far-open but solid {dx} {dy} from {x:.1} {y:.1}");
                            }
                        }
                    }
                    y += 9.0;
                }
                x += 3.1;
            }
        }
        assert!(vouched > 10_000, "only {vouched} points were open");
    }

    #[test]
    fn nearest_view_is_inside_both_the_screen_and_the_home() {
        let (m, c) = fixtures::by_name("wide-right").unwrap();
        let world = World::build(&m, &c);
        let t = Terrain::new(&world, 1);
        let w = Water::new(&world, &t);
        let home = RectMm { x: t.x_min, y: t.surface, w: t.x_max - t.x_min, h: 500.0 };
        // Above the laptop (right), where only the wide screen is near.
        let q = w.nearest_view(&t, &home, V2::new(1000.0, 20.0)).expect("a target");
        assert!(w.shown(q) && t.ground(q.x) - q.y >= FLOOR_GAP, "{q:?}");
        // A home that holds no visible water has no target.
        let nowhere = RectMm { x: 900.0, y: -8.0, w: 200.0, h: 100.0 };
        assert!(w.nearest_view(&t, &nowhere, V2::new(1000.0, 20.0)).is_none());
    }
}
