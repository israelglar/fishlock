use super::*;
use crate::fixtures;
use crate::sim::testkit::{shown_floor, world_of};
use crate::sim::{new_scene, State};
use crate::world::GROUND_MM;
use std::sync::OnceLock;

const SEEDS: u64 = 50;

struct Case {
    name: &'static str,
    seed: u64,
    world: World,
    state: State,
}

/// Every scene world over `SEEDS` seeds, built once for all the tests.
fn cases() -> &'static [Case] {
    static CASES: OnceLock<Vec<Case>> = OnceLock::new();
    CASES.get_or_init(|| {
        let mut v = Vec::new();
        for name in fixtures::scene_worlds() {
            let world = world_of(name);
            for seed in 0..SEEDS {
                v.push(Case { name, seed, state: new_scene(&world, seed, 0), world: world.clone() });
            }
        }
        v
    })
}

fn of<'a>(c: &'a Case, kinds: &'a [PlantKind]) -> impl Iterator<Item = &'a Plant> {
    c.state.plants.iter().filter(move |p| kinds.contains(&p.kind))
}

const KELPS: [PlantKind; 2] = [PlantKind::Kelp, PlantKind::GiantKelp];

fn foot(k: PlantKind) -> f64 {
    match k {
        PlantKind::Kelp | PlantKind::GiantKelp => 15.0,
        PlantKind::Broad => 30.0,
        PlantKind::Tuft => 12.0,
    }
}

/// x-ranges plants must keep their footprint out of, written from the scene's public lists.
fn no_go(c: &Case) -> Vec<(f64, f64, &'static str)> {
    let sc = &c.state.scene;
    let mut v = Vec::new();
    for p in &sc.pieces {
        let (w, _) = p.footprint();
        if p.kind == crate::sim::PieceKind::Chest {
            v.push((p.x - w / 2.0, p.x + w / 2.0, "chest"));
        } else {
            v.push((p.x - w / 4.0, p.x + w / 4.0, "piece centre"));
        }
    }
    v.extend(sc.anemones.iter().map(|&a| (a - 14.0, a + 14.0, "anemone")));
    v.extend(sc.crab.map(|(a, b)| (a, b, "crab")));
    if let (Some(lo), Some(hi)) = (sc.eels.iter().cloned().reduce(f64::min), sc.eels.iter().cloned().reduce(f64::max)) {
        v.push((lo, hi, "eels"));
    }
    v
}

/// Highest visible edge over `x`, from the world alone.
fn col_top(w: &World, x: f64) -> f64 {
    w.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(x)).map(|s| s.visible.y).fold(f64::INFINITY, f64::min).max(w.surface)
}

fn shown_mm(w: &World) -> f64 {
    w.screens.iter().filter(|s| !s.mirror).map(|s| s.visible.w).sum()
}

#[test]
fn counts_follow_the_shown_width() {
    let (mut broad, mut big) = (0usize, 0usize);
    for c in cases() {
        // A short floor holds fewer: a laptop that owns less than it shows, stacked screens, or
        // pieces and animals that leave under 40% of it free (plants fit in the gaps there).
        let ng = no_go(c);
        let floor = shown_floor(&c.world, &c.state.terrain);
        let free = floor.iter().filter(|&&x| !ng.iter().any(|r| x > r.0 && x < r.1)).count() as f64;
        let room = shown_mm(&c.world).min(floor.len() as f64).min(2.5 * free);
        let n_big = of(c, &[PlantKind::Kelp, PlantKind::GiantKelp, PlantKind::Broad]).count() as f64;
        let n_tuft = of(c, &[PlantKind::Tuft]).count() as f64;
        for (what, n, per) in [("kelp+broad", n_big, 70.0), ("tufts", n_tuft, 45.0)] {
            let e = room / per;
            assert!(n >= (0.8 * e).floor() && n <= (1.2 * e).ceil(), "{} seed {}: {what} {n} for room {room:.0} (expect {e:.1})", c.name, c.seed);
        }
        if c.name == "docked" {
            big += n_big as usize;
            broad += of(c, &[PlantKind::Broad]).count();
        }
    }
    let share = broad as f64 / big as f64;
    assert!((0.2..=0.4).contains(&share), "broad share {share:.2}");
}

