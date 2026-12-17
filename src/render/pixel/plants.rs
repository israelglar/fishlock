//! The plants of the tank, ported from the mockup's `drawKelp`, `drawBroad`, `drawTuft` and
//! `drawAnem`: kelp with leaves, broad-leaf, grass tufts and the anemones. They all animate by the
//! 10 Hz plant clock (`Env::t`) and are drawn with plain `put`, lit by the depth of each cell's row.
//!
//! Kelp can stand on two screens at once, so its stem and leaf nodes come from mm (per canvas
//! row), and a giant lines up across externals, bezel gap and laptop. Everything small (broad-leaf,
//! tufts, anemones, leaf shapes) is drawn in whole art pixels around an anchor cell, as the mockup
//! does. Roots sit below the first ground row, so nothing floats and nothing has a gap.

use super::canvas::{round_half_up, Canvas};
use super::frame::{Frame, PX};
use super::light::{hex, Light, Rgb};
use super::props::{coral_palette, h2};
use crate::sim::{Plant, PlantKind};
use crate::terrain::Terrain;
use std::f64::consts::PI;

/// Everything a drawing routine needs besides the canvas.
pub(super) struct Env<'a> {
    pub f: &'a Frame,
    pub light: &'a Light,
    pub terrain: &'a Terrain,
    /// Seconds on the 10 Hz plant clock.
    pub t: f64,
}

impl Env<'_> {
    /// The same env on a plant's own clock, a third of the 10 Hz plant rate: each tick only a third
    /// of the plants move, so a tick changes a third as much of the screen while every plant still
    /// sways smoothly (the sway takes seconds). Pure in (`t`, `seed`), so a frame is still a
    /// function of the state alone.
    fn staggered(&self, seed: u64) -> Env<'_> {
        let tick = (self.t * 10.0).round() as i64;
        let lag = (seed % STAGGER) as i64;
        Env { f: self.f, light: self.light, terrain: self.terrain, t: ((tick + lag).div_euclid(STAGGER as i64) * STAGGER as i64 - lag) as f64 / 10.0 }
    }

    /// The mockup's `pl`: a cell lit by the water depth of its row. Fractions truncate to the cell.
    pub fn pl(&self, c: &mut Canvas, x: f64, y: f64, col: Rgb) {
        let cell = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
        let (x, y) = (cell(x), cell(y));
        if x >= 0 && y >= 0 && x < c.w && y < c.h {
            c.put(x, y, self.light.lit(col, self.f.t(self.f.row_y(y)), 0.0));
        }
    }

    pub fn pl_hex(&self, c: &mut Canvas, x: f64, y: f64, col: u32) {
        self.pl(c, x, y, hex(col));
    }

    /// First solid canvas row of column `cx`; may be off canvas.
    pub fn ground_row(&self, cx: i32) -> i32 {
        self.f.first_row(self.terrain.ground(self.f.col_x(cx)))
    }

    /// Does anything within `reach` mm of `x` reach this screen's canvas?
    pub fn sees(&self, x: f64, reach: f64) -> bool {
        x.is_finite() && x + reach >= self.f.ox && x - reach <= self.f.ox + f64::from(self.f.w) * self.f.kx
    }

    /// Cell column of mm `x`, rounded to the nearest whole cell.
    pub fn col_round(&self, x: f64) -> i32 {
        round_half_up(self.f.u(x)).clamp(-1.0e6, 1.0e6) as i32
    }
}

/// Plants update on this many different 10 Hz ticks, see `Env::staggered`.
const STAGGER: u64 = 3;
const KE: [u32; 4] = [0x3a4a1c, 0x5e7426, 0x8ea43a, 0xc4cc5c];
/// Broad-leaf and tuft palettes: green, pink, teal.
const GR: [[u32; 4]; 3] = [[0x1c5a38, 0x2c8446, 0x56b456, 0xa6dc6e], [0x6e2a4a, 0xa8406a, 0xd86a8c, 0xf6a8b8], [0x2a5a6a, 0x3a8a8a, 0x66bfa6, 0xb0ecc8]];

