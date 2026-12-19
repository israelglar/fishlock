//! Lights, ported from the mockup's `frame()`: the anglerfish's lure (a stalk drawn with the fish, a
//! halo and a bright 2x2 dot drawn last), the night glow of the corals the scene picked, and the
//! glint on the chest's gold. All of them are drawn after everything else, so nothing hides them.
//!
//! Costs are kept down as for the jellyfish: halos snap their centre to a 2 cell grid, the coral
//! breathing is drawn in four levels and each coral has its own phase, so a whole halo re-dithers
//! about once a second at most and never all at once.

use super::canvas::{line, round_half_up, Canvas};
use super::fish::MIN_SQUASH;
use super::frame::PX;
use super::light::{hex, Rgb};
use super::plants::Env;
use super::props::glint_spots;
use crate::noise::smoothstep;
use crate::sim::{Coral, Fish, Scene, Species};
use std::f64::consts::TAU;

/// Where the lure sits against the fish's centre, in cells: ahead (times the turn squash) and above.
const LURE_AHEAD: f64 = 15.0;
const LURE_UP: f64 = 13.0;
/// The stalk leaves the head this far ahead and up, and ends this far short of the lure.
const STALK_AHEAD: f64 = 4.0;
const STALK_UP: f64 = 9.0;
const STALK_SHORT: (f64, f64) = (3.0, 3.0);
const STALK: u32 = 0x8a6a90;
const HALO: u32 = 0x9affd8;
const HALO_R: i32 = 15;
const HALO_A: f64 = 0.85;
const DOT: Rgb = [225.0, 255.0, 240.0];
/// Halo centres snap to multiples of this many cells.
const SNAP: i32 = 2;

/// Coral glow: radius in cells, base strength and its breathing, the night amount it starts at
/// and where it is complete, breathing steps.
const CORAL_R: i32 = 20;
const CORAL_A: (f64, f64) = (0.33, 0.05);
const NIGHT_FROM: f64 = 0.3;
const NIGHT_FULL: f64 = 0.5;
const BREATH_LEVELS: f64 = 3.0;

/// The glint: a cross of this arm length, on for `GLINT_ON` of every `GLINT_EVERY` units of the
/// clock times `GLINT_RATE`, at the four spots in turn.
const GLINT_ARM: i32 = 2;
const GLINT_ON: f64 = 0.5;
const GLINT_EVERY: f64 = 3.0;
const GLINT_RATE: f64 = 1.3;
const GLINT: Rgb = [255.0, 255.0, 220.0];

/// Lure cell, stalk start, stalk end.
type Placed = ((i32, i32), (f64, f64), (f64, f64));

/// Where the lure of an anglerfish centred on cell (`cx`, `cy`) is at 10 Hz time `t`; None for any other fish.
fn place(f: &Fish, cx: f64, cy: f64, t: f64) -> Option<Placed> {
    if f.species != Species::Angler || !cx.is_finite() || !cy.is_finite() || !f.facing.is_finite() {
        return None;
    }
    let d = if f.facing < 0.0 { -1.0 } else { 1.0 };
    let k = f.facing.abs().clamp(MIN_SQUASH, 1.0);
    let (x, y) = (round_half_up(cx.clamp(-1.0e6, 1.0e6)), round_half_up(cy.clamp(-1.0e6, 1.0e6)));
    let (lx, ly) = (x + d * round_half_up(LURE_AHEAD * k), y - LURE_UP + round_half_up((t * 2.0).sin() * 1.2));
    let start = (x + d * round_half_up(STALK_AHEAD * k), y - STALK_UP);
    let end = (lx - d * round_half_up(STALK_SHORT.0 * k), ly - STALK_SHORT.1);
    Some(((lx as i32, ly as i32), start, end))
}

/// The cell of an anglerfish's lure (None for any other fish), to hang the lights on after everything is drawn.
pub(super) fn lure(f: &Fish, cx: f64, cy: f64, t: f64) -> Option<(i32, i32)> {
    place(f, cx, cy, t).map(|l| l.0)
}

/// The stalk of one angler, lit like the fish; drawn with it.
pub(super) fn stalk(c: &mut Canvas, e: &Env, f: &Fish, cx: f64, cy: f64) {
    if let Some((_, a, b)) = place(f, cx, cy, e.t) {
        line(a.0, a.1, b.0, b.1, 1, |x, y, _| e.pl_hex(c, f64::from(x), f64::from(y), STALK));
    }
}