#[test]
fn nothing_stands_in_the_way() {
    let mut checked = 0;
    for c in cases() {
        let ng = no_go(c);
        for p in &c.state.plants {
            let f = foot(p.kind);
            if let Some(r) = ng.iter().find(|r| r.0 < p.x + f / 2.0 && r.1 > p.x - f / 2.0) {
                panic!("{} seed {}: {:?} at {:.1} over {} {:.1}..{:.1}", c.name, c.seed, p.kind, p.x, r.2, r.0, r.1);
            }
            checked += 1;
        }
    }
    assert!(checked > 5000, "{checked}");
}

/// A temple's columns and an arch's legs are what the player came to see: kelp, giant kelp and
/// broad-leaf stand outside the temple's standing part (stem at least 12 mm from it, leaves
/// reach 18-20 mm sideways) and on an arch only at the very edge of its footprint. Tufts may
/// stand at their feet.
#[test]
fn kelp_leaves_the_temple_columns_and_the_arch_legs_in_view() {
    let (mut temples, mut arches, mut near_temple, mut near_arch) = (0, 0, 0, 0);
    for c in cases() {
        for piece in &c.state.scene.pieces {
            let (a, b) = piece.span();
            let standing = piece.standing_span();
            temples += standing.is_some() as usize;
            arches += (piece.kind == crate::sim::PieceKind::Arch) as usize;
            for p in of(c, &[PlantKind::Kelp, PlantKind::GiantKelp, PlantKind::Broad]) {
                let clear = if p.kind == PlantKind::Broad { 15.0 } else { 12.0 };
                if let Some((sa, sb)) = standing {
                    assert!(p.x <= sa - clear || p.x >= sb + clear, "{} seed {}: {:?} at {:.1} within {clear} of the columns {sa:.1}..{sb:.1}", c.name, c.seed, p.kind, p.x);
                    near_temple += (p.x > sa - 40.0 && p.x < sb + 40.0) as usize;
                }
                if piece.kind == crate::sim::PieceKind::Arch {
                    assert!(!(p.x > a + 8.0 && p.x < b - 8.0), "{} seed {}: {:?} at {:.1} stands on the arch {a:.1}..{b:.1}", c.name, c.seed, p.kind, p.x);
                    near_arch += (p.x > a - 40.0 && p.x < b + 40.0) as usize;
                }
            }
        }
    }
    // The rule is not vacuous: there were temples and arches, and plants grew beside them.
    assert!(temples > 20 && arches > 20 && near_temple > 20 && near_arch > 20, "{temples} {arches} {near_temple} {near_arch}");
}

#[test]
fn roots_are_on_shown_ground_and_exact() {
    for c in cases() {
        for p in &c.state.plants {
            let t = &c.state.terrain;
            assert!(t.shown(p.x), "{} seed {}: {:?} at {:.1} not on shown ground", c.name, c.seed, p.kind, p.x);
            assert_eq!(p.base_y, t.ground(p.x), "{} seed {}", c.name, c.seed);
            // Owned by the screen that shows it.
            let owner = c.world.screens.iter().filter(|s| !s.mirror).any(|s| s.visible.contains_x(p.x) && (c.world.floor(p.x) - (s.visible.bottom() - GROUND_MM)).abs() < 1e-6);
            assert!(owner, "{} seed {}: {:.1} is no screen's own floor", c.name, c.seed, p.x);
        }
    }
}

#[test]
fn no_stem_stands_in_rock() {
    for c in cases() {
        let t = &c.state.terrain;
        for p in &c.state.plants {
            let up = if p.kind == PlantKind::GiantKelp { p.height } else if p.kind == PlantKind::Kelp { 25.0 } else { 20.0 };
            let mut d = 0.5;
            while d <= up {
                let y = p.base_y - d;
                // A giant sways 3 mm at the root and 25 at the tip.
                let w = if p.kind == PlantKind::GiantKelp { 3.0 + 22.0 * (d / p.height).powi(2) } else { 3.0 };
                for dx in [-w, 0.0, w] {
                    assert!(t.wall(p.x + dx, y).is_none(), "{} seed {}: {:?} at {:.1} has rock {d:.0} mm up, {dx:.0} aside", c.name, c.seed, p.kind, p.x);
                }
                d += 2.0;
            }
        }
    }
}

/// The screen above a giant: its visible x-range holds the root and the bottom is over it.
fn above<'a>(c: &'a Case, p: &Plant) -> Vec<&'a Screen> {
    c.world.screens.iter().filter(|s| !s.mirror && s.visible.contains_x(p.x) && s.visible.bottom() < p.base_y - 50.0).collect()
}