/// Rows the mockup plants its roots below the first ground row.
const KELP_SINK: i32 = 3;
const SMALL_SINK: i32 = 2;
const ANEMONE_SINK: i32 = 1;
/// Stems taller than this are three cells wide with the long leaves; shorter ones two.
const THICK_MM: f64 = 280.0;
/// One leaf node per this many mm of stem (7 art px), the first one a node up.
const NODE_MM: f64 = 7.0 * PX;
/// Giants sway 1.15 times the mockup's amount, the rest 0.8; no stem leaves this many mm of its root
/// (what the placement rules keep clear).
const GIANT_SWAY: f64 = 1.15;
const KELP_SWAY: f64 = 0.8;
const SWAY_CAP: f64 = crate::sim::SWAY;
/// How far a kelp's stem and leaves can reach to the side of its root, mm.
const KELP_REACH: f64 = SWAY_CAP + 3.0 * PX + 17.0 * 0.82 * PX + 2.0 * PX;

/// Stem and leaves of one kelp or giant kelp, per canvas row from mm.
fn kelp(c: &mut Canvas, e: &Env, p: &Plant) {
    let f = e.f;
    let giant = p.kind == PlantKind::GiantKelp;
    // `w` is the mockup's stem width: the stem is `w + 1` cells.
    let w: i32 = if p.height >= THICK_MM { 2 } else { 1 };
    let root_col = e.col_round(p.x);
    let base = e.ground_row(root_col) + KELP_SINK;
    let rows = (p.height / f.ky).ceil().clamp(0.0, 4000.0) as i32;
    let sway = if giant { GIANT_SWAY } else { KELP_SWAY };
    let key = f64::from((p.seed % 997) as u32);
    // Left cell of the stem at canvas row `cy`, from the mm it stands at there.
    let left = |cy: i32| -> i32 {
        let up = f64::from(base - cy) * f.ky;
        let fr = (up / p.height).clamp(0.0, 1.0);
        let i = up / PX;
        let off = ((e.t * 0.7 + p.phase + i * 0.022).sin() * 13.0 * fr + (e.t * 0.35 + p.phase).sin() * 9.0 * fr * fr) * sway * PX;
        let off = off.clamp(-SWAY_CAP, SWAY_CAP);
        round_half_up(f.u(p.x + off) - f64::from(w + 1) / 2.0).clamp(-1.0e6, 1.0e6) as i32
    };
    let col = |a: i32| hex(KE[if a == 0 { 2 } else if a == w { 0 } else { 1 }]);
    for cy in (base - rows).max(0)..=base.min(c.h - 1) {
        let x = left(cy);
        for a in 0..=w {
            e.pl(c, f64::from(x + a), f64::from(cy), col(a));
        }
    }
    // Leaves, alternating sides, one node per `NODE_MM` of height.
    let mut k = 1;
    while f64::from(k) * NODE_MM < p.height {
        let cy = base - (f64::from(k) * NODE_MM / f.ky).round() as i32;
        k += 1;
        // A leaf reaches 12 rows up or down.
        if cy < -12 || cy > c.h + 12 {
            continue;
        }
        leaf(c, e, p, left(cy), cy, w, k - 1, key);
    }
}

/// The leaf at node `k` (7 art px of stem each) whose stem cell is (`x`, `y`).
#[allow(clippy::too_many_arguments)]
fn leaf(c: &mut Canvas, e: &Env, p: &Plant, x: i32, y: i32, w: i32, k: i32, key: f64) {
    let i = f64::from(7 * k);
    let fr = (i * PX / p.height).clamp(0.0, 1.0);
    let right = k & 1 == 1;
    let long = if w > 1 { 17.0 } else { 12.0 };
    let l = round_half_up(long * (1.0 - 0.4 * fr) * (0.8 + 0.4 * h2(i, key))).max(0.0) as i32;
    let fl = (e.t * 1.3 + p.phase + i * 0.21).sin();
    for j in 0..l {
        let (u, jf) = (f64::from(j) / f64::from(l), f64::from(j));
        let xx = if right { f64::from(x + w + 1) + jf * 0.82 } else { f64::from(x - 1) - jf * 0.82 };
        let yy = f64::from(y) - round_half_up(9.0 * u - (7.0 + fl * 2.5) * u * u);
        let q = 3.6 * (PI * ((jf + 1.0) / (f64::from(l) + 1.0)).powf(0.7)).sin();
        let mut a = 0.0;
        while a < q {
            let tone = if a < 1.0 { 3 } else if a < q - 1.0 { 2 } else { 1 };
            e.pl_hex(c, xx.floor(), yy + a - 1.0, KE[tone]);
            a += 1.0;
        }
    }
    let (n0, n1) = (f64::from(x) + if right { f64::from(w + 1) } else { -1.0 }, f64::from(x) + if right { f64::from(w + 2) } else { -2.0 });
    e.pl_hex(c, n0, f64::from(y + 1), KE[3]);
    e.pl_hex(c, n1, f64::from(y + 1), KE[3]);
    e.pl_hex(c, n0, f64::from(y + 2), KE[1]);
}

