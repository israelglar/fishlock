//! Props are measured from pixels: a backdrop with props against one without. Pieces are put on
//! flat spots found on real fixture screens, so footprints, ground and bezels are the real ones.
use super::*;
use crate::fixtures;
use crate::render::pixel::backdrop::{art_px, build_with, Paint};
use crate::render::pixel::light::Light;
use crate::render::Viewport;
use crate::sim::{new_scene, Boulder, Coral, CoralKind};
use crate::world::World;

const NO_PROPS: Paint = Paint { props: false, stars: false, ..Paint::ALL };
/// Everything but the starfish, which are measured on their own.
const ITEMS: Paint = Paint { stars: false, ..Paint::ALL };
const KINDS: [PieceKind; 4] = [PieceKind::Wreck, PieceKind::Temple, PieceKind::Arch, PieceKind::Chest];
/// Tolerance of every extent check, mm.
const TOL: f64 = 6.0;

struct Rig {
    name: &'static str,
    world: World,
    terrain: Terrain,
}

fn rig(name: &'static str, seed: u64) -> Rig {
    let (m, c) = fixtures::by_name(name).unwrap();
    let world = World::build(&m, &c);
    let terrain = Terrain::new(&world, seed);
    Rig { name, world, terrain }
}

impl Rig {
    /// Centre of a footprint of `w` x `h` mm on screen `s`: shown, no cliff near, gentle ground, room above.
    fn spot(&self, s: usize, w: f64, h: f64) -> Option<f64> {
        let v = self.world.screens[s].visible;
        let (t, mid) = (&self.terrain, v.x + v.w / 2.0);
        let mut k = 0.0;
        while k < v.w / 2.0 - w / 2.0 - 8.0 {
            for x in [mid + k, mid - k] {
                let (x0, x1) = (x - w / 2.0, x + w / 2.0);
                let Some((lo, hi)) = t.ground_range(x0, x1) else { continue };
                let shown = samples(x0 - 8.0, x1 + 8.0).iter().all(|&s| t.shown(s));
                let cliffs = t.cliffs().iter().any(|c| c.x > x0 - 50.0 && c.x < x1 + 50.0);
                let level = (lo + hi) / 2.0;
                if shown && !cliffs && hi - lo < 14.0 && level - h > v.y + 2.0 && level < v.bottom() - 4.0 && t.zone_at(x).is_some_and(|z| !z.deep) {
                    return Some(x);
                }
            }
            k += 5.0;
        }
        None
    }

    /// What a piece takes on screen `s`: its footprint scaled by that screen's art pixel (width, height), mm.
    fn foot(&self, s: usize, kind: PieceKind) -> (f64, f64) {
        let (w, h) = kind.footprint();
        let k = self.world.screens[s].art_scale();
        (w * k, h * k)
    }

    /// The terrain with the footprint levelled, as `place_one` leaves it.
    fn level(&self, x: f64, w: f64) -> Terrain {
        let mut t = self.terrain.clone();
        let (lo, hi) = t.ground_range(x - w / 2.0, x + w / 2.0).unwrap();
        t.flatten(x - w / 2.0, x + w / 2.0, (lo + hi) / 2.0, &[]);
        t
    }
}

struct Shot {
    canvas: Canvas,
    frame: Frame,
}

fn shot(rig: &Rig, terrain: &Terrain, s: usize, scene: &Scene, paint: Paint) -> Shot {
    let vp = Viewport::new(&rig.world.screens[s], rig.world.screens[s].px.w, rig.world.screens[s].px.h);
    let art = art_px(&vp);
    let canvas = build_with(terrain, scene, 7, &vp, art, &Light::at(12.0), paint);
    Shot { canvas, frame: Frame::new(terrain, 7, &vp, art).unwrap() }
}

/// Cells whose colour differs between two canvases (starfish included: use `diff_at` to look at one item).
fn diff_cells(a: &Canvas, b: &Canvas) -> Vec<(i32, i32)> {
    let mut v = Vec::new();
    for cy in 0..a.h {
        for cx in 0..a.w {
            if a.get(cx, cy) != b.get(cx, cy) {
                v.push((cx, cy));
            }
        }
    }
    v
}

/// The differing cells within 25 mm of `x` plus half the item's width: starfish elsewhere do not count.
fn diff_at(with: &Shot, without: &Shot, x: f64, half: f64) -> Vec<(i32, i32)> {
    let f = &with.frame;
    diff_cells(&with.canvas, &without.canvas).into_iter().filter(|&(cx, _)| (f.col_x(cx) - x).abs() <= half + 25.0).collect()
}

fn piece_scene(kind: PieceKind, x: f64, flip: bool, seed: u64) -> Scene {
    Scene { pieces: vec![Piece { kind, x, flip, seed, scale: 1.0 }], ..Scene::default() }
}

