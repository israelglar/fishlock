//! Shaped ground line of the tank: dunes, slopes, rock cliffs and floor zones.
//!
//! `Terrain::new` turns the flat `World::floor` into a ground line stored at 1 mm steps.
//! It is the single solid boundary for sim, scene placement and renderer. Dunes only
//! raise the ground (3..20 mm) and only in shown columns, so the ground is always
//! visible and never below the raw floor. Hidden columns (bezels, gaps) borrow the
//! ground of their shown neighbours, so there are no bezel troughs. Small steps between
//! floors become 35 degree slopes; larger ones become rock cliffs with an uneven wall.
//! Shapes come from the rich-tank mockup (`dune`, `lip`, `gtop`, `wl`, `wr`), converted
//! from its 1.5 mm art pixels to mm.
use crate::geom::RectMm;
use crate::noise::{f1, n1, n2};
use crate::rng::mix;
use crate::world::{World, GROUND_MM};

/// Millimetres per art pixel in the mockup.
const PX: f64 = 1.5;
/// Largest floor step that is still a slope, mm.
const SLOPE_MAX_STEP: f64 = 60.0;
/// A floor must be deeper than this below the surface to count as deep, mm.
const DEEP_DEPTH: f64 = 400.0;
/// ... and at least this much lower than an adjacent zone's floor, mm.
const DEEP_DROP: f64 = 150.0;
/// Reach of the rocky lip around a cliff (mockup 30 px), mm.
const LIP_REACH: f64 = 30.0 * PX;
/// Dune height limits, mm.
const DUNE_MIN: f64 = 3.0;
const DUNE_MAX: f64 = 20.0;
/// Wall thickness limits, mm.
const WALL_MIN: f64 = 6.0;
const WALL_MAX: f64 = 45.0;
/// Width of the eased shoulder on each side of a flattened footprint, mm.
const FLAT_SHOULDER: f64 = 24.0;
/// Wider than this is treated as a broken world, not a tank, mm.
const MAX_SPAN: f64 = 50_000.0;
/// Coordinates beyond this are garbage.
const MAX_COORD: f64 = 1e6;
/// Wall lookup tables never have more than this many cells.
const MAX_WALL_CELLS: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub x0: f64,
    pub x1: f64,
    /// Mean raw floor of the zone's shown columns.
    pub floor_y: f64,
    /// `floor_y` below the surface.
    pub depth: f64,
    pub deep: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cliff {
    pub x: f64,
    /// Ground on the high side at the cliff.
    pub top_y: f64,
    /// Ground on the low side at the cliff.
    pub bottom_y: f64,
    /// -1 when the low side is to the left, 1 when to the right.
    pub low_side: f64,
}

/// Thickness of one wall as a function of y, sampled from `y0` every `step` mm.
#[derive(Clone, Debug, PartialEq)]
struct Wall {
    y0: f64,
    step: f64,
    thick: Vec<f64>,
}

impl Wall {
    fn at(&self, y: f64) -> f64 {
        let n = self.thick.len();
        if n == 0 || !(y >= self.y0) {
            return 0.0;
        }
        let f = (y - self.y0) / self.step;
        let i = (f.floor() as usize).min(n - 1);
        let j = (i + 1).min(n - 1);
        let t = (f - i as f64).clamp(0.0, 1.0);
        self.thick[i] + (self.thick[j] - self.thick[i]) * t
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    pub surface: f64,
    pub x_min: f64,
    pub x_max: f64,
    pub depth_span: f64,
    /// (outer, visible) of every non-mirror screen, for `shown`.
    screens: Vec<(RectMm, RectMm)>,
    /// Ground y at x_min + i.
    lut: Vec<f64>,
    zones: Vec<Zone>,
    cliffs: Vec<Cliff>,
    walls: Vec<Wall>,
    /// Seed-derived shift of every noise input, mm.
    xo: f64,
    yo: f64,
    lane: i32,
}

fn finite_rect(r: &RectMm) -> bool {
    [r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite() && v.abs() < MAX_COORD) && r.w >= 0.0 && r.h >= 0.0
}

/// A run of shown samples with the same raw floor: indices into the sample arrays.
struct Run {
    first: usize,
    last: usize,
    floor: f64,
}

impl Terrain {
    pub fn new(world: &World, seed: u64) -> Terrain {
        let screens: Vec<(RectMm, RectMm)> = world
            .screens
            .iter()
            .filter(|s| !s.mirror && finite_rect(&s.outer) && finite_rect(&s.visible))
            .map(|s| (s.outer, s.visible))
            .collect();
        let width = world.x_max - world.x_min;
        let valid = !screens.is_empty()
            && world.surface.is_finite()
            && world.x_min.is_finite()
            && world.x_max.is_finite()
            && width > 0.0
            && width <= MAX_SPAN;
        let mut t = Terrain {
            surface: if world.surface.is_finite() { world.surface } else { 0.0 },
            x_min: 0.0,
            x_max: 0.0,
            depth_span: 420.0,
            screens: Vec::new(),
            lut: Vec::new(),
            zones: Vec::new(),
            cliffs: Vec::new(),
            walls: Vec::new(),
            xo: (mix(seed, 0x7E44_A101) % 10_000) as f64,
            yo: (mix(seed, 0x7E44_A102) % 10_000) as f64,
            lane: (mix(seed, 0x7E44_A103) % 64) as i32,
        };
        if !valid {
            return t;
        }
        t.x_min = world.x_min;
        t.x_max = world.x_max;
        t.depth_span = (screens.iter().map(|s| s.1.bottom()).fold(f64::NEG_INFINITY, f64::max) - t.surface).max(420.0);
        t.screens = screens;
        t.build(world);
        t
    }