/// Five blades fanning out from the root.
fn broad(c: &mut Canvas, e: &Env, p: &Plant) {
    let ax = e.col_round(p.x);
    let ay = f64::from(e.ground_row(ax) + SMALL_SINK);
    let pal = &GR[usize::from(p.palette).min(1)];
    let hgt = p.height / PX;
    for b in 0..5 {
        let bf = f64::from(b);
        let a = (bf - 2.0) * 0.42 + (e.t * 0.8 + p.phase + bf).sin() * 0.07;
        let len = hgt * (1.0 - 0.13 * (bf - 2.0).abs());
        let mut i = 0.0;
        while i < len {
            let fr = i / len;
            let ang = -1.57 + a * (0.5 + fr);
            let (x, y) = (f64::from(ax) + ang.cos() * i, ay + ang.sin() * i);
            let w = round_half_up(5.0 * (PI * fr.powf(0.75)).sin()) as i32;
            for k in 0..=w {
                let tone = if k == (w >> 1) && w > 2 { 3 } else if f64::from(k) < f64::from(w) / 2.0 { 2 } else { 1 };
                e.pl_hex(c, x - f64::from(w) / 2.0 + f64::from(k), y, pal[tone]);
            }
            i += 1.0;
        }
    }
}

/// A clump of 4 to 8 grass blades leaning out from the middle.
fn tuft(c: &mut Canvas, e: &Env, p: &Plant) {
    let ax = e.col_round(p.x);
    let ay = f64::from(e.ground_row(ax) + SMALL_SINK);
    let pal = &GR[usize::from(p.palette).min(2)];
    let n = 4 + (p.seed % 5) as i32;
    let gx = f64::from((p.seed >> 8) as u32 % 997);
    let gh = p.height / PX;
    for b in 0..n {
        let bf = f64::from(b);
        let a = (bf - f64::from(n - 1) / 2.0) / f64::from(n);
        let h = gh * (1.0 - 0.9 * a.abs() * (0.6 + 0.4 * h2(bf, gx)));
        let lift = round_half_up(h2(bf, gx + 3.0) * 1.5);
        let mut i = 0.0;
        while i < h {
            let fr = i / h;
            let x = f64::from(ax) + bf * 1.5 - f64::from(n) * 0.75 + a * gh * 1.1 * fr * fr + (e.t * 1.1 + p.phase + bf * 0.4).sin() * 3.0 * fr * fr;
            let tone = if fr > 0.85 { 3 } else if fr > 0.45 { 2 } else { (b & 1) as usize };
            e.pl_hex(c, x, ay - i - lift, pal[tone]);
            i += 1.0;
        }
    }
}

/// Anemone `i` at mm `x`: a mound and 15 swaying tentacles with light tips; pink and violet alternate.
fn anemone(c: &mut Canvas, e: &Env, x: f64, i: usize) {
    let ax = e.col_round(x);
    let ay = f64::from(e.ground_row(ax) + ANEMONE_SINK);
    let pal = coral_palette(if i % 2 == 1 { 2 } else { 0 });
    for dx in -8..=8 {
        let mut dy = 0.0;
        while dy < 7.0 - f64::from(dx).abs() * 0.35 {
            e.pl(c, f64::from(ax + dx), ay - dy, pal[usize::from(dx < -3)]);
            dy += 1.0;
        }
    }
    for b in 0..15 {
        let o = f64::from(b - 7);
        let l = 13.0 - o.abs() * 0.5 + f64::from(b % 3);
        let mut j = 0.0;
        while j < l {
            let fr = j / l;
            let tx = f64::from(ax) + o * 1.2 + o * 0.55 * fr * 1.4 + (e.t * 1.6 + f64::from(b) * 0.6).sin() * 2.6 * fr;
            let ty = ay - 5.0 - j + o.abs() * 0.3 * fr;
            e.pl(c, tx, ty, pal[if b & 1 == 1 { 2 } else { 1 }]);
            if j > l - 2.1 {
                e.pl(c, tx, ty, pal[3]);
                e.pl(c, tx + 1.0, ty, pal[3]);
            }
            j += 1.0;
        }
    }
}

/// Reach of each kind to either side of its root, mm: the early-out for plants on other screens.
fn reach(kind: PlantKind) -> f64 {
    match kind {
        PlantKind::Kelp | PlantKind::GiantKelp => KELP_REACH,
        PlantKind::Broad | PlantKind::Tuft => 36.0 * PX,
    }
}