/// (left, right, top) of the drawn cells in mm; top is the y of the highest cell's upper edge.
fn extent_mm(f: &Frame, cells: &[(i32, i32)]) -> (f64, f64, f64) {
    let l = cells.iter().map(|c| c.0).min().unwrap();
    let r = cells.iter().map(|c| c.0).max().unwrap();
    let t = cells.iter().map(|c| c.1).min().unwrap();
    (f.ox + f64::from(l) * f.kx, f.ox + f64::from(r + 1) * f.kx, f.oy + f64::from(t) * f.ky)
}

/// Every fixture screen a piece of `kind` fits on: (rig, screen).
fn fits(kind: PieceKind, seed: u64) -> Vec<(Rig, usize, f64)> {
    let mut out = Vec::new();
    for name in ["docked", "wide-right", "mobile", "row3", "wide-left", "tiny", "lowres"] {
        let r = rig(name, seed);
        for s in 0..r.world.screens.len() {
            if r.world.screens[s].mirror {
                continue;
            }
            let (w, h) = r.foot(s, kind);
            if let Some(x) = r.spot(s, w, h) {
                out.push((r.clone_rig(), s, x));
            }
        }
    }
    out
}

impl Rig {
    fn clone_rig(&self) -> Rig {
        Rig { name: self.name, world: self.world.clone(), terrain: self.terrain.clone() }
    }
}

#[test]
fn every_piece_fits_its_footprint_and_fills_it_on_every_screen() {
    for kind in KINDS {
        let mut screens = std::collections::BTreeSet::new();
        for seed in [1u64, 2, 3] {
            for (r, s, x) in fits(kind, seed) {
                let (w, h) = r.foot(s, kind);
                let t = r.level(x, w);
                for flip in [false, true] {
                    for pseed in [11u64, 0xDEAD_BEEF, 77_777 + seed] {
                        let sc = piece_scene(kind, x, flip, pseed);
                        let (with, without) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, NO_PROPS));
                        let cells = diff_at(&with, &without, x, w / 2.0);
                        assert!(!cells.is_empty(), "{kind:?} on {}[{s}] drew nothing", r.name);
                        let f = &with.frame;
                        let (l, rt, top) = extent_mm(f, &cells);
                        let ground = t.ground(x);
                        let ctx = format!("{kind:?} {}[{s}] seed {seed} flip {flip} pseed {pseed}: l {:.1} r {:.1} top {:.1}", r.name, l - x, rt - x, ground - top);
                        assert!(l >= x - w / 2.0 - TOL && rt <= x + w / 2.0 + TOL, "{ctx}: wider than {w} mm");
                        assert!(ground - top <= h + TOL, "{ctx}: taller than {h} mm");
                        // The mockup's chest is smaller than the footprint reserved for it.
                        let fill = if kind == PieceKind::Chest { 0.65 } else { 0.85 };
                        assert!(rt - l >= fill * w, "{ctx}: fills only {:.0}% of the width", 100.0 * (rt - l) / w);
                        assert!(ground - top >= fill * h, "{ctx}: fills only {:.0}% of the height", 100.0 * (ground - top) / h);
                        // Centred on the footprint.
                        assert!(((l + rt) / 2.0 - x).abs() <= TOL, "{ctx}: off centre by {:.1}", (l + rt) / 2.0 - x);
                    }
                }
                screens.insert(format!("{}[{s}]", r.name));
            }
        }
        assert!(screens.len() >= 4, "{kind:?} was only measured on {screens:?}");
    }
}

#[test]
fn pieces_stand_on_the_ground() {
    for kind in KINDS {
        for (r, s, x) in fits(kind, 2) {
            let (w, _) = r.foot(s, kind);
            let t = r.level(x, w);
            for pseed in [3u64, 99] {
                let sc = piece_scene(kind, x, false, pseed);
                let (with, without) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, NO_PROPS));
                let cells = diff_at(&with, &without, x, w / 2.0);
                let lowest = cells.iter().map(|c| c.1).max().unwrap();
                let f = &with.frame;
                let mut anchored = 0;
                for cx in cells.iter().map(|c| c.0).collect::<std::collections::BTreeSet<_>>() {
                    let bottom = cells.iter().filter(|c| c.0 == cx).map(|c| c.1).max().unwrap();
                    if bottom + 3 >= lowest {
                        // The lowest pixels of the piece rest on ground, not in water.
                        assert!(t.solid(f.col_x(cx), f.row_y(bottom + 1)), "{kind:?} {}[{s}] floats at column {cx}, row {bottom}", r.name);
                        anchored += 1;
                    }
                }
                assert!(anchored >= 4, "{kind:?} {}[{s}]: only {anchored} columns touch the ground", r.name);
            }
        }
    }
}