    /// Screen with the lowest outer bottom spanning x (same tie rule as `World::defining`).
    fn defining(&self, x: f64) -> Option<usize> {
        let mut best: Option<usize> = None;
        for (i, s) in self.screens.iter().enumerate() {
            if !s.0.contains_x(x) {
                continue;
            }
            match best {
                Some(b)
                    if self.screens[b].0.bottom() > s.0.bottom()
                        || (self.screens[b].0.bottom() == s.0.bottom()
                            && (self.screens[b].1.contains_x(x) || !s.1.contains_x(x))) => {}
                _ => best = Some(i),
            }
        }
        best
    }

    fn sample_x(&self, i: usize) -> f64 {
        self.x_min + i as f64
    }

    /// Defining screen index and raw floor, when that same screen shows the column.
    fn raw_floor(&self, x: f64) -> Option<(usize, f64)> {
        let x = x.min(self.x_max - 1e-6);
        let i = self.defining(x)?;
        let (outer, visible) = self.screens[i];
        if !visible.contains_x(x) {
            return None;
        }
        let bezel_bottom = outer.bottom() - visible.bottom();
        Some((i, outer.bottom() - (bezel_bottom + GROUND_MM)))
    }

    /// Mockup `dune` / deep `gtop`, in mm, clamped to 3..20.
    fn dune(&self, x: f64, deep: bool) -> f64 {
        let xp = (x + self.xo) / PX;
        let px = if deep {
            2.0 + f1(xp / 30.0, 5 + self.lane) * 9.0
        } else {
            2.0 + f1(xp / 46.0, 3 + self.lane) * 13.0 + (xp / 31.0).sin() * 1.5
        };
        (px * PX).clamp(DUNE_MIN, DUNE_MAX)
    }

    /// Mockup `lip`: 1 on a cliff, 0 at 45 mm from it.
    fn lip(&self, x: f64) -> f64 {
        let d = self.cliffs.iter().map(|c| (x - c.x).abs()).fold(f64::INFINITY, f64::min);
        (1.0 - d / LIP_REACH).max(0.0)
    }