#[test]
fn giant_kelp_only_in_a_deep_zone_under_another_screen() {
    let (mut docked_with, mut docked_stems) = (0, Vec::new());
    for c in cases() {
        let giants: Vec<&Plant> = of(c, &[PlantKind::GiantKelp]).collect();
        for p in &giants {
            assert!(c.state.terrain.zone_at(p.x).is_some_and(|z| z.deep), "{} seed {}: giant at {:.1} not in a deep zone", c.name, c.seed, p.x);
            let top = p.base_y - p.height;
            let ok = above(c, p).iter().any(|s| {
                let k = (s.visible.bottom() - top) / s.visible.h;
                (0.4 - 1e-6..=0.7 + 1e-6).contains(&k)
            });
            assert!(ok, "{} seed {}: giant at {:.1} top {top:.0} is not 40-70% up a screen above", c.name, c.seed, p.x);
        }
        if c.name == "docked" {
            docked_with += usize::from(!giants.is_empty());
            docked_stems.push(giants.len());
        } else if fixtures::ALL.contains(&c.name) {
            assert!(giants.is_empty(), "{} seed {}: giant kelp where only docked has a trench", c.name, c.seed);
        }
    }
    assert!(docked_with * 10 >= SEEDS as usize * 9, "docked has giants in only {docked_with}/{SEEDS}");
    assert!(docked_stems.iter().all(|&n| n <= 6), "{docked_stems:?}");
    // Both sides having room, 4 to 6 is the usual count.
    assert!(docked_stems.iter().filter(|&&n| n >= 4).count() * 10 >= SEEDS as usize * 6, "{docked_stems:?}");
    eprintln!("giants on docked per seed: {docked_stems:?}");
}

#[test]
fn heights_are_in_range_and_the_water_allows_them() {
    for c in cases() {
        for p in &c.state.plants {
            let col = p.base_y - col_top(&c.world, p.x);
            let (lo, hi) = match p.kind {
                PlantKind::Kelp => ((93.0f64).min(0.7 * col), 177.0f64.min(0.7 * col)),
                PlantKind::Broad => ((30.0f64).min(0.7 * col), 51.0f64.min(0.7 * col)),
                PlantKind::Tuft => ((12.0f64).min(0.5 * col), 30.0f64.min(0.5 * col)),
                PlantKind::GiantKelp => (0.0, f64::INFINITY),
            };
            assert!(p.height >= lo - 1e-9 && p.height <= hi + 1e-9, "{} seed {}: {:?} height {:.1} not in {lo:.1}..{hi:.1}", c.name, c.seed, p.kind, p.height);
            if p.kind == PlantKind::Kelp {
                assert!(p.height >= 40.0, "{} seed {}: kelp {:.1}", c.name, c.seed, p.height);
            }
            assert!(p.height.is_finite() && p.base_y - p.height > c.world.surface, "{} seed {}: plant out of the water", c.name, c.seed);
            assert!(p.palette <= 2 && (p.kind == PlantKind::Tuft || p.palette <= 1) && (p.kind != PlantKind::Kelp || p.palette == 0));
        }
    }
}

#[test]
fn roots_keep_apart() {
    for c in cases() {
        let ps = &c.state.plants;
        for (i, a) in ps.iter().enumerate() {
            for b in &ps[i + 1..] {
                let d = (a.x - b.x).abs();
                let is = |k: &[PlantKind]| k.contains(&a.kind) || k.contains(&b.kind);
                let both = |k: &[PlantKind]| k.contains(&a.kind) && k.contains(&b.kind);
                let least = if both(&KELPS) { 14.0 } else if both(&[PlantKind::Broad]) { 40.0 } else if both(&[PlantKind::Tuft]) { 14.0 } else if is(&[PlantKind::Tuft]) { 0.0 } else { 20.0 };
                assert!(d >= least, "{} seed {}: {:?} and {:?} {d:.1} apart", c.name, c.seed, a.kind, b.kind);
            }
        }
    }
}