#[test]
fn drawing_twice_gives_the_same_canvas_and_marks_props_near() {
    for kind in KINDS {
        let (r, s, x) = fits(kind, 4).into_iter().next().unwrap();
        let (w, _) = r.foot(s, kind);
        let t = r.level(x, w);
        let sc = piece_scene(kind, x, true, 5);
        let (a, b) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, ITEMS));
        assert!(diff_cells(&a.canvas, &b.canvas).is_empty());
        let without = shot(&r, &t, s, &sc, NO_PROPS);
        for (cx, cy) in diff_at(&a, &without, x, w / 2.0) {
            assert!(a.canvas.is_near(cx, cy), "{kind:?}: prop cell ({cx},{cy}) is not near");
        }
    }
}

#[test]
fn flip_is_an_exact_mirror_about_the_footprint_centre() {
    for kind in KINDS {
        let (r, s, x) = fits(kind, 5).into_iter().next().unwrap();
        let (w, _) = r.foot(s, kind);
        let t = r.level(x, w);
        let (a, b) = (piece_scene(kind, x, false, 21), piece_scene(kind, x, true, 21));
        let (sa, sb) = (shot(&r, &t, s, &a, ITEMS), shot(&r, &t, s, &b, ITEMS));
        let base = shot(&r, &t, s, &a, NO_PROPS);
        let ax = sa.frame.u(x).round() as i32;
        let cells = diff_at(&sa, &base, x, w / 2.0);
        assert!(cells.len() > 100);
        for (cx, cy) in cells {
            assert_eq!(sa.canvas.get(cx, cy), sb.canvas.get(2 * ax - 1 - cx, cy), "{kind:?} cell ({cx},{cy})");
        }
    }
}

#[test]
fn the_arch_passage_is_open_water_at_least_35_cells_wide() {
    for seed in [1u64, 2, 3] {
        for (r, s, x) in fits(PieceKind::Arch, seed) {
            let (w, _) = r.foot(s, PieceKind::Arch);
            let t = r.level(x, w);
            for pseed in [1u64, 2, 3, 4, 5, 6, 7, 8] {
                let sc = piece_scene(PieceKind::Arch, x, pseed % 2 == 0, pseed * 7919);
                let (with, without) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, NO_PROPS));
                let cells = diff_at(&with, &without, x, w / 2.0);
                let drawn: std::collections::BTreeSet<(i32, i32)> = cells.iter().copied().collect();
                let ground = with.frame.first_row(t.ground(x));
                let mut wide_rows = 0;
                for cy in (ground - 80)..ground {
                    // Longest run of undrawn cells with drawn rock on both sides.
                    let xs: Vec<i32> = drawn.iter().filter(|c| c.1 == cy).map(|c| c.0).collect();
                    let best = xs.windows(2).map(|p| p[1] - p[0] - 1).max().unwrap_or(0);
                    if best >= 35 {
                        wide_rows += 1;
                        let at = xs.windows(2).find(|p| p[1] - p[0] - 1 == best).unwrap();
                        for cx in at[0] + 1..at[1] {
                            assert!(!with.canvas.is_near(cx, cy), "{}[{s}] passage cell ({cx},{cy}) is near", r.name);
                        }
                    }
                }
                assert!(wide_rows >= 20, "{}[{s}] pseed {pseed}: passage 35+ wide on only {wide_rows} rows", r.name);
            }
        }
    }
}

fn coral_scene(c: Coral) -> Scene {
    Scene { corals: vec![c], ..Scene::default() }
}

#[test]
fn every_coral_stays_inside_its_bounds() {
    let kinds = [CoralKind::Branch, CoralKind::Brain, CoralKind::Tube, CoralKind::Fan, CoralKind::Table];
    let r = rig("docked", 3);
    let x = r.spot(0, 80.0, 60.0).unwrap();
    let t = r.level(x, 80.0);
    let base = t.ground(x) + 3.0;
    for kind in kinds {
        for seed in 0..24u64 {
            let size = match kind {
                CoralKind::Branch => 6.0 + (seed % 4) as f64,
                CoralKind::Brain => 6.0 + (seed % 5) as f64,
                CoralKind::Tube => 5.0 * (3 + seed % 3) as f64,
                CoralKind::Fan => 15.0 + (seed % 5) as f64,
                CoralKind::Table => 14.0 + (seed % 3) as f64,
            } * PX;
            let hw0 = 30.0;
            let c = Coral { kind, x, base_y: base, size, palette: (seed % 6) as u8, seed: seed * 0x9E37_79B9 + 1, glows: false };
            let sc = coral_scene(c);
            let (with, without) = (shot(&r, &t, 0, &sc, ITEMS), shot(&r, &t, 0, &sc, NO_PROPS));
            let cells = diff_at(&with, &without, x, hw0);
            assert!(cells.len() > 20, "{kind:?} seed {seed} drew {} cells", cells.len());
            let (l, rt, top) = extent_mm(&with.frame, &cells);
            let b = c.bounds();
            // One art pixel of slack: the anchor is rounded to a cell.
            assert!(l >= x - b.left - PX && rt <= x + b.right + PX, "{kind:?} seed {seed}: l {:.1} r {:.1} of {b:?}", l - x, rt - x);
            assert!(base - top <= b.up + 2.0 * PX, "{kind:?} seed {seed}: height {:.1} of {b:?}", base - top);
            for &(cx, cy) in &cells {
                assert!(with.canvas.is_near(cx, cy));
            }
        }
    }
}