/// The tone a coral glows in: the brightest of its own palette's family, as the mockup's hand-picked ones.
fn coral_glow(c: &Coral) -> Rgb {
    const TONES: [u32; 6] = [0xff70b0, 0xff9a50, 0xa070ff, 0xff6058, 0x50ffd0, 0xffd060];
    hex(TONES[usize::from(c.palette) % 6])
}

/// Strength of coral `c`'s halo at plant time `t` and night amount `night`; 0 by day.
fn coral_strength(c: &Coral, t: f64, night: f64) -> f64 {
    let fade = smoothstep((night - NIGHT_FROM) / (NIGHT_FULL - NIGHT_FROM));
    let breath = ((t * 1.0 + c.x / PX).rem_euclid(TAU).sin() + 1.0) / 2.0;
    let q = (breath * BREATH_LEVELS).round() / BREATH_LEVELS * 2.0 - 1.0;
    (CORAL_A.0 + CORAL_A.1 * q) * fade
}

/// The cell a coral's halo is centred on: its column, half its height above its base.
fn coral_centre(e: &Env, k: &Coral) -> (i32, i32) {
    let up = k.bounds().up / PX;
    (e.col_round(k.x), e.f.first_row(k.base_y) - round_half_up(up / 2.0).clamp(-1.0e6, 1.0e6) as i32)
}

fn corals(c: &mut Canvas, e: &Env, cs: &[Coral]) {
    let night = f64::from(e.light.night);
    if night <= NIGHT_FROM {
        return;
    }
    for k in cs.iter().filter(|k| k.glows && k.x.is_finite() && k.base_y.is_finite() && e.sees(k.x, f64::from(CORAL_R) * e.f.kx)) {
        let (x, y) = coral_centre(e, k);
        c.glow(x, y, CORAL_R, coral_glow(k), coral_strength(k, e.t, night));
    }
}

/// Is the glint showing at plant time `t`, and at which of the four spots?
fn glint_now(t: f64) -> Option<usize> {
    let u = t * GLINT_RATE;
    (u.rem_euclid(GLINT_EVERY) < GLINT_ON).then(|| (u / GLINT_EVERY).floor().rem_euclid(4.0) as usize)
}

fn glints(c: &mut Canvas, e: &Env, scene: &Scene) {
    let Some(i) = glint_now(e.t) else { return };
    for spots in glint_spots(e.f, e.terrain, scene) {
        let (x, y) = spots[i];
        glint_at(c, x, y);
    }
}

/// One glint: a plus of arm `GLINT_ARM` around the cell.
pub(super) fn glint_at(c: &mut Canvas, x: i32, y: i32) {
    for k in -GLINT_ARM..=GLINT_ARM {
        c.put(x + k, y, GLINT);
        c.put(x, y + k, GLINT);
    }
}