pub(super) fn broad_leaves(c: &mut Canvas, e: &Env, plants: &[Plant]) {
    for p in plants.iter().filter(|p| p.kind == PlantKind::Broad && e.sees(p.x, reach(p.kind))) {
        broad(c, &e.staggered(p.seed), p);
    }
}

pub(super) fn kelps(c: &mut Canvas, e: &Env, plants: &[Plant]) {
    for p in plants.iter().filter(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp) && e.sees(p.x, reach(p.kind))) {
        kelp(c, &e.staggered(p.seed), p);
    }
}

pub(super) fn tufts(c: &mut Canvas, e: &Env, plants: &[Plant]) {
    for p in plants.iter().filter(|p| p.kind == PlantKind::Tuft && e.sees(p.x, reach(p.kind))) {
        tuft(c, &e.staggered(p.seed), p);
    }
}

pub(super) fn anemones(c: &mut Canvas, e: &Env, xs: &[f64]) {
    for (i, &x) in xs.iter().enumerate() {
        if e.sees(x, 16.0 * PX) {
            anemone(c, e, x, i);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::fixtures;
    use crate::render::pixel::backdrop::art_px;
    use crate::render::Viewport;
    use crate::sim::{Sim, State};
    use crate::world::World;

    pub fn world_of(name: &str) -> World {
        let (m, c) = fixtures::by_name(name).unwrap();
        World::build(&m, &c)
    }

    pub fn vp_of(world: &World, i: usize) -> Viewport {
        let s = &world.screens[i];
        Viewport::new(s, s.px.w, s.px.h)
    }

    /// Runs `body` with a blank canvas and the drawing environment of `vp` at `hour` 12.
    pub fn with_env<R>(state: &State, vp: &Viewport, body: impl FnOnce(&mut Canvas, &Env) -> R) -> R {
        let art = art_px(vp);
        let f = Frame::new(&state.terrain, state.scene_seed, vp, art).expect("frame");
        let light = Light::at(12.0);
        let env = Env { f: &f, light: &light, terrain: &state.terrain, t: state.plant_time() };
        let mut c = Canvas::new(f.w, f.h);
        body(&mut c, &env)
    }

    /// Every cell that was drawn on a blank canvas.
    pub fn drawn(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != 0).collect()
    }

    fn one(p: &Plant) -> Vec<Plant> {
        vec![p.clone()]
    }

    #[test]
    fn every_plant_kind_is_rooted_in_the_ground_on_every_screen() {
        let mut seen = [0usize; 4];
        for name in ["docked", "mobile", "tiny", "wide-right"] {
            let world = world_of(name);
            for seed in 1..=4 {
                let state = Sim::new(world.clone(), seed, 0).state;
                for i in 0..world.screens.len() {
                    let vp = vp_of(&world, i);
                    for p in &state.plants {
                        let drawn = with_env(&state, &vp, |c, e| {
                            let root = e.col_round(p.x);
                            if root < 1 || root >= c.w - 1 {
                                return None;
                            }
                            match p.kind {
                                PlantKind::Broad => broad_leaves(c, e, &one(p)),
                                PlantKind::Tuft => tufts(c, e, &one(p)),
                                _ => kelps(c, e, &one(p)),
                            }
                            let g = e.ground_row(root);
                            let low = drawn(c).iter().map(|&(_, y)| y).max()?;
                            Some((low, g, c.h))
                        });
                        if let Some((low, g, h)) = drawn {
                            if g + 4 < h {
                                assert!(low >= g && low <= g + 4, "{name} s{seed} [{i}] {:?} at {:.0}: lowest cell {low}, ground row {g}", p.kind, p.x);
                                seen[p.kind as usize] += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(seen.iter().all(|&n| n >= 5), "plants checked per kind: {seen:?}");
    }

    #[test]
    fn nothing_of_a_plant_is_drawn_outside_its_box() {
        for name in ["docked", "mobile"] {
            let world = world_of(name);
            for seed in 1..=3 {
                let state = Sim::new(world.clone(), seed, 0).state;
                for i in 0..world.screens.len() {
                    let vp = vp_of(&world, i);
                    for p in &state.plants {
                        with_env(&state, &vp, |c, e| {
                            match p.kind {
                                PlantKind::Broad => broad_leaves(c, e, &one(p)),
                                PlantKind::Tuft => tufts(c, e, &one(p)),
                                _ => kelps(c, e, &one(p)),
                            }
                            let g = e.ground_row(e.col_round(p.x));
                            let top_limit = g - (p.height / e.f.ky).ceil() as i32 - 14;
                            for (x, y) in drawn(c) {
                                let dx = (e.f.col_x(x) - p.x).abs();
                                assert!(dx <= reach(p.kind) + 2.0 * PX, "{name} {:?}: cell {dx:.0} mm from its root (reach {:.0})", p.kind, reach(p.kind));
                                assert!(y >= top_limit, "{name} {:?}: cell row {y} above {top_limit}", p.kind);
                            }
                        });
                    }
                }
            }
        }
    }

    /// Right edge of the stem in canvas row `y`: the only cells that have the darkest kelp tone.
    fn stem_edge_mm(c: &Canvas, e: &Env, y: i32) -> Option<f64> {
        let want = super::super::light::pack(e.light.lit(hex(KE[0]), e.f.t(e.f.row_y(y)), 0.0));
        (0..c.w).find(|&x| c.get(x, y) == want).map(|x| e.f.col_x(x))
    }

    /// A giant drawn at the same mm region through two resolutions (art 6 and art 11) puts its stem
    /// within one art pixel of itself at every height, at several ticks.
    #[test]
    fn a_giant_kelp_lines_up_across_art_pixel_sizes() {
        let world = world_of("mobile");
        let sim = Sim::new(world.clone(), 3, 0);
        let s = &world.screens[0];
        let at = |ppm: f64| Viewport::new(s, (s.visible.w * ppm) as i32, (s.visible.h * ppm) as i32);
        let (a6, a11) = (at(4.3), at(7.4));
        assert_eq!((art_px(&a6), art_px(&a11)), (6, 11));
        let x = s.visible.x + s.visible.w / 2.0;
        let g = sim.state.terrain.ground(x);
        for tick in [0u64, 7, 23, 41, 90] {
            let mut state = sim.state.clone();
            state.local_step = tick * 3;
            let giant = Plant { kind: PlantKind::GiantKelp, x, base_y: g, height: 170.0, phase: 1.3, palette: 0, seed: 5 };
            let sample = |vp: &Viewport| {
                with_env(&state, vp, |c, e| {
                    kelps(c, e, &one(&giant));
                    let base = e.ground_row(e.col_round(x)) + KELP_SINK;
                    (0..c.h).filter_map(|y| stem_edge_mm(c, e, y).map(|m| (f64::from(base - y) * e.f.ky, m))).collect::<Vec<_>>()
                })
            };
            let (p6, p11) = (sample(&a6), sample(&a11));
            assert!(p6.len() > 20 && p11.len() > 20, "stems not found: {} {}", p6.len(), p11.len());
            let mut compared = 0;
            for h in (10..160).step_by(10) {
                let near = |pts: &[(f64, f64)]| pts.iter().min_by(|a, b| (a.0 - f64::from(h)).abs().total_cmp(&(b.0 - f64::from(h)).abs())).copied().unwrap();
                let (u, v) = (near(&p6), near(&p11));
                if (u.0 - f64::from(h)).abs() > 1.5 || (v.0 - f64::from(h)).abs() > 1.5 {
                    continue;
                }
                compared += 1;
                assert!((u.1 - v.1).abs() <= PX, "tick {tick} height {h} mm: stem at {:.2} vs {:.2}", u.1, v.1);
            }
            assert!(compared >= 10, "compared only {compared}");
        }
    }

    /// Plants and anemones change only when the 10 Hz tick does.
    #[test]
    fn plants_change_only_on_the_ten_hz_tick() {
        let world = world_of("docked");
        let mut sim = Sim::new(world.clone(), 3, 0);
        let vp = vp_of(&world, 0);
        let frame = |state: &State| {
            with_env(state, &vp, |c, e| {
                broad_leaves(c, e, &state.plants);
                kelps(c, e, &state.plants);
                anemones(c, e, &state.scene.anemones);
                tufts(c, e, &state.plants);
                drawn(c).iter().map(|&(x, y)| (x, y, c.get(x, y))).collect::<Vec<_>>()
            })
        };
        let mut changed = 0;
        for tick in 0..12u64 {
            sim.advance_to(tick * 3);
            let a = frame(&sim.state);
            for s in 1..3 {
                sim.advance_to(tick * 3 + s);
                assert!(a == frame(&sim.state), "plants moved inside tick {tick}");
            }
            sim.advance_to(tick * 3 + 3);
            changed += usize::from(a != frame(&sim.state));
        }
        assert!(changed >= 8, "plants hardly move between ticks: {changed}/12");
    }
}