#[test]
fn a_boulders_top_run_is_its_top_rock_cell_in_each_crown_column() {
    let r = rig("docked", 3);
    let x = r.spot(0, 80.0, 60.0).unwrap();
    let t = r.level(x, 80.0);
    for (i, (rx, ry)) in [(11.0, 8.0), (16.0, 14.0), (22.0, 24.0)].into_iter().enumerate() {
        let b = Boulder { x, rx: rx * PX, ry: ry * PX, seed: 1000 + i as u64 };
        let sc = Scene { boulders: vec![b], ..Scene::default() };
        let Shot { frame: f, .. } = shot(&r, &t, 0, &sc, NO_PROPS);
        let light = Light::at(12.0);
        let mut alone = Canvas::new(f.w, f.h);
        paint(&mut alone, &f, &light, &t, &sc);
        let run = top_run(&f, &t, &b);
        // 0.6 rx each side, in this screen's cells.
        let want = 2 * (0.6 * (b.rx / f.kx).ceil()).floor() as usize + 1;
        assert_eq!(run.len(), want, "boulder {i}");
        assert!(run.windows(2).all(|p| p[1].0 == p[0].0 + 1), "boulder {i}: columns not consecutive");
        for &(cx, cy) in &run {
            assert_ne!(alone.get(cx, cy), 0, "boulder {i}: crown cell ({cx},{cy}) is not drawn");
            assert_eq!(alone.get(cx, cy - 1), 0, "boulder {i}: ({cx},{}) above the crown is drawn", cy - 1);
        }
    }
}

#[test]
fn boulders_fill_their_ellipse_and_stay_inside_it() {
    let r = rig("docked", 3);
    let x = r.spot(0, 80.0, 60.0).unwrap();
    let t = r.level(x, 80.0);
    for (i, (rx, ry)) in [(11.0, 8.0), (16.0, 14.0), (22.0, 24.0)].into_iter().enumerate() {
        let b = Boulder { x, rx: rx * PX, ry: ry * PX, seed: 1000 + i as u64 };
        let sc = Scene { boulders: vec![b], ..Scene::default() };
        let (with, without) = (shot(&r, &t, 0, &sc, ITEMS), shot(&r, &t, 0, &sc, NO_PROPS));
        let cells = diff_at(&with, &without, x, b.rx);
        let by = b.base_y(&t);
        let (l, rt, top) = extent_mm(&with.frame, &cells);
        assert!(l >= x - b.rx - TOL && rt <= x + b.rx + TOL, "boulder {i}: l {:.1} r {:.1}", l - x, rt - x);
        assert!(by - top <= b.ry + TOL && by - top >= 0.85 * b.ry, "boulder {i}: height {:.1} of {:.1}", by - top, b.ry);
        // Everything the placement counts on as inside the silhouette is drawn, down to the sand
        // that may climb 3 rows up the flanks.
        let f = &with.frame;
        let mut held = 0;
        for cy in 0..with.canvas.h {
            for cx in 0..with.canvas.w {
                if b.holds(by, f.col_x(cx), f.row_y(cy)) && cy < f.first_row(t.ground(f.col_x(cx))) - 3 {
                    held += 1;
                    assert_ne!(with.canvas.get(cx, cy), without.canvas.get(cx, cy), "boulder {i}: ({cx},{cy}) inside `holds` is not drawn; by row {} anchor col {} u {:.2}", f.first_row(by), f.u(b.x).floor(), f.u(b.x));
                }
            }
        }
        assert!(held > 30, "boulder {i}: only {held} cells above the sand");
    }
}

/// For each column of a prop from left to right: (lowest cell of it that is not sand, highest
/// sand cell it drew), both as rows below the column's ground row.
fn edges(with: &Shot, without: &Shot, t: &Terrain, x: f64, half: f64) -> Vec<(Option<i32>, Option<i32>)> {
    let (f, light) = (&with.frame, Light::at(12.0));
    let mut cols: std::collections::BTreeMap<i32, (Option<i32>, Option<i32>)> = Default::default();
    for (cx, cy) in diff_at(with, without, x, half) {
        let sand = crate::render::pixel::ground::SAND.iter().any(|&c| {
            let mut one = Canvas::new(1, 1);
            one.put(0, 0, light.lit(hex(c), f.t(f.row_y(cy)), -0.1));
            one.get(0, 0) == with.canvas.get(cx, cy)
        });
        let d = cy - f.first_row(t.ground(f.col_x(cx)));
        let e = cols.entry(cx).or_default();
        if sand {
            e.1 = Some(e.1.map_or(d, |v| v.min(d)));
        } else {
            e.0 = Some(e.0.map_or(d, |v| v.max(d)));
        }
    }
    cols.into_values().collect()
}