    fn build(&mut self, world: &World) {
        let n = (self.x_max - self.x_min).ceil() as usize; // 1..=MAX_SPAN
        let count = n + 1;
        let mut raw = vec![f64::NAN; count];
        let mut scr = vec![usize::MAX; count];
        for i in 0..count {
            if let Some((s, f)) = self.raw_floor(self.sample_x(i)) {
                raw[i] = f;
                scr[i] = s;
            }
        }
        let shown = |i: usize| raw[i].is_finite();

        // Runs of shown samples with one raw floor.
        let mut runs: Vec<Run> = Vec::new();
        for i in (0..count).filter(|&i| shown(i)) {
            match runs.last_mut() {
                Some(r) if (r.floor - raw[i]).abs() < 1e-6 => r.last = i,
                _ => runs.push(Run { first: i, last: i, floor: raw[i] }),
            }
        }

        // Neighbouring runs: slope or cliff.
        struct Slope {
            edge: usize,
            dir: isize,
        }
        let mut slopes: Vec<Slope> = Vec::new();
        for p in runs.windows(2) {
            let (a, b) = (&p[0], &p[1]);
            let step = (a.floor - b.floor).abs();
            let a_high = a.floor < b.floor;
            if step <= SLOPE_MAX_STEP {
                // The ramp starts at the high run's edge facing the low run.
                if a_high {
                    slopes.push(Slope { edge: a.last, dir: 1 });
                } else {
                    slopes.push(Slope { edge: b.first, dir: -1 });
                }
                continue;
            }
            let (c_x, low_side) = if a_high {
                (self.screens[scr[b.first]].0.x, 1.0)
            } else {
                (self.screens[scr[a.last]].0.right(), -1.0)
            };
            let lo = self.sample_x(a.last) + 1e-3;
            let hi = self.sample_x(b.first);
            self.cliffs.push(Cliff { x: c_x.clamp(lo, hi), top_y: 0.0, bottom_y: 0.0, low_side });
        }
        let zone_of = |cliffs: &[Cliff], x: f64| cliffs.partition_point(|c| c.x <= x);

        // Zones.
        let nz = self.cliffs.len() + 1;
        let mut sum = vec![0.0; nz];
        let mut cnt = vec![0usize; nz];
        for i in (0..count).filter(|&i| shown(i)) {
            let z = zone_of(&self.cliffs, self.sample_x(i));
            sum[z] += raw[i];
            cnt[z] += 1;
        }
        let mid = 0.5 * (self.x_min + self.x_max);
        let fallback = if world.floor(mid).is_finite() { world.floor(mid) } else { self.surface };
        let floors: Vec<f64> = (0..nz).map(|z| if cnt[z] > 0 { sum[z] / cnt[z] as f64 } else { fallback }).collect();
        for z in 0..nz {
            let x0 = if z == 0 { self.x_min } else { self.cliffs[z - 1].x };
            let x1 = if z == nz - 1 { self.x_max } else { self.cliffs[z].x };
            let depth = floors[z] - self.surface;
            let drop = |o: usize| floors[z] - floors[o] >= DEEP_DROP;
            let deep = depth > DEEP_DEPTH && ((z > 0 && drop(z - 1)) || (z + 1 < nz && drop(z + 1)));
            self.zones.push(Zone { x0, x1, floor_y: floors[z], depth, deep });
        }

        // Ground of shown columns: raw floor, dune, lip.
        let mut g = vec![f64::NAN; count];
        for i in (0..count).filter(|&i| shown(i)) {
            let x = self.sample_x(i);
            let z = zone_of(&self.cliffs, x);
            let mut rise = self.dune(x, self.zones[z].deep);
            // Uneven rocky rise on the high side of a cliff.
            let near_high = self
                .cliffs
                .iter()
                .filter(|c| (x - c.x) * c.low_side < 0.0)
                .map(|c| (x - c.x).abs())
                .fold(f64::INFINITY, f64::min);
            let lip = (1.0 - near_high / LIP_REACH).max(0.0);
            if lip > 0.0 {
                let r = lip * PX * (3.0 + 7.0 * n1((x + self.xo) / (5.0 * PX), 8 + self.lane));
                rise = (rise + r).min(DUNE_MAX);
            }
            g[i] = raw[i] - rise;
        }
        // Slopes: the high ground wins wherever a ramp from it is higher than the low floor's own.
        let g0 = g.clone();
        let tan35 = 35f64.to_radians().tan();
        for s in &slopes {
            let edge_ground = g0[s.edge];
            let ez = zone_of(&self.cliffs, self.sample_x(s.edge));
            let mut i = s.edge as isize + s.dir;
            while i >= 0 && (i as usize) < count {
                let u = i as usize;
                if zone_of(&self.cliffs, self.sample_x(u)) != ez {
                    break;
                }
                let line = edge_ground + tan35 * (u as isize - s.edge as isize).unsigned_abs() as f64;
                if shown(u) && line < g[u] {
                    g[u] = line;
                }
                i += s.dir;
            }
        }

        // Hidden columns: interpolate between the nearest shown ground on each side.
        let mut prev: Vec<Option<usize>> = vec![None; count];
        let mut last = None;
        for i in 0..count {
            if shown(i) {
                last = Some(i);
            }
            prev[i] = last;
        }
        let mut next: Vec<Option<usize>> = vec![None; count];
        last = None;
        for i in (0..count).rev() {
            if shown(i) {
                last = Some(i);
            }
            next[i] = last;
        }
        let mut lut = g.clone();
        for i in (0..count).filter(|&i| !shown(i)) {
            let x = self.sample_x(i);
            lut[i] = match (prev[i], next[i]) {
                (Some(l), Some(r)) => {
                    let (xl, xr) = (self.sample_x(l), self.sample_x(r));
                    match self.cliffs.iter().find(|c| c.x > xl && c.x <= xr) {
                        Some(c) => g[if x < c.x { l } else { r }],
                        None => g[l] + (g[r] - g[l]) * (x - xl) / (xr - xl),
                    }
                }
                (Some(l), None) => g[l],
                (None, Some(r)) => g[r],
                (None, None) => fallback - DUNE_MIN,
            };
        }
        for v in &mut lut {
            *v = v.max(self.surface);
        }
        self.lut = lut;

        // Cliff heights and walls.
        for k in 0..self.cliffs.len() {
            let (cx, side) = (self.cliffs[k].x, self.cliffs[k].low_side);
            self.cliffs[k].top_y = self.ground(cx - side * 1e-6);
            self.cliffs[k].bottom_y = self.ground(cx + side * 1e-6);
            let low_zone = if side > 0.0 { k + 1 } else { k };
            let zone_w = self.zones[low_zone].x1 - self.zones[low_zone].x0;
            let wall = self.make_wall(&self.cliffs[k], zone_w);
            self.walls.push(wall);
        }
    }