#[test]
fn every_screen_with_floor_has_plants() {
    let (mut with_floor, mut planted) = (0, 0);
    for c in cases() {
        let floor = shown_floor(&c.world, &c.state.terrain);
        let mut all = true;
        let mut any_floor = false;
        for s in c.world.screens.iter().filter(|s| !s.mirror) {
            let own = |x: f64| s.visible.contains_x(x) && (c.world.floor(x) - (s.visible.bottom() - GROUND_MM)).abs() < 1e-6;
            // "Has floor": 40 mm or more of its own shown floor.
            if floor.iter().filter(|&&x| own(x)).count() >= 40 {
                any_floor = true;
                all &= c.state.plants.iter().any(|p| own(p.x));
            }
        }
        if any_floor {
            with_floor += 1;
            planted += usize::from(all);
        }
    }
    assert!(planted * 100 >= with_floor * 95, "{planted} of {with_floor} scenes plant every screen");
}

/// Longest run of shown floor with no plant, piece, cluster, anemone, eel or crab on it, mm.
fn bare(c: &Case) -> f64 {
    let sc = &c.state.scene;
    let mut taken: Vec<(f64, f64)> = c.state.plants.iter().map(|p| (p.x - foot(p.kind) / 2.0, p.x + foot(p.kind) / 2.0)).collect();
    taken.extend(sc.pieces.iter().map(|p| (p.x - p.footprint().0 / 2.0, p.x + p.footprint().0 / 2.0)));
    taken.extend(sc.clusters.iter().copied());
    taken.extend(sc.anemones.iter().map(|&a| (a - 12.5, a + 12.5)));
    taken.extend(sc.crab);
    if let (Some(lo), Some(hi)) = (sc.eels.iter().cloned().reduce(f64::min), sc.eels.iter().cloned().reduce(f64::max)) {
        taken.push((lo, hi));
    }
    let (mut best, mut run, mut last) = (0.0f64, 0.0f64, f64::NEG_INFINITY);
    for x in shown_floor(&c.world, &c.state.terrain) {
        if x - last > 1.5 {
            run = 0.0;
        }
        last = x;
        if taken.iter().any(|r| x >= r.0 && x <= r.1) {
            run = 0.0;
        } else {
            run += 1.0;
            best = best.max(run);
        }
    }
    best
}

#[test]
fn bare_sand_stretches_are_short() {
    for name in ["docked", "wide-only", "row3"] {
        let v: Vec<f64> = cases().iter().filter(|c| c.name == name).map(bare).collect();
        let (max, mean) = (v.iter().cloned().fold(0.0, f64::max), v.iter().sum::<f64>() / v.len() as f64);
        eprintln!("bare stretch {name}: longest {max:.0} mm, mean of longest {mean:.0} mm over {} seeds", v.len());
        assert!(max <= 80.0, "{name}: {max:.0} mm of bare sand");
    }
}

#[test]
fn plants_are_deterministic_and_all_fields_are_hashed() {
    let world = world_of("docked");
    let (a, b) = (new_scene(&world, 7, 0), new_scene(&world, 7, 0));
    assert_eq!(a.hash(), b.hash());
    assert_eq!(a.plants.len(), b.plants.len());
    assert!(a.plants.iter().zip(&b.plants).all(|(p, q)| p.kind == q.kind && p.x == q.x && p.height == q.height && p.seed == q.seed));
    let base = a.hash();
    type Edit = fn(&mut Plant);
    let edits: [Edit; 7] = [
        |p| p.kind = PlantKind::Broad,
        |p| p.x += 1.0,
        |p| p.base_y += 1.0,
        |p| p.height += 1.0,
        |p| p.phase += 1.0,
        |p| p.palette += 1,
        |p| p.seed ^= 1,
    ];
    for (i, edit) in edits.iter().enumerate() {
        let mut s = a.clone();
        edit(&mut s.plants[0]);
        assert_ne!(s.hash(), base, "field {i} is not hashed");
    }
}

#[test]
fn any_world_survives() {
    // Empty, tiny and stacked worlds place something sensible or nothing, never panic.
    let empty = World { screens: Vec::new(), surface: -8.0, x_min: 0.0, x_max: 0.0, source: crate::layout::Source::Auto };
    assert!(new_scene(&empty, 1, 0).plants.is_empty());
    let thin = crate::sim::testkit::sized_world(100.0, 10.0, 400);
    for seed in 0..20 {
        for p in &new_scene(&thin, seed, 0).plants {
            assert!(p.height.is_finite() && p.base_y - p.height > thin.surface);
        }
    }
    let stacked = cases().iter().filter(|c| c.name == "stacked");
    assert!(stacked.clone().all(|c| !c.state.plants.is_empty()));
    assert!(stacked.clone().all(|c| of(c, &[PlantKind::GiantKelp]).next().is_none()));
}