/// The lower edge of rock `cols` is sunk and uneven, and sand climbs past the ground line at both ends.
fn assert_buried(cols: &[(Option<i32>, Option<i32>)], what: &str) {
    let rock: Vec<i32> = cols.iter().filter_map(|c| c.0).collect();
    assert!(*rock.iter().max().unwrap() >= 1, "{what}: nothing of the rock lies below the ground line: {rock:?}");
    let (mut run, mut longest) = (1, 1);
    for p in rock.windows(2) {
        run = if p[0] == p[1] { run + 1 } else { 1 };
        longest = longest.max(run);
    }
    assert!(longest <= 1 + rock.len() / 2, "{what}: a straight lower edge of {longest} in {} columns: {rock:?}", rock.len());
    let (l, r) = cols.split_at(cols.len() / 2);
    for side in [l, r] {
        assert!(side.iter().any(|c| c.1.is_some_and(|d| d < 0)), "{what}: no sand climbs one side: {cols:?}");
    }
}

#[test]
fn boulders_are_buried_in_the_sand() {
    for name in ["docked", "row3"] {
        for seed in 1..=8u64 {
            let (m, c) = fixtures::by_name(name).unwrap();
            let world = World::build(&m, &c);
            let st = new_scene(&world, seed, 0);
            let r = Rig { name, world, terrain: (*st.terrain).clone() };
            for b in &st.scene.boulders {
                let s = r.world.screens.iter().position(|s| s.visible.contains_x(b.x) && (s.visible.bottom() - r.terrain.ground(b.x)).abs() < 50.0).unwrap();
                let sc = Scene { boulders: vec![*b], ..Scene::default() };
                let (with, without) = (shot(&r, &r.terrain, s, &sc, ITEMS), shot(&r, &r.terrain, s, &sc, NO_PROPS));
                assert_buried(&edges(&with, &without, &r.terrain, b.x, b.rx), &format!("{name} seed {seed} {b:?}"));
            }
        }
    }
}

#[test]
fn the_arch_is_a_leaning_rock_with_buried_feet_and_not_a_gate() {
    let (r, s, x) = fits(PieceKind::Arch, 2).into_iter().next().unwrap();
    let (w, _) = r.foot(s, PieceKind::Arch);
    let t = r.level(x, w);
    let mut ratio = 0.0;
    for pseed in (1..=12u64).map(|k| k * 7919) {
        let sc = piece_scene(PieceKind::Arch, x, false, pseed);
        let (with, without) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, NO_PROPS));
        let f = &with.frame;
        let (ax, ground) = (f.u(x).round() as i32, f.first_row(t.ground(x)));
        let cells: std::collections::BTreeSet<(i32, i32)> = diff_at(&with, &without, x, w / 2.0).into_iter().map(|(cx, cy)| (cx - ax, ground - cy)).collect();
        // Widths of the two pillars over the lower half, from the runs of rock on each row.
        let pillar = |h: i32, left: bool| (-60..60).filter(|&c| cells.contains(&(c, h)) && (c < 5) == left).count() as f64;
        let mean = |left: bool| (12..32).map(|h| pillar(h, left)).sum::<f64>() / 20.0;
        ratio += mean(true) / mean(false) / 12.0;
        assert!(mean(true) >= 1.25 * mean(false), "pseed {pseed}: pillars {:.1} and {:.1} px wide", mean(true), mean(false));
        // The heavy one leans over the opening.
        let outer = |h: i32| (-60..0).find(|&c| cells.contains(&(c, h))).unwrap();
        assert!(outer(50) - outer(8) >= 6, "pseed {pseed}: outer edge goes from {} to {}", outer(8), outer(50));
        // Broken skyline: the top of the bridge changes by many rows and has no long flat.
        let top: Vec<i32> = (-30..36).map(|c| (0..80).rev().find(|&h| cells.contains(&(c, h))).unwrap()).collect();
        assert!(top.iter().max().unwrap() - top.iter().min().unwrap() >= 12, "pseed {pseed}: skyline {top:?}");
        // Each foot on its own.
        let cols = edges(&with, &without, &t, x, w / 2.0);
        let all = cols.len();
        assert_buried(&cols[..all / 2], &format!("heavy foot, pseed {pseed}"));
        assert_buried(&cols[all * 3 / 5..], &format!("slim foot, pseed {pseed}"));
    }
    assert!(ratio >= 1.5, "the heavy pillar is only {ratio:.2} times the slim one on average");
}