    /// Mockup `wl` (low side to the right) / `wr` (low side to the left): uneven, wider at the base.
    fn make_wall(&self, c: &Cliff, zone_w: f64) -> Wall {
        let span = c.bottom_y - c.top_y;
        if !(span > 1e-6) {
            return Wall { y0: c.top_y, step: 1.0, thick: Vec::new() };
        }
        let cells = (span.ceil() as usize).clamp(1, MAX_WALL_CELLS);
        let step = span / cells as f64;
        let cap = (zone_w * 0.25).max(0.0);
        let thick = (0..=cells)
            .map(|j| {
                let y = c.top_y + step * j as f64;
                let yp = (y + self.yo) / PX;
                let flare = ((y - (c.bottom_y - 130.0)) / 130.0).clamp(0.0, 1.0).powi(3);
                let px = if c.low_side > 0.0 {
                    4.0 + f1(yp / 17.0, 11 + self.lane) * 20.0 + flare * 26.0
                } else {
                    4.0 + f1(yp / 15.0, 13 + self.lane) * 20.0 + flare * 22.0
                };
                (px * PX).clamp(WALL_MIN, WALL_MAX).min(cap)
            })
            .collect();
        Wall { y0: c.top_y, step, thick }
    }

    fn clamp_x(&self, x: f64) -> f64 {
        if !x.is_finite() {
            return self.x_min;
        }
        x.clamp(self.x_min, self.x_max)
    }

    /// y of the ground line; the LUT is linear between 1 mm samples but never blends across a cliff.
    pub fn ground(&self, x: f64) -> f64 {
        if self.lut.len() < 2 {
            return self.surface;
        }
        let x = self.clamp_x(x);
        let f = x - self.x_min;
        let i = (f.floor() as usize).min(self.lut.len() - 2);
        let (xl, xr) = (self.sample_x(i), self.sample_x(i + 1));
        if let Some(c) = self.cliffs.iter().find(|c| c.x > xl && c.x <= xr) {
            return self.lut[if x < c.x { i } else { i + 1 }];
        }
        let t = (x - xl).clamp(0.0, 1.0);
        self.lut[i] + (self.lut[i + 1] - self.lut[i]) * t
    }

    /// How deep inside a cliff wall the point is, mm from the open-water face; None outside walls and
    /// at or below the ground line (that is sand, not rock). The wall foot reaches down to the ground.
    pub fn wall(&self, x: f64, y: f64) -> Option<f64> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        for (c, w) in self.cliffs.iter().zip(&self.walls) {
            if y < c.top_y {
                continue;
            }
            let d = (x - c.x) * c.low_side;
            let t = w.at(y);
            // Below the cliff line the foot keeps its last thickness down to the sand, never into it.
            if d >= 0.0 && d < t && y < self.ground(c.x + c.low_side * d.max(1e-6)) {
                return Some(t - d);
            }
        }
        None
    }

    pub fn solid(&self, x: f64, y: f64) -> bool {
        y >= self.ground(x) || self.wall(x, y).is_some()
    }

    /// The screen that defines the floor here also shows this column.
    pub fn shown(&self, x: f64) -> bool {
        if self.screens.is_empty() || !x.is_finite() {
            return false;
        }
        let x = self.clamp_x(x).min(self.x_max - 1e-9);
        self.defining(x).is_some_and(|i| self.screens[i].1.contains_x(x))
    }

    /// Ground pixel is rock instead of sand: mockup `lip` + `n2` + depth below ground. Never in a deep zone.
    pub fn rocky(&self, x: f64, y: f64) -> bool {
        if !x.is_finite() || !y.is_finite() || self.zone_at(x).is_none_or(|z| z.deep) {
            return false;
        }
        let lip = self.lip(x);
        let d = (y - self.ground(x)).max(0.0) / PX;
        let n = n2((x + self.xo) / (5.0 * PX), (y + self.yo) / (4.0 * PX), 17 + self.lane);
        lip > 0.34 + 0.34 * (n - 0.5) - d * 0.012
    }

    /// (highest, lowest) ground y over [x0, x1], i.e. (min y, max y). None on a broken terrain.
    pub fn ground_range(&self, x0: f64, x1: f64) -> Option<(f64, f64)> {
        if self.lut.len() < 2 || !x0.is_finite() || !x1.is_finite() || x1 < x0 {
            return None;
        }
        let (mut lo, mut hi) = (self.ground(x0), self.ground(x0));
        let (first, last) = (x0.ceil(), x1.floor());
        let mut x = first;
        while x <= last {
            let g = self.ground(x);
            lo = lo.min(g);
            hi = hi.max(g);
            x += 1.0;
        }
        for g in [self.ground(x1)] {
            lo = lo.min(g);
            hi = hi.max(g);
        }
        Some((lo, hi))
    }

    /// Levels the ground to `level` under [x0, x1] so a set piece stands flat. One extra mm on
    /// each side makes the interpolation exact at the footprint edges; beyond it a smoothstep
    /// shoulder eases back to the old ground, so there is no visible step. Samples inside
    /// `keep` (footprints already flattened) are left alone. Pick `level` inside the old range
    /// of the footprint so the dune limits still hold.
    pub fn flatten(&mut self, x0: f64, x1: f64, level: f64, keep: &[(f64, f64)]) {
        if self.lut.len() < 2 || !x0.is_finite() || !x1.is_finite() || !level.is_finite() || x1 < x0 {
            return;
        }
        let (core0, core1) = (x0 - 1.0, x1 + 1.0);
        let lo = ((core0 - FLAT_SHOULDER - self.x_min).floor().max(0.0)) as usize;
        let hi = (((core1 + FLAT_SHOULDER - self.x_min).ceil().max(0.0)) as usize).min(self.lut.len() - 1);
        for i in lo..=hi {
            let x = self.sample_x(i);
            if keep.iter().any(|&(a, b)| x >= a - 1.0 && x <= b + 1.0) {
                continue;
            }
            let d = if x < core0 { core0 - x } else if x > core1 { x - core1 } else { 0.0 };
            if d >= FLAT_SHOULDER {
                continue;
            }
            let t = d / FLAT_SHOULDER;
            let k = t * t * (3.0 - 2.0 * t);
            self.lut[i] = level + (self.lut[i] - level) * k;
        }
    }