#[test]
fn a_trench_with_no_screen_above_grows_no_giants() {
    let cfg = crate::config::Config::parse(&fixtures::DOCKED_TOML.replace("[740, 460]", "[1300, 460]")).unwrap();
    let world = World::build(&fixtures::docked(), &cfg);
    let t = crate::terrain::Terrain::new(&world, 1);
    assert!(t.zones().iter().any(|z| z.deep), "the laptop must make a trench for this test");
    for seed in 0..SEEDS {
        let s = new_scene(&world, seed, 0);
        assert!(s.plants.iter().all(|p| p.kind != PlantKind::GiantKelp), "seed {seed}: giant with no screen above");
        assert!(!s.plants.is_empty());
    }
}

#[test]
fn giants_stand_towards_the_trench_sides() {
    let (mut seeds, mut near) = (0, 0);
    for c in cases().iter().filter(|c| c.name == "docked") {
        let g: Vec<f64> = of(c, &[PlantKind::GiantKelp]).map(|p| p.x).collect();
        if g.is_empty() {
            continue;
        }
        seeds += 1;
        // Some stem in an outer third of the trench (walls 356 mm apart).
        near += usize::from(g.iter().any(|&x| c.state.terrain.cliffs().iter().any(|w| (x - w.x).abs() <= 120.0)));
    }
    assert!(near * 10 >= seeds * 9, "{near}/{seeds} seeds have giants near a wall");
}

/// The deep zone a plant stands in, when it is a bounded trench: `(x0, width)`.
fn trench(c: &Case, x: f64) -> Option<(f64, f64)> {
    let z = c.state.terrain.zone_at(x).filter(|z| z.deep && z.x0.is_finite() && z.x1.is_finite())?;
    Some((z.x0, z.x1 - z.x0))
}

#[test]
fn the_middle_of_the_trench_has_no_giants_and_little_kelp() {
    let mut seen = 0;
    for c in cases() {
        for p in of(c, &KELPS) {
            let Some((x0, w)) = trench(c, p.x) else { continue };
            let f = (p.x - x0) / w;
            if p.kind == PlantKind::GiantKelp {
                seen += 1;
                assert!(!(0.35..=0.65).contains(&f), "{} seed {}: giant at {:.0}% of the trench", c.name, c.seed, f * 100.0);
            } else {
                assert!(!(1.0 / 3.0..=2.0 / 3.0).contains(&f), "{} seed {}: kelp at {:.0}% of the trench", c.name, c.seed, f * 100.0);
            }
        }
    }
    assert!(seen > 100, "{seen} giants checked");
}

/// Docked and under-seam scenes with giants, and how many stand on both sides of the trench.
#[test]
fn giants_frame_the_trench_from_both_sides() {
    for name in ["docked", "under-seam"] {
        let (mut with, mut both, mut counts) = (0, 0, Vec::new());
        for c in cases().iter().filter(|c| c.name == name) {
            let g: Vec<f64> = of(c, &[PlantKind::GiantKelp]).map(|p| p.x).collect();
            let Some(&x) = g.first() else { continue };
            let Some((x0, w)) = trench(c, x) else { continue };
            let left = g.iter().filter(|&&x| x < x0 + w / 2.0).count();
            with += 1;
            both += usize::from(left > 0 && left < g.len());
            assert!(left <= 3 && g.len() - left <= 3, "{name} seed {}: {left} + {} stems", c.seed, g.len() - left);
            // Stems of a side do not stand like a fence: heights differ and gaps vary.
            for side in [g.iter().filter(|&&x| x < x0 + w / 2.0).collect::<Vec<_>>(), g.iter().filter(|&&x| x >= x0 + w / 2.0).collect()] {
                let hs: Vec<f64> = side.iter().filter_map(|&&x| of(c, &[PlantKind::GiantKelp]).find(|p| p.x == x).map(|p| p.height)).collect();
                for pair in hs.windows(2) {
                    assert!((pair[0] - pair[1]).abs() >= 10.0, "{name} seed {}: neighbouring giants {:.0} and {:.0} mm tall", c.seed, pair[0], pair[1]);
                }
            }
            counts.push(g.len());
        }
        eprintln!("{name}: {both}/{with} scenes with giants on both sides; counts {counts:?}");
        assert!(with >= 40, "{name}: giants in only {with} scenes");
        assert!(both * 100 >= with * 80, "{name}: both sides in only {both}/{with}");
    }
}