#[test]
fn the_chest_is_the_mockups() {
    let (r, s, x) = fits(PieceKind::Chest, 2).into_iter().next().unwrap();
    let (w, _) = r.foot(s, PieceKind::Chest);
    let t = r.level(x, w);
    let sc = piece_scene(PieceKind::Chest, x, false, 5);
    let (with, without) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, NO_PROPS));
    let f = &with.frame;
    let (x0, base) = (f.u(x).round() as i32 - 8, f.first_row(t.ground(x)) + SINK);
    let cells: std::collections::BTreeSet<(i32, i32)> = diff_at(&with, &without, x, w / 2.0).into_iter().map(|(cx, cy)| (cx - x0, base - cy)).collect();
    // The mockup's `chest(x, y)`, cell by cell: (column, rows above the base).
    let mut want = std::collections::BTreeSet::new();
    for k in 0..22i32 {
        want.extend((0..11).map(|j| (k, j)));
        let kf = f64::from(k);
        if (1..21).contains(&k) {
            let heap = 3 + (2.0 * (kf * 1.1).sin() + h2(kf, 2.0) * 2.0 + 0.5).floor() as i32;
            want.extend((0..heap).map(|j| (k, 11 + j)));
        }
        let tilt = ((21.0 - kf) * -0.15 + 0.5).floor() as i32;
        want.extend((0..7).filter(|&j| !(j > 4 && !(2..=19).contains(&k))).map(|j| (k - 5, 19 + j + tilt)));
    }
    assert_eq!(cells, want);
}

#[test]
fn no_prop_is_cut_by_the_edge_of_its_screen() {
    // Pieces, boulders and corals are drawn in whole art pixels: where those are coarse they are
    // bigger than their mm, so the placement keeps the room. To see what a screen would cut, draw
    // on a canvas with a margin on three sides (the same pixel size) and look for props in it.
    let (mut props, mut cut) = (0usize, Vec::new());
    for name in fixtures::scene_worlds() {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        for seed in 1..=8u64 {
            let st = new_scene(&world, seed, 0);
            for (i, s) in world.screens.iter().enumerate().filter(|(_, s)| !s.mirror) {
                let vp = Viewport::new(s, s.px.w, s.px.h);
                let art = art_px(&vp);
                let margin = 8 * art;
                let mut big = s.clone();
                big.visible = s.visible.grow(f64::from(margin) / vp.ppm_x, f64::from(margin) / vp.ppm_x, f64::from(margin) / vp.ppm_y, 0.0);
                let bvp = Viewport::new(&big, s.px.w + 2 * margin, s.px.h + margin);
                assert_eq!(art_px(&bvp), art, "{name}: the margin changed the pixel size");
                let with = build_with(&st.terrain, &st.scene, st.scene_seed, &bvp, art, &Light::at(12.0), ITEMS);
                let without = build_with(&st.terrain, &st.scene, st.scene_seed, &bvp, art, &Light::at(12.0), NO_PROPS);
                let cells = diff_cells(&with, &without);
                props += cells.len();
                // One art pixel of slack: the anchor is rounded to a cell and a sprite may overhang its
                // footprint by one, which is not what the scaling is about (that is 3 to 8 mm).
                let (edge, right) = (margin / art - 1, margin / art + (s.px.w + art - 1) / art + 1);
                let out = |&&(cx, cy): &&(i32, i32)| cy < edge || cx < edge || cx >= right;
                if let Some(&(cx, cy)) = cells.iter().find(out) {
                    cut.push(format!("{name} seed {seed} screen {i}: drawn cell ({cx},{cy}) outside the screen"));
                }
            }
        }
    }
    assert!(props > 100_000, "{props}");
    assert!(cut.is_empty(), "{} cut: {:?}", cut.len(), &cut[..cut.len().min(5)]);
}

/// Every starfish of a tank, screen by screen: (screen, x, rows below the ground line).
fn all_stars(name: &'static str, seed: u64) -> (Rig, Scene, Vec<(usize, f64, i32)>) {
    let (m, c) = fixtures::by_name(name).unwrap();
    let world = World::build(&m, &c);
    let st = new_scene(&world, seed, 0);
    let r = Rig { name, world, terrain: (*st.terrain).clone() };
    let mut out = Vec::new();
    for s in 0..r.world.screens.len() {
        let vp = Viewport::new(&r.world.screens[s], r.world.screens[s].px.w, r.world.screens[s].px.h);
        let f = Frame::new(&r.terrain, st.scene_seed, &vp, art_px(&vp)).unwrap();
        for (x, rows, _) in starfish(&st.scene, &r.terrain, &f, st.scene_seed) {
            assert!(x - STAR_HALF_MM >= f.ox && x + STAR_HALF_MM <= f.ox + f64::from(f.w) * f.kx, "{name} seed {seed}: star cut by the screen");
            assert!(f.first_row(r.terrain.ground(x)) + rows + 4 < f.h, "{name} seed {seed}: star cut by the bottom edge");
            out.push((s, x, rows));
        }
    }
    (r, (*st.scene).clone(), out)
}