    pub fn zone_at(&self, x: f64) -> Option<&Zone> {
        if self.zones.is_empty() {
            return None;
        }
        let x = self.clamp_x(x);
        let i = self.cliffs.partition_point(|c| c.x <= x);
        self.zones.get(i)
    }

    pub fn zones(&self) -> &[Zone] {
        &self.zones
    }

    pub fn cliffs(&self) -> &[Cliff] {
        &self.cliffs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::geom::RectPx;
    use crate::layout::Source;

    fn fixture_world(name: &str) -> World {
        let (ms, cfg) = fixtures::by_name(name).unwrap();
        World::build(&ms, &cfg)
    }

    /// Screens side by side, tops at 0, outer == visible, so floor = bottom - 25.
    fn strips(parts: &[(f64, f64, f64)]) -> World {
        let screens: Vec<crate::world::Screen> = parts
            .iter()
            .map(|&(x, w, bottom)| {
                let r = RectMm { x, y: 0.0, w, h: bottom };
                crate::world::Screen { px: RectPx::new(0, 0, 10, 10), visible: r, outer: r, mirror: false }
            })
            .collect();
        let x_min = screens.iter().map(|s| s.outer.x).fold(f64::INFINITY, f64::min);
        let x_max = screens.iter().map(|s| s.outer.right()).fold(f64::NEG_INFINITY, f64::max);
        World { screens, surface: 0.0, x_min, x_max, source: Source::Auto }
    }

    const FLAT: [&str; 5] = ["row3", "wide-right", "wide-left", "wide-only", "mobile"];

    #[test]
    fn ground_stays_between_floor_and_dune_cap_in_shown_columns() {
        for name in ALL_NAMES {
            let w = fixture_world(name);
            let allow = if *name == "tiny" { 60.0 } else { 0.0 };
            for seed in 0..20u64 {
                let t = Terrain::new(&w, seed);
                let mut x = w.x_min + 0.5;
                while x < w.x_max - 1.0 {
                    if t.shown(x) && t.shown(x - 1.0) && t.shown(x + 1.0) {
                        let f = w.floor(x);
                        let g = t.ground(x);
                        assert!(g <= f - 3.0 + 1e-9, "{name} s{seed} x{x}: ground {g} floor {f}");
                        assert!(g >= f - 20.0 - allow - 1e-9, "{name} s{seed} x{x}: ground {g} floor {f}");
                    }
                    x += 0.37;
                }
            }
        }
    }

    const ALL_NAMES: &[&str] = &["docked", "mobile", "tiny", "wide-right", "wide-left", "row3", "wide-only"];

    #[test]
    fn docked_has_three_zones_two_cliffs_and_one_deep_zone() {
        for seed in 0..20u64 {
            let t = Terrain::new(&fixture_world("docked"), seed);
            assert_eq!(t.zones().len(), 3);
            assert_eq!(t.cliffs().len(), 2);
            let deep: Vec<bool> = t.zones().iter().map(|z| z.deep).collect();
            assert_eq!(deep, vec![false, true, false]);
            assert_eq!(t.cliffs()[0].low_side, 1.0);
            assert_eq!(t.cliffs()[1].low_side, -1.0);
            // Cliffs sit on the laptop's outer edges.
            assert_eq!(t.cliffs()[0].x, 734.0);
            assert_eq!(t.cliffs()[1].x, 1090.0);
            assert!(t.cliffs().iter().all(|c| c.top_y < c.bottom_y));
            let z = &t.zones()[1];
            assert!((z.x0 - 734.0).abs() < 1e-9 && (z.x1 - 1090.0).abs() < 1e-9);
            assert!((z.floor_y - 650.0).abs() < 1e-9 && (z.depth - 658.0).abs() < 1e-9);
            assert_eq!(t.zones()[0].x0, t.x_min);
            assert_eq!(t.zones()[2].x1, t.x_max);
        }
    }

    #[test]
    fn flat_fixtures_have_one_shallow_zone_and_no_trough() {
        for name in FLAT {
            let w = fixture_world(name);
            for seed in 0..20u64 {
                let t = Terrain::new(&w, seed);
                assert_eq!(t.zones().len(), 1, "{name}");
                assert!(!t.zones()[0].deep, "{name}");
                assert!(t.cliffs().is_empty(), "{name}");
                let mut x = t.x_min;
                while x + 1.0 <= t.x_max {
                    assert!((t.ground(x) - t.ground(x + 1.0)).abs() <= 3.0, "{name} s{seed} x{x}");
                    x += 0.5;
                }
            }
        }
    }

    #[test]
    fn depth_span_covers_the_deepest_screen() {
        let t = Terrain::new(&fixture_world("docked"), 1);
        assert!((t.depth_span - (675.0 + 8.0)).abs() < 1e-9, "{}", t.depth_span);
        let t = Terrain::new(&strips(&[(0.0, 100.0, 200.0)]), 1);
        assert_eq!(t.depth_span, 420.0);
    }

    #[test]
    fn small_step_is_a_slope_of_about_35_degrees() {
        // Floors 275 and 315: a 40 mm step.
        let w = strips(&[(0.0, 200.0, 300.0), (200.0, 200.0, 340.0)]);
        for seed in 0..20u64 {
            let t = Terrain::new(&w, seed);
            assert_eq!(t.zones().len(), 1);
            assert!(t.cliffs().is_empty());
            // The high run's last shown column is x = 199.
            let (a, b) = (t.ground(209.0), t.ground(224.0));
            let slope = (b - a) / 15.0;
            assert!((slope - 35f64.to_radians().tan()).abs() < 0.03, "seed {seed}: {slope}");
            // It meets the low floor's dunes by the time the 57 mm ramp has run out.
            assert!(t.ground(300.0) >= 315.0 - 20.0 && t.ground(300.0) <= 315.0 - 3.0);
            // and never leaves the high floor's own band at the top.
            assert!(t.ground(199.0) <= 275.0 - 3.0 && t.ground(199.0) >= 275.0 - 20.0);
        }
    }

    #[test]
    fn slope_runs_across_several_runs() {
        // 275 -> 295 -> 335: the first ramp from 275 is the higher ground over the middle run's start.
        let w = strips(&[(0.0, 100.0, 300.0), (100.0, 20.0, 320.0), (120.0, 200.0, 360.0)]);
        let t = Terrain::new(&w, 3);
        assert_eq!(t.zones().len(), 1);
        assert!(t.cliffs().is_empty());
        // 40 mm below the top of the first step at 35 deg is 57 mm away; 30 mm into the last run is still ramp.
        let g = t.ground(130.0);
        assert!(g < 335.0 - 3.0 - 1.0, "{g}");
    }

    #[test]
    fn big_step_is_a_cliff() {
        let w = strips(&[(0.0, 200.0, 300.0), (200.0, 200.0, 361.0)]);
        let t = Terrain::new(&w, 1);
        assert_eq!(t.cliffs().len(), 1);
        assert_eq!(t.zones().len(), 2);
        assert_eq!(t.cliffs()[0].low_side, 1.0);
        assert_eq!(t.cliffs()[0].x, 200.0);
        let w = strips(&[(0.0, 200.0, 361.0), (200.0, 200.0, 300.0)]);
        let t = Terrain::new(&w, 1);
        assert_eq!(t.cliffs()[0].low_side, -1.0);
        assert_eq!(t.cliffs()[0].x, 200.0);
    }

    #[test]
    fn step_of_exactly_60_is_still_a_slope() {
        let w = strips(&[(0.0, 200.0, 300.0), (200.0, 200.0, 360.0)]);
        assert!(Terrain::new(&w, 1).cliffs().is_empty());
    }

    #[test]
    fn solid_below_ground_and_in_walls_not_in_open_water() {
        let w = fixture_world("docked");
        for seed in 0..20u64 {
            let t = Terrain::new(&w, seed);
            let mid = 900.0;
            let g = t.ground(mid);
            assert!(t.solid(mid, g + 1.0));
            assert!(t.solid(mid, g));
            assert!(!t.solid(mid, g - 20.0));
            assert!(!t.solid(mid, w.surface + 10.0));
            // Inside each wall, halfway down.
            for c in t.cliffs() {
                let y = (c.top_y + c.bottom_y) * 0.5;
                let x = c.x + c.low_side * 3.0;
                assert!(t.solid(x, y), "seed {seed}: wall at {x},{y}");
                assert!(t.wall(x, y).is_some());
                // High side, same height: that is under the high ground, solid; just above it is water.
                let hx = c.x - c.low_side * 3.0;
                assert!(!t.solid(hx, t.ground(hx) - 10.0));
            }
        }
    }

    #[test]
    fn walls_are_6_to_45_mm_and_wider_at_the_base() {
        let w = fixture_world("docked");
        let (mut top_sum, mut base_sum, mut n) = (0.0, 0.0, 0.0);
        for seed in 0..20u64 {
            let t = Terrain::new(&w, seed);
            for c in t.cliffs() {
                let thick = |y: f64| {
                    // Thickness = how far the open-water face is from Cliff.x.
                    let mut d = 0.0;
                    while d < 100.0 && t.wall(c.x + c.low_side * d, y).is_some() {
                        d += 0.25;
                    }
                    d
                };
                let span = c.bottom_y - c.top_y;
                let mut y = c.top_y + 0.5;
                while y < c.bottom_y - 0.5 {
                    let th = thick(y);
                    assert!((5.9..=45.3).contains(&th), "seed {seed} y {y}: {th}");
                    y += 7.0;
                }
                top_sum += thick(c.top_y + span * 0.2);
                base_sum += thick(c.bottom_y - 4.0);
                n += 1.0;
            }
        }
        assert!(base_sum / n > top_sum / n + 5.0, "base {} top {}", base_sum / n, top_sum / n);
    }

    #[test]
    fn wall_feet_reach_the_sand_with_no_water_gap() {
        // Below the cliff line, under a wall's foot, everything down to the ground is solid.
        let stairs = strips(&[(0.0, 250.0, 150.0), (250.0, 250.0, 330.0), (500.0, 250.0, 520.0), (750.0, 250.0, 700.0)]);
        let worlds = [fixture_world("docked"), stairs, fixture_world("tiny")];
        let mut checked = 0;
        for (wi, w) in worlds.iter().enumerate() {
            for seed in 0..24u64 {
                let t = Terrain::new(w, seed);
                for c in t.cliffs() {
                    let foot = c.bottom_y + 0.5;
                    let base = {
                        let mut d = 0.0;
                        while d < 100.0 && t.wall(c.x + c.low_side * d, c.bottom_y - 0.5).is_some() {
                            d += 0.25;
                        }
                        d - 0.25
                    };
                    let mut d = 0.25;
                    while d < base - 0.3 {
                        let x = c.x + c.low_side * d;
                        let mut y = foot;
                        while y < t.ground(x) - 0.05 {
                            assert!(t.solid(x, y), "world {wi} seed {seed}: water at ({x:.2},{y:.2}) under the wall, ground {:.2}", t.ground(x));
                            y += 0.25;
                        }
                        checked += 1;
                        d += 0.5;
                    }
                }
            }
        }
        assert!(checked > 200, "{checked}");
    }

    #[test]
    fn wall_is_none_at_or_below_the_ground() {
        let w = fixture_world("docked");
        for seed in 0..10u64 {
            let t = Terrain::new(&w, seed);
            for c in t.cliffs() {
                for k in 1..60 {
                    let x = c.x + c.low_side * f64::from(k) * 0.5;
                    let g = t.ground(x);
                    assert!(t.wall(x, g).is_none() && t.wall(x, g + 5.0).is_none(), "seed {seed} x {x}");
                }
            }
        }
    }

    #[test]
    fn wall_depth_is_zero_at_the_face_and_grows_inward() {
        let t = Terrain::new(&fixture_world("docked"), 2);
        let c = &t.cliffs()[0];
        let y = c.bottom_y - 6.0;
        let d0 = t.wall(c.x + 1.0, y).unwrap();
        let d1 = t.wall(c.x + 4.0, y).unwrap();
        assert!(d0 > d1 && d1 > 0.0, "{d0} {d1}");
        assert!(t.wall(c.x + 60.0, y).is_none());
        assert!(t.wall(c.x - 1.0, y).is_none());
        assert!(t.wall(c.x + 2.0, c.top_y - 5.0).is_none());
    }

    #[test]
    fn wall_is_at_most_a_quarter_of_the_low_zone() {
        // Low run only 80 mm wide: walls at most 20 mm.
        let w = strips(&[(0.0, 300.0, 200.0), (300.0, 80.0, 400.0), (380.0, 300.0, 200.0)]);
        let t = Terrain::new(&w, 4);
        assert_eq!(t.cliffs().len(), 2);
        for c in t.cliffs() {
            let y = c.bottom_y - 2.0;
            assert!(t.wall(c.x + c.low_side * 19.0, y).is_some());
            assert!(t.wall(c.x + c.low_side * 20.5, y).is_none());
        }
    }

    #[test]
    fn ground_does_not_smear_at_a_cliff() {
        let w = fixture_world("docked");
        for seed in 0..20u64 {
            let t = Terrain::new(&w, seed);
            for c in t.cliffs() {
                for k in 1..=40 {
                    let dx = f64::from(k) * 0.07;
                    let low = t.ground(c.x + c.low_side * dx);
                    let high = t.ground(c.x - c.low_side * dx);
                    assert!(low > 600.0, "seed {seed}: low side {low} at +{dx}");
                    assert!(high < 320.0, "seed {seed}: high side {high} at -{dx}");
                }
            }
        }
    }

    #[test]
    fn rocky_near_a_cliff_lip_never_in_the_deep_zone() {
        let w = fixture_world("docked");
        let mut near = 0;
        let mut any_not = false;
        for seed in 0..20u64 {
            let t = Terrain::new(&w, seed);
            let c = &t.cliffs()[0];
            for k in 0..30 {
                let x = c.x - 2.0 - f64::from(k);
                if t.rocky(x, t.ground(x)) {
                    near += 1;
                }
            }
            if !t.rocky(100.0, t.ground(100.0)) {
                any_not = true;
            }
            let z = &t.zones()[1];
            let mut x = z.x0;
            while x < z.x1 {
                for dy in [0.0, 1.0, 5.0, 30.0] {
                    assert!(!t.rocky(x, t.ground(x) + dy), "deep floor rocky at {x}");
                }
                x += 1.3;
            }
        }
        assert!(near > 100, "{near}");
        assert!(any_not);
    }

    #[test]
    fn seeds_change_the_ground() {
        let w = fixture_world("row3");
        let a = Terrain::new(&w, 1);
        let b = Terrain::new(&w, 2);
        assert_ne!(a, b);
        let diff = (0..1000).filter(|i| (a.ground(f64::from(*i)) - b.ground(f64::from(*i))).abs() > 0.5).count();
        assert!(diff > 300, "{diff}");
    }

    #[test]
    fn same_inputs_same_terrain() {
        for name in ALL_NAMES {
            let w = fixture_world(name);
            assert_eq!(Terrain::new(&w, 9), Terrain::new(&w, 9));
        }
    }

    #[test]
    fn hidden_columns_interpolate_shown_ground() {
        // A 10 mm gap between two equal screens: ground across it stays between its neighbours.
        let w = strips(&[(0.0, 100.0, 200.0), (110.0, 100.0, 200.0)]);
        let t = Terrain::new(&w, 5);
        let (a, b) = (t.ground(99.0), t.ground(110.0));
        for k in 0..=11 {
            let g = t.ground(99.0 + f64::from(k));
            assert!(g >= a.min(b) - 1e-6 && g <= a.max(b) + 1e-6);
        }
        assert!(!t.shown(105.0));
        assert!(t.shown(50.0));
    }

    #[test]
    fn degenerate_inputs_do_not_panic() {
        let t = Terrain::new(&World::build(&[], &crate::config::Config::default()), 1);
        assert_eq!(t.ground(0.0), 0.0);
        assert!(t.zones().is_empty() && t.cliffs().is_empty());
        assert!(t.solid(0.0, 1.0) && !t.solid(0.0, -1.0) && !t.shown(0.0));
        assert_eq!(t.depth_span, 420.0);
        // 10 mm tall screen: floor is above the surface.
        let t = Terrain::new(&strips(&[(0.0, 100.0, 10.0)]), 1);
        assert!(t.ground(50.0).is_finite() && t.ground(50.0) >= t.surface);
        let _ = (t.rocky(50.0, 5.0), t.solid(50.0, 5.0), t.wall(50.0, 5.0), t.zone_at(50.0));
        // Huge and non-finite sizes.
        for big in [1e12, f64::INFINITY, f64::NAN, -5.0] {
            let w = strips(&[(0.0, big, 300.0), (0.0, 100.0, big)]);
            let t = Terrain::new(&w, 1);
            let _ = (t.ground(3.0), t.solid(3.0, 3.0), t.rocky(3.0, 3.0), t.wall(3.0, 3.0));
            assert!(t.zones().len() < 10);
        }
        // Mirror pair.
        let mut ms = fixtures::docked();
        ms.push(ms[0].clone());
        ms[3].edid = None;
        let w = World::build(&ms, &fixtures::docked_config());
        let t = Terrain::new(&w, 1);
        assert!(t.ground(100.0).is_finite());
    }

    #[test]
    fn mirror_screens_add_nothing() {
        let cfg = crate::config::Config::default();
        let plain = World::build(&fixtures::docked(), &cfg);
        let mut ms = fixtures::docked();
        ms.push(ms[0].clone());
        let mirrored = World::build(&ms, &cfg);
        assert!(mirrored.screens.iter().any(|s| s.mirror));
        assert_eq!(Terrain::new(&mirrored, 1), Terrain::new(&plain, 1));
    }

    #[test]
    fn flatten_levels_the_footprint_and_eases_the_shoulders() {
        let w = fixture_world("row3");
        for seed in 0..10u64 {
            let mut t = Terrain::new(&w, seed);
            let before = t.clone();
            let (x0, x1) = (300.0, 420.0);
            let (lo, hi) = t.ground_range(x0, x1).unwrap();
            let level = (lo + hi) / 2.0;
            t.flatten(x0, x1, level, &[]);
            let (flo, fhi) = t.ground_range(x0, x1).unwrap();
            assert!((flo - level).abs() < 1e-9 && (fhi - level).abs() < 1e-9, "seed {seed}");
            let mut x = x0 - 60.0;
            while x < x1 + 60.0 {
                assert!((t.ground(x + 1.0) - t.ground(x)).abs() <= 3.0, "seed {seed} x {x}");
                x += 0.5;
            }
            // Far away nothing changed, and a kept footprint is left alone.
            assert_eq!(t.ground(100.0), before.ground(100.0));
            let mut u = before.clone();
            u.flatten(x0, x1, level, &[(x0 - 10.0, x0 + 40.0)]);
            assert_eq!(u.ground(x0 + 10.0), before.ground(x0 + 10.0));
        }
        let mut broken = Terrain::new(&World::build(&[], &crate::config::Config::default()), 1);
        broken.flatten(0.0, 10.0, 5.0, &[]);
        assert!(broken.ground_range(0.0, 10.0).is_none());
    }
}