/// Everything that glows, last: coral halos, lure halos and dots, the chest's glint.
pub(super) fn glows(c: &mut Canvas, e: &Env, scene: &Scene, lures: &[(i32, i32)]) {
    corals(c, e, &scene.corals);
    let snap = |v: i32| v.div_euclid(SNAP) * SNAP;
    for &(x, y) in lures {
        c.glow(snap(x), snap(y), HALO_R, hex(HALO), HALO_A);
    }
    for &(x, y) in lures {
        for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            c.put(x + a, y + b, DOT);
        }
    }
    glints(c, e, scene);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::V2;
    use crate::render::pixel::backdrop::art_px;
    use crate::render::pixel::frame::Frame;
    use crate::render::pixel::light::{pack, Light};
    use crate::render::pixel::plants::tests::{vp_of, world_of};
    use crate::render::pixel::PixelRenderer;
    use crate::render::{Framebuffer, Renderer, Viewport};
    use crate::sim::{PieceKind, Sim, State};
    use crate::world::World;
    use std::sync::Arc;

    /// What `draw` leaves on the canvas of screen `i` of `world` (before upscaling) for `state`.
    fn canvas(world: &World, i: usize, state: &State, hour: f64) -> Canvas {
        let vp = vp_of(world, i);
        let mut r = PixelRenderer::default();
        r.prepare(world, &vp);
        r.draw(state, hour, &mut Framebuffer::new(vp.w, vp.h));
        r.prev.clone().expect("canvas")
    }

    fn cells(c: &Canvas) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..c.h).flat_map(move |y| (0..c.w).map(move |x| (x, y)))
    }

    fn differing(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
        cells(a).filter(|&(x, y)| a.get(x, y) != b.get(x, y)).collect()
    }

    /// A state with one angler in mid-water of screen 0 of `docked`, nothing else alive.
    fn angler_state(facing: f64) -> (World, Viewport, State, (f64, f64)) {
        let world = world_of("docked");
        let vp = vp_of(&world, 0);
        let mut st = Sim::new(world.clone(), 1, 0).state;
        st.fish.clear();
        st.jellies.clear();
        st.bubbles.clear();
        st.plants.clear();
        st.crab = None;
        let v = vp.screen.visible;
        let pos = V2::new(v.x + v.w / 2.0, v.y + v.h * 0.3);
        st.fish.push(Fish { facing, ..Fish::new(Species::Angler, pos, V2::new(facing, 0.0)) });
        let (x, y) = vp.to_px(pos);
        let art = f64::from(art_px(&vp));
        (world, vp, st, (x / art, y / art))
    }

    #[test]
    fn the_lure_dot_is_ahead_and_above_for_both_facings_by_day_and_night() {
        for hour in [12.0, 23.0] {
            for d in [1.0, -1.0] {
                let (world, _, st, (cx, cy)) = angler_state(d);
                let c = canvas(&world, 0, &st, hour);
                let (x, y) = (round_half_up(cx) as i32 + 15 * d as i32, round_half_up(cy) as i32 - 13);
                for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    assert_eq!(c.get(x + a, y + b), pack(DOT), "hour {hour} facing {d}: dot cell ({},{})", x + a, y + b);
                }
                // The halo above it, where there is only water, is greener than without the angler.
                let mut none = st.clone();
                none.fish.clear();
                let dark = canvas(&world, 0, &none, hour);
                let green = |c: &Canvas| (c.get(x + 4, y - 5) >> 8 & 255) as i32;
                assert!(green(&c) > green(&dark) + 5, "hour {hour} facing {d}: no halo, {} on {}", green(&c), green(&dark));
                // And nothing else is that colour: one dot per angler.
                assert_eq!(cells(&c).filter(|&(x, y)| c.get(x, y) == pack(DOT)).count(), 4);
            }
        }
    }

    #[test]
    fn the_lure_is_on_the_fish_side_and_closer_in_while_it_turns() {
        let f = |facing: f64| Fish { facing, ..Fish::new(Species::Angler, V2::ZERO, V2::new(1.0, 0.0)) };
        let at = |facing: f64| place(&f(facing), 100.0, 100.0, 0.0).expect("angler").0;
        assert_eq!(at(1.0), (115, 87));
        assert_eq!(at(-1.0), (85, 87));
        let (half, _) = (at(0.5), ());
        assert!(half.0 > 100 && half.0 < 115, "{half:?}");
        assert!(at(-0.5).0 < 100 && at(-0.5).0 > 85);
        // Another species has no lure, and a bad position none either.
        let tetra = Fish::new(Species::Tetra, V2::ZERO, V2::new(1.0, 0.0));
        assert!(place(&tetra, 100.0, 100.0, 0.0).is_none());
        assert!(place(&f(1.0), f64::NAN, 100.0, 0.0).is_none());
    }

    #[test]
    fn the_stalk_joins_the_head_to_the_lure_and_is_drawn_lit() {
        let (world, vp, st, (cx, cy)) = angler_state(1.0);
        let _ = world;
        let (x, y) = (round_half_up(cx) as i32, round_half_up(cy) as i32);
        crate::render::pixel::plants::tests::with_env(&st, &vp, |c, e| {
            stalk(c, e, &st.fish[0], cx, cy);
            let drawn = crate::render::pixel::plants::tests::drawn(c);
            assert!(drawn.len() >= 8, "stalk is {} cells", drawn.len());
            // From just above and ahead of the head (+4, -9) to just short of the lure (+12, -16).
            assert!(drawn.contains(&(x + 4, y - 9)) && drawn.contains(&(x + 12, y - 16)), "{drawn:?}");
            assert!(drawn.iter().all(|&(a, b)| (x + 4..=x + 12).contains(&a) && (y - 16..=y - 9).contains(&b)));
            // Lit like the fish: the depth-tinted stalk colour, not the plain one.
            let lit = e.light.lit(hex(STALK), e.f.t(e.f.row_y(y - 9)), 0.0);
            assert_eq!(c.get(x + 4, y - 9), pack(lit));
        });
    }

    /// The first screen of `docked` in some seed that shows a glowing coral, with its state.
    fn with_glowing_coral() -> (World, usize, State) {
        let world = world_of("docked");
        for seed in 1..6 {
            let st = Sim::new(world.clone(), seed, 0).state;
            for i in 0..world.screens.len() {
                let vp = vp_of(&world, i);
                let v = vp.screen.visible;
                if st.scene.corals.iter().any(|k| k.glows && k.x > v.x && k.x < v.x + v.w) {
                    return (world, i, st);
                }
            }
        }
        panic!("no glowing coral on any docked screen");
    }

    fn without_glows(st: &State) -> State {
        let mut off = st.clone();
        let mut sc = (*off.scene).clone();
        sc.corals.iter_mut().for_each(|k| k.glows = false);
        off.scene = Arc::new(sc);
        off
    }

    #[test]
    fn corals_glow_at_night_only_and_only_the_ones_picked() {
        let (world, i, st) = with_glowing_coral();
        let off = without_glows(&st);
        let noon = differing(&canvas(&world, i, &st, 12.0), &canvas(&world, i, &off, 12.0));
        assert!(noon.is_empty(), "{} cells glow at noon", noon.len());
        let night = differing(&canvas(&world, i, &st, 23.0), &canvas(&world, i, &off, 23.0));
        assert!(night.len() > 50, "no glow at night: {}", night.len());
        // Every changed cell is inside the radius of some glowing coral.
        let vp = vp_of(&world, i);
        let art = art_px(&vp);
        let f = Frame::new(&st.terrain, st.scene_seed, &vp, art).expect("frame");
        let light = Light::at(23.0);
        let env = Env { f: &f, light: &light, terrain: &st.terrain, t: 0.0 };
        let centres: Vec<(i32, i32)> = st.scene.corals.iter().filter(|k| k.glows).map(|k| coral_centre(&env, k)).collect();
        for (x, y) in night {
            assert!(centres.iter().any(|&(cx, cy)| f64::from(x - cx).hypot(f64::from(y - cy)) <= f64::from(CORAL_R)), "({x},{y}) glows away from every picked coral");
        }
    }

    #[test]
    fn the_coral_glow_comes_in_smoothly_and_breathes_in_few_steps() {
        let k = Coral { kind: crate::sim::CoralKind::Tube, x: 100.0, base_y: 0.0, size: 30.0, palette: 4, seed: 1, glows: true };
        assert_eq!(coral_strength(&k, 0.0, 0.3), 0.0);
        let a = coral_strength(&k, 0.0, 0.35);
        let b = coral_strength(&k, 0.0, 0.45);
        assert!(a > 0.0 && b > a, "{a} {b}");
        let levels: std::collections::BTreeSet<i64> = (0..2000).map(|i| (coral_strength(&k, f64::from(i) * 0.01, 1.0) * 1e6).round() as i64).collect();
        assert_eq!(levels.len(), 4, "{levels:?}");
        // Two corals do not breathe in step.
        let k2 = Coral { x: 100.0 + 90.0, ..k };
        let changes = |c: &Coral| (0..2000).filter(|&i| coral_strength(c, f64::from(i) * 0.01, 1.0) != coral_strength(c, f64::from(i + 1) * 0.01, 1.0)).collect::<Vec<_>>();
        assert_ne!(changes(&k), changes(&k2));
    }

    #[test]
    fn each_palette_has_a_glow_tone_from_its_own_family() {
        let tone = |p: u8| coral_glow(&Coral { kind: crate::sim::CoralKind::Fan, x: 0.0, base_y: 0.0, size: 1.0, palette: p, seed: 0, glows: true });
        assert_eq!(tone(1), hex(0xff9a50));
        assert_eq!(tone(2), hex(0xa070ff));
        assert_eq!(tone(4), hex(0x50ffd0));
        let all: std::collections::BTreeSet<u32> = (0..6).map(|p| super::super::light::pack(tone(p))).collect();
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn the_glint_shows_for_half_of_three_units_at_four_spots_in_turn() {
        assert_eq!(glint_now(0.0), Some(0));
        assert_eq!(glint_now(0.3), Some(0));
        assert_eq!(glint_now(0.5), None);
        assert_eq!(glint_now(2.0), None);
        let t = |n: f64| n * GLINT_EVERY / GLINT_RATE + 0.01;
        assert_eq!((0..5).map(|n| glint_now(t(f64::from(n)))).collect::<Vec<_>>(), [Some(0), Some(1), Some(2), Some(3), Some(0)]);
    }

    /// Screen and state of a `docked` scene with a chest on it, the chest `flip`ped as asked, and
    /// the plant tick steps inside and outside the glint window.
    fn chest_scene(flip: bool) -> (World, usize, State, State, State) {
        let world = world_of("docked");
        for seed in 1..8 {
            let st = Sim::new(world.clone(), seed, 0).state;
            let Some(chest) = st.scene.pieces.iter().position(|p| p.kind == PieceKind::Chest) else { continue };
            let x = st.scene.pieces[chest].x;
            let Some(i) = (0..world.screens.len()).find(|&i| {
                let v = world.screens[i].visible;
                let g = st.terrain.ground(x);
                x > v.x && x < v.x + v.w && g > v.y && g < v.y + v.h
            }) else {
                continue;
            };
            let mut st = st;
            let mut sc = (*st.scene).clone();
            sc.pieces[chest].flip = flip;
            st.scene = Arc::new(sc);
            st.fish.clear();
            st.bubbles.clear();
            let at = |plant_t: f64| {
                let mut s = st.clone();
                s.local_step = (plant_t * 10.0).round() as u64 * 3;
                s
            };
            return (world, i, at(0.1), at(1.0), at(2.4));
        }
        panic!("no chest on any docked screen");
    }

    #[test]
    fn the_glint_lands_on_the_gold_of_a_flipped_and_an_unflipped_chest_and_only_in_its_window() {
        for flip in [false, true] {
            let (world, i, on, off, next) = chest_scene(flip);
            for hour in [12.0, 23.0] {
                let (a, b) = (canvas(&world, i, &on, hour), canvas(&world, i, &off, hour));
                let d = differing(&a, &b);
                assert!(!d.is_empty(), "flip {flip} hour {hour}: no glint in the window");
                assert!(d.iter().all(|&(x, y)| a.get(x, y) == pack(GLINT) || b.get(x, y) != 0));
                // The glint is white-yellow cells, a plus shape of 9 cells (the centre on the gold).
                let glint: Vec<(i32, i32)> = cells(&a).filter(|&(x, y)| a.get(x, y) == pack(GLINT)).collect();
                assert_eq!(glint.len(), 9, "flip {flip} hour {hour}");
                let (sx, sy) = glint.iter().fold((0, 0), |(sx, sy), &(x, y)| (sx + x, sy + y));
                let (cx, cy) = (sx / 9, sy / 9);
                if hour > 12.0 {
                    // Night paints the gold too dark to tell: the glint must sit where it does at noon.
                    let noon = canvas(&world, i, &on, 12.0);
                    let at_noon: Vec<(i32, i32)> = cells(&noon).filter(|&(x, y)| noon.get(x, y) == pack(GLINT)).collect();
                    assert_eq!(at_noon, glint, "flip {flip}: glint moves with the hour");
                    continue;
                }
                let under = b.get(cx, cy);
                let [r, g, bl] = [under >> 16 & 255, under >> 8 & 255, under & 255].map(|v| v as i32);
                assert!(b.is_near(cx, cy) && r > g && g > bl && r - bl > 50, "flip {flip} hour {hour}: glint centre ({cx},{cy}) is not on gold: {under:06x}");
                // Outside the window nothing glints, and the next spot is another place.
                assert_eq!(cells(&b).filter(|&(x, y)| b.get(x, y) == pack(GLINT)).count(), 0);
                let n = canvas(&world, i, &next, hour);
                let moved: Vec<(i32, i32)> = cells(&n).filter(|&(x, y)| n.get(x, y) == pack(GLINT)).collect();
                assert_eq!(moved.len(), 9);
                assert_ne!(moved, glint, "flip {flip}: the second glint is on the first one's spot");
            }
        }
    }

    #[test]
    fn a_flipped_chest_has_its_spots_mirrored() {
        let (world, i, on, _, _) = chest_scene(false);
        let (_, _, on_f, _, _) = chest_scene(true);
        let g = |s: &State| {
            let c = canvas(&world, i, s, 12.0);
            cells(&c).filter(|&(x, y)| c.get(x, y) == pack(GLINT)).collect::<Vec<_>>()
        };
        let (a, b) = (g(&on), g(&on_f));
        let ys = |v: &[(i32, i32)]| v.iter().map(|p| p.1).collect::<Vec<_>>();
        assert_eq!(ys(&a), ys(&b), "same rows");
        assert_ne!(a, b, "a flipped chest's gold is on the other side");
    }
}