#[test]
fn starfish_lie_on_shown_sand_inside_one_screen() {
    let mut seen = 0;
    for name in ["docked", "wide-right", "row3", "wide-left"] {
        for seed in 1..=6u64 {
            let (r, scene, stars) = all_stars(name, seed);
            for (_, x, rows) in stars {
                seen += 1;
                assert!(r.terrain.shown(x));
                assert!((4..=13).contains(&rows));
                assert!(!r.terrain.rocky(x, r.terrain.ground(x) + f64::from(rows) * PX), "{name} seed {seed}: star on rock at {x}");
                assert!(scene.pieces.iter().all(|p| (p.x - x).abs() > p.footprint().0 / 2.0));
                assert!(scene.clusters.iter().all(|c| x < c.0 || x > c.1), "{name} seed {seed}: star under a reef");
            }
        }
    }
    assert!(seen > 10, "only {seen} starfish in all scenes");
}

#[test]
fn starfish_are_few_apart_and_at_different_depths() {
    let mut depths = std::collections::BTreeSet::new();
    for name in fixtures::scene_worlds() {
        for seed in 1..=30u64 {
            let (_, _, stars) = all_stars(name, seed);
            for (i, a) in stars.iter().enumerate() {
                depths.insert(a.2);
                // Screens that share no floor (the laptop under a monitor) have their own sand.
                let near: Vec<f64> = stars.iter().enumerate().filter(|(k, b)| *k != i && b.0 == a.0).map(|(_, b)| (b.1 - a.1).abs()).collect();
                assert!(near.iter().all(|&d| d >= 40.0), "{name} seed {seed}: stars {stars:?} pile up");
                assert!(stars.iter().filter(|b| b.0 == a.0 && b.1 >= a.1 && b.1 < a.1 + 300.0).count() <= 2, "{name} seed {seed}: more than 2 stars in 300 mm: {stars:?}");
            }
        }
    }
    assert!(depths.len() >= 6, "stars all lie at the same depth: {depths:?}");
}

#[test]
fn whole_scenes_draw_without_panic_and_leave_the_rest_alone() {
    for name in fixtures::scene_worlds() {
        let (m, c) = fixtures::by_name(name).unwrap();
        let world = World::build(&m, &c);
        for seed in 1..=3u64 {
            let st = new_scene(&world, seed, 0);
            for s in world.screens.iter() {
                let vp = Viewport::new(s, s.px.w, s.px.h);
                let art = art_px(&vp);
                let a = build_with(&st.terrain, &st.scene, st.scene_seed, &vp, art, &Light::at(18.5), Paint::ALL);
                let b = build_with(&st.terrain, &st.scene, st.scene_seed, &vp, art, &Light::at(18.5), Paint::ALL);
                assert!(diff_cells(&a, &b).is_empty(), "{name} seed {seed}");
            }
        }
    }
}

/// The temple's tall part (above the broken column's 31 art rows) lies where `standing_span` says,
/// flipped or not: the plants keep clear of that range, so it must be the drawn one. On a fine
/// screen the sprite is drawn up to 7% smaller than the span reserved (see `Screen::art_scale`).
#[test]
fn the_temples_standing_part_is_where_the_scene_says() {
    let mut measured = 0;
    for seed in [1u64, 2, 3] {
        for (r, s, x) in fits(PieceKind::Temple, seed) {
            let (w, _) = r.foot(s, PieceKind::Temple);
            let t = r.level(x, w);
            let scale = r.world.screens[s].art_scale();
            for flip in [false, true] {
                let sc = Scene { pieces: vec![Piece { kind: PieceKind::Temple, x, flip, seed: 5, scale }], ..Scene::default() };
                let (with, without) = (shot(&r, &t, s, &sc, ITEMS), shot(&r, &t, s, &sc, NO_PROPS));
                let ground = t.ground(x);
                let tall: Vec<(i32, i32)> = diff_at(&with, &without, x, w / 2.0).into_iter().filter(|&(_, cy)| ground - with.frame.row_y(cy) > 40.0 * 1.5 * scale).collect();
                assert!(!tall.is_empty());
                let (l, rt, _) = extent_mm(&with.frame, &tall);
                let (a, b) = sc.pieces[0].standing_span().unwrap();
                let ctx = format!("{}[{s}] seed {seed} flip {flip}: drawn {l:.1}..{rt:.1}, said {a:.1}..{b:.1}", r.name);
                assert!(l >= a - 2.0 && rt <= b + 2.0, "{ctx}: drawn outside the span");
                assert!(rt - l >= 0.9 * (b - a), "{ctx}: the span is wider than what is drawn");
                measured += 1;
            }
        }
    }
    assert!(measured >= 8, "{measured}");
}

/// One piece alone on a blank canvas, with what is needed to ask about its cells.
struct Solo {
    canvas: Canvas,
    f: Frame,
    light: Light,
    piece: Piece,
    anchor: (i32, i32),
}

impl Solo {
    fn new(kind: PieceKind, flip: bool, seed: u64) -> Solo {
        let (r, s, x) = fits(kind, 2).into_iter().next().unwrap();
        let (w, _) = r.foot(s, kind);
        let t = r.level(x, w);
        let Shot { canvas, frame: f } = shot(&r, &t, s, &Scene::default(), NO_PROPS);
        let (light, piece) = (Light::at(12.0), Piece { kind, x, flip, seed, scale: 1.0 });
        let mut canvas = Canvas::new(canvas.w, canvas.h);
        piece_fn(&mut canvas, &f, &light, &t, &piece);
        let anchor = anchor(&f, &t, &piece);
        Solo { canvas, f, light, piece, anchor }
    }

    /// The canvas cell of a local cell.
    fn cell(&self, c: (i32, i32)) -> (i32, i32) {
        place(self.anchor.0, self.anchor.1, self.piece.flip, c)
    }

    fn drawn(&self, c: (i32, i32)) -> bool {
        let (x, y) = self.cell(c);
        self.canvas.get(x, y) != 0
    }

    /// Is the local cell drawn in `colour` as the pen lights it?
    fn drawn_as(&self, c: (i32, i32), colour: u32) -> bool {
        let (x, y) = self.cell(c);
        self.canvas.get(x, y) == crate::render::pixel::light::pack(self.light.lit(hex(colour), self.f.t(self.f.row_y(y)), 0.0))
    }

    fn on_canvas(&self, c: (i32, i32)) -> bool {
        let (x, y) = self.cell(c);
        x >= 0 && y >= 0 && x < self.canvas.w && y < self.canvas.h
    }
}

use super::piece as piece_fn;

#[test]
fn the_temples_doorway_is_open_between_the_columns() {
    for flip in [false, true] {
        let solo = Solo::new(PieceKind::Temple, flip, 5);
        let door = temple::doorway();
        assert!(door.iter().all(|&c| solo.on_canvas(c)));
        assert!(door.iter().all(|&c| !solo.drawn(c)), "flip {flip}: a doorway cell is drawn");
        for y in -69..=-2 {
            let near = |lo: i32, hi: i32| (lo..=hi).any(|x| solo.drawn((x, y)));
            assert!(near(-46, -44) && near(-23, -21), "flip {flip}: row {y} has no shaft beside the doorway");
        }
    }
}

#[test]
fn the_wrecks_porthole_cells_are_lit_glass() {
    for flip in [false, true] {
        let solo = Solo::new(PieceKind::Wreck, flip, 5);
        let holes = wreck::portholes();
        let some = holes.iter().filter(|h| !h.is_empty()).count();
        assert!(some >= 3, "flip {flip}: only {some} portholes have cells");
        for c in holes.iter().flatten().filter(|&&c| solo.on_canvas(c)) {
            assert!(solo.drawn_as(*c, WOOD[0]), "flip {flip}: {c:?} is not glass");
        }
    }
}

#[test]
fn the_chests_closed_lid_is_the_lid_that_is_drawn() {
    for flip in [false, true] {
        let solo = Solo::new(PieceKind::Chest, flip, 5);
        let mut cells = std::collections::BTreeMap::new();
        chest::lid(0, &mut |x, y, c| {
            cells.insert((x, y), c);
        });
        assert!(cells.len() > 100);
        // The lid is drawn last: its cells have exactly its colours.
        for (&c, &colour) in &cells {
            assert!(solo.drawn_as(c, colour), "flip {flip}: {c:?}");
        }
        // Raised by two rows, the same cells shift up.
        let mut up = std::collections::BTreeMap::new();
        chest::lid(2, &mut |x, y, c| {
            up.insert((x, y), c);
        });
        assert_eq!(cells.iter().map(|(&(x, y), &c)| ((x, y - 2), c)).collect::<std::collections::BTreeMap<_, _>>(), up);
    }
}

#[test]
fn the_arch_moss_cells_are_drawn_in_moss() {
    use crate::render::pixel::ground::MOSS;
    for seed in 0..20u64 {
        let cells = arch::moss(seed);
        assert!(cells.len() >= 30, "seed {seed}: {} moss cells", cells.len());
        let solo = Solo::new(PieceKind::Arch, seed % 2 == 1, seed);
        let on: Vec<_> = cells.iter().filter(|&&c| solo.on_canvas(c)).collect();
        let bad = on.iter().filter(|&&&c| !MOSS.iter().any(|&m| solo.drawn_as(c, m))).count();
        // Sand and loose stones drawn after the rock may cover the cells at the very foot.
        assert!(bad * 50 <= on.len(), "seed {seed}: {bad} of {} moss cells are not moss", on.len());
    }
}
