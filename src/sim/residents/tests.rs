//! Picker, placement, timeline and hash tests (spec 7).
use crate::sim::floor_plan::distinct;
use super::place::{self, Ctx, CRAWL_MAX_SECS, CRAWL_REACH, ROOT_CLEAR, SPARE_INSET, SPARE_ROOM, SPOT, SPOT_FAR, SPOT_NEAR, SPOT_VAR, STERN, VENT_CLEAR};
use super::acts::Coat;
use super::*;
use crate::calendar::{days_from_civil, LocalClock, MonthDay, DAY};
use crate::fixtures;
use crate::sim::place::BOW;
use crate::sim::testkit::world_of;
use crate::sim::{new_scene_picked, PieceKind, PlantKind, State, SEGMENT_STEPS, STEP_HZ};

/// A full set of residents with made-up values, every vector non-empty.
fn full() -> Residents {
    let w = |a: u64| Window { start_step: a, end_step: a + 30 };
    let leg = Leg { start_step: 5, end_step: 9, from: V2::new(1.0, 2.0), to: V2::new(3.0, 4.0) };
    Residents {
        flounder: Some(Flounder { spots: vec![10.0, 80.0], moves: vec![Move { start_step: 700, from: 0, to: 1 }] }),
        octopus: Some(Octopus { den: Den::Wreck(0), peeks: vec![w(800)], crawl: Some(Crawl { exit: V2::new(5.0, 6.0), sand_x: 6.5, target_x: 7.0, legs: vec![leg] }) }),
        starfish: Some(Starfish { boulder: 1, from_left: true }),
        seahorses: Some(Seahorses { plant: 2, at: 0.5, turns: vec![w(900)] }),
        lid: Some(Lid { piece: 1, burps: vec![w(1000)] }),
        hermit: Some(Hermit { x0: 100.0, x1: 170.0, legs: vec![leg], spare_x: 108.0, swap: Some(20) }),
        cleaner: Some(Cleaner { boulder: 3, stop: V2::new(8.0, 9.0), host: 4, species: Species::Tang, visits: vec![w(1100)] }),
        baby: Some(BabyPlan { parent: 5, species: Species::Idol, count: 1 }),
        ghost: Some(Ghost { piece: 0, glows: vec![w(1200)] }),
        ring: Some(Ring { vent: 1, rings: vec![w(1300)] }),
    }
}

fn hash_of(r: &Residents) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325;
    r.hash_into(&mut h);
    h
}

/// Spec 7 "Hash": an empty plan writes nothing, and every field of every resident is in the hash.
#[test]
fn the_hash_covers_every_resident_field() {
    let mut h = 7u64;
    Residents::default().hash_into(&mut h);
    assert_eq!(h, 7, "an empty plan must not touch the hash");
    let base = full();
    let h0 = hash_of(&base);
    type Edit = (&'static str, fn(&mut Residents));
    let edits: Vec<Edit> = vec![
        ("flounder", |r| r.flounder = None),
        ("flounder.spots", |r| r.flounder.as_mut().unwrap().spots[0] += 1.0),
        ("flounder.spots.len", |r| r.flounder.as_mut().unwrap().spots.push(1.0)),
        ("flounder.move.start", |r| r.flounder.as_mut().unwrap().moves[0].start_step += 1),
        ("flounder.move.from", |r| r.flounder.as_mut().unwrap().moves[0].from = 2),
        ("flounder.move.to", |r| r.flounder.as_mut().unwrap().moves[0].to = 2),
        ("flounder.moves.len", |r| r.flounder.as_mut().unwrap().moves.clear()),
        ("octopus", |r| r.octopus = None),
        ("octopus.den kind", |r| r.octopus.as_mut().unwrap().den = Den::Chest(0)),
        ("octopus.den index", |r| r.octopus.as_mut().unwrap().den = Den::Wreck(1)),
        ("octopus.peeks", |r| r.octopus.as_mut().unwrap().peeks[0].end_step += 1),
        ("octopus.peeks.len", |r| r.octopus.as_mut().unwrap().peeks.clear()),
        ("octopus.crawl", |r| r.octopus.as_mut().unwrap().crawl = None),
        ("octopus.crawl.exit.x", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().exit.x += 1.0),
        ("octopus.crawl.exit.y", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().exit.y += 1.0),
        ("octopus.crawl.sand_x", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().sand_x += 1.0),
        ("octopus.crawl.target_x", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().target_x += 1.0),
        ("octopus.crawl.leg.start", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].start_step += 1),
        ("octopus.crawl.leg.end", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].end_step += 1),
        ("octopus.crawl.leg.from", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].from.x += 1.0),
        ("octopus.crawl.leg.from.y", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].from.y += 1.0),
        ("octopus.crawl.leg.to", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].to.x += 1.0),
        ("octopus.crawl.leg.to.y", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs[0].to.y += 1.0),
        ("octopus.crawl.legs.len", |r| r.octopus.as_mut().unwrap().crawl.as_mut().unwrap().legs.clear()),
        ("starfish", |r| r.starfish = None),
        ("starfish.boulder", |r| r.starfish.as_mut().unwrap().boulder += 1),
        ("starfish.from_left", |r| r.starfish.as_mut().unwrap().from_left = false),
        ("seahorses", |r| r.seahorses = None),
        ("seahorses.plant", |r| r.seahorses.as_mut().unwrap().plant += 1),
        ("seahorses.at", |r| r.seahorses.as_mut().unwrap().at += 0.01),
        ("seahorses.turns", |r| r.seahorses.as_mut().unwrap().turns[0].start_step += 1),
        ("seahorses.turns.len", |r| r.seahorses.as_mut().unwrap().turns.clear()),
        ("lid", |r| r.lid = None),
        ("lid.piece", |r| r.lid.as_mut().unwrap().piece += 1),
        ("lid.burps", |r| r.lid.as_mut().unwrap().burps[0].start_step += 1),
        ("hermit", |r| r.hermit = None),
        ("hermit.x0", |r| r.hermit.as_mut().unwrap().x0 += 1.0),
        ("hermit.x1", |r| r.hermit.as_mut().unwrap().x1 += 1.0),
        ("hermit.spare_x", |r| r.hermit.as_mut().unwrap().spare_x += 1.0),
        ("hermit.swap", |r| r.hermit.as_mut().unwrap().swap = None),
        ("hermit.swap step", |r| r.hermit.as_mut().unwrap().swap = Some(21)),
        ("hermit.legs", |r| r.hermit.as_mut().unwrap().legs[0].to.x += 1.0),
        ("hermit.legs.len", |r| r.hermit.as_mut().unwrap().legs.clear()),
        ("cleaner", |r| r.cleaner = None),
        ("cleaner.boulder", |r| r.cleaner.as_mut().unwrap().boulder += 1),
        ("cleaner.stop.x", |r| r.cleaner.as_mut().unwrap().stop.x += 1.0),
        ("cleaner.stop.y", |r| r.cleaner.as_mut().unwrap().stop.y += 1.0),
        ("cleaner.host", |r| r.cleaner.as_mut().unwrap().host += 1),
        ("cleaner.species", |r| r.cleaner.as_mut().unwrap().species = Species::Parrot),
        ("cleaner.visits", |r| r.cleaner.as_mut().unwrap().visits[0].start_step += 1),
        ("baby", |r| r.baby = None),
        ("baby.parent", |r| r.baby.as_mut().unwrap().parent += 1),
        ("baby.species", |r| r.baby.as_mut().unwrap().species = Species::Tang),
        ("baby.count", |r| r.baby.as_mut().unwrap().count = 2),
        ("ghost", |r| r.ghost = None),
        ("ghost.piece", |r| r.ghost.as_mut().unwrap().piece += 1),
        ("ghost.glows", |r| r.ghost.as_mut().unwrap().glows[0].end_step += 1),
        ("ring", |r| r.ring = None),
        ("ring.vent", |r| r.ring.as_mut().unwrap().vent += 1),
        ("ring.rings", |r| r.ring.as_mut().unwrap().rings[0].start_step += 1),
    ];
    for (what, edit) in edits {
        let mut r = base.clone();
        edit(&mut r);
        assert_ne!(hash_of(&r), h0, "hash ignores {what}");
    }
    // And through the scene into the state.
    let world = world_of("docked");
    let a = crate::sim::new_scene(&world, 1, 0);
    let mut b = a.clone();
    let mut sc = (*b.scene).clone();
    sc.residents.starfish = Some(Starfish { boulder: 99, from_left: false });
    b.scene = std::sync::Arc::new(sc);
    assert_ne!(a.hash(), b.hash());
}

fn scene(world: &World, seed: u64, picks: &Picks) -> State {
    new_scene_picked(world, seed, 0, None, &LocalClock::none(), picks)
}

fn forced(kinds: &[ResidentKind]) -> Picks {
    Picks { mode: Mode::On, force: kinds.to_vec() }
}

/// The screen that owns and shows every 1 mm column of [x0, x1] (column centres), from the world's and terrain's
/// public API, not from the floor plan the placement uses.
fn one_screen(w: &World, t: &Terrain, x0: f64, x1: f64) -> Option<usize> {
    let owner = |x: f64| {
        w.screens
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.mirror)
            .find(|(_, s)| s.visible.contains_x(x) && (w.floor(x) - (s.visible.bottom() - crate::world::GROUND_MM)).abs() < 1e-6 && t.shown(x))
            .map(|(i, _)| i)
    };
    if x1 - x0 < 1.0 {
        return owner((x0 + x1) / 2.0);
    }
    let first = owner(x0 + 0.5)?;
    let mut x = x0 + 0.5;
    while x < x1 {
        if owner(x) != Some(first) {
            return None;
        }
        x += 1.0;
    }
    Some(first)
}

/// Every x-range a placed resident lives on, with the kind (for messages).
fn ranges(s: &State) -> Vec<(ResidentKind, f64, f64)> {
    let (r, sc) = (&s.scene.residents, &s.scene);
    let mut v = Vec::new();
    if let Some(f) = &r.flounder {
        v.extend(f.spots.iter().map(|&x| (ResidentKind::Flounder, x - SPOT / 2.0, x + SPOT / 2.0)));
        if let (Some(lo), Some(hi)) = (f.spots.iter().copied().reduce(f64::min), f.spots.iter().copied().reduce(f64::max)) {
            v.push((ResidentKind::Flounder, lo, hi));
        }
    }
    if let Some(o) = &r.octopus {
        let i = match o.den {
            Den::Wreck(i) | Den::Chest(i) => i,
        };
        let (a, b) = sc.pieces[i].span();
        v.push((ResidentKind::Octopus, a, b));
        if let Some(c) = &o.crawl {
            let xs = c.legs.iter().flat_map(|l| [l.from.x, l.to.x]);
            let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
            v.push((ResidentKind::Octopus, lo, hi));
        }
    }
    if let Some(st) = &r.starfish {
        let b = sc.boulders[st.boulder];
        v.push((ResidentKind::Starfish, b.x - b.rx, b.x + b.rx));
    }
    if let Some(h) = &r.seahorses {
        let p = &s.plants[h.plant];
        v.push((ResidentKind::Seahorses, p.x, p.x));
    }
    if let Some(l) = &r.lid {
        let (a, b) = sc.pieces[l.piece].span();
        v.push((ResidentKind::Lid, a, b));
    }
    if let Some(h) = &r.hermit {
        v.push((ResidentKind::Hermit, h.x0, h.x1));
    }
    if let Some(c) = &r.cleaner {
        let b = sc.boulders[c.boulder];
        v.push((ResidentKind::Cleaner, b.x - b.rx, b.x + b.rx));
    }
    if let Some(g) = &r.ghost {
        let (a, b) = sc.pieces[g.piece].span();
        v.push((ResidentKind::Ghost, a, b));
    }
    if let Some(g) = &r.ring {
        let x = sc.vents[g.vent];
        v.push((ResidentKind::Ring, x - 6.0, x + 6.0));
    }
    v
}

/// What the picker checks for one scene; returns its kinds.
fn check_scene(name: &str, world: &World, seed: u64) -> Vec<ResidentKind> {
    let s = scene(world, seed, &Picks::default());
    let (res, claims, n) = pick_with_claims(Mode::On, &[], world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
    assert_eq!(res, s.scene.residents, "{name} s{seed}: the scene keeps what pick returns");
    let kinds = res.kinds();
    assert!((2..=3).contains(&n) && kinds.len() <= n, "{name} s{seed}: {kinds:?} of {n}");
    if kinds.len() < n {
        let cx = Ctx::new(world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
        for k in ResidentKind::ALL.into_iter().filter(|&k| !res.has(k)) {
            assert!(place::place(k, &cx, &claims).is_none(), "{name} s{seed}: {k:?} was still eligible with {kinds:?}");
        }
    }
    let chest_den = matches!(res.octopus.as_ref().map(|o| o.den), Some(Den::Chest(_)));
    assert!(!(res.lid.is_some() && chest_den), "{name} s{seed}: the chest is both the lid and the octopus's den");
    for list in [&claims.boulders, &claims.kelps, &claims.vents, &claims.fish] {
        let mut l = list.clone();
        l.sort();
        l.dedup();
        assert_eq!(l.len(), list.len(), "{name} s{seed}: a claim used twice: {claims:?}");
    }
    for (i, a) in claims.floor.iter().enumerate() {
        for b in &claims.floor[i + 1..] {
            assert!(a.1 <= b.0 || b.1 <= a.0, "{name} s{seed}: floor claimed twice: {a:?} {b:?}");
        }
    }
    for (k, a, b) in ranges(&s) {
        assert!(one_screen(world, &s.terrain, a, b).is_some(), "{name} s{seed}: {k:?} {a:.1}..{b:.1} is not on one screen's shown floor");
    }
    assert_eq!(pick(Mode::Off, &[], world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed), Residents::default());
    kinds
}

/// Spec 7 "Picker": every fixture x 200 seeds (about 4 s); docked also gives each kind's share, which must be >= 3%.
#[test]
fn the_picker_follows_the_rules_on_every_fixture() {
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        let mut count = [0usize; 10];
        for seed in 0..200 {
            for k in check_scene(name, &world, seed) {
                count[k as usize] += 1;
            }
        }
        if name == "docked" {
            println!("docked, 200 seeds: {:?}", ResidentKind::ALL.iter().zip(count).collect::<Vec<_>>());
            for (k, c) in ResidentKind::ALL.iter().zip(count) {
                assert!(c >= 6, "{k:?} in only {c} of 200 docked scenes");
            }
        }
    }
}

#[test]
fn forced_kinds_come_first_and_every_holdable_one_is_kept() {
    let world = world_of("docked");
    for seed in 0..20u64 {
        let s = scene(&world, seed, &forced(&ResidentKind::ALL));
        let cx = Ctx::new(&world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
        let pick_of = |force: &[ResidentKind]| pick_with_claims(Mode::On, force, &world, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
        for k in ResidentKind::ALL {
            // Forced alone, a kind is placed exactly when the scene can hold it at all.
            let alone = scene(&world, seed, &forced(&[k]));
            assert_eq!(alone.scene.residents.has(k), place::place(k, &cx, &Claims::default()).is_some(), "seed {seed}: {k:?} alone");
            // And the picker still fills the scene up to its n, unless nothing else fits.
            let (one, claims, n) = pick_of(&[k]);
            assert_eq!(one, alone.scene.residents, "seed {seed}: {k:?}");
            if one.kinds().len() != n {
                for o in ResidentKind::ALL.into_iter().filter(|&o| !one.has(o)) {
                    assert!(place::place(o, &cx, &claims).is_none(), "seed {seed}: {k:?} forced, {:?} of {n}, but {o:?} still fits", one.kinds());
                }
            }
        }
        // Forcing all: a kind left out could not be placed against what the others took.
        let (all, claims, _) = pick_of(&ResidentKind::ALL);
        assert_eq!(all, s.scene.residents, "seed {seed}");
        for k in ResidentKind::ALL.into_iter().filter(|&k| !all.has(k)) {
            assert!(place::place(k, &cx, &claims).is_none(), "seed {seed}: forced {k:?} left out but still fits with {:?}", all.kinds());
        }
        assert!(all.kinds().len() >= 3, "seed {seed}: {:?}", all.kinds());
    }
}

#[test]
fn residents_do_not_depend_on_the_date() {
    let at = |y, m, d, h: i64, mi: i64| LocalClock::at(days_from_civil(y, m, d) * DAY + h * 3600 + mi * 60);
    let clocks = [at(2026, 12, 24, 22, 0), at(2026, 6, 15, 11, 11), at(2026, 3, 14, 12, 0).with_birthdays(vec![MonthDay { m: 3, d: 14 }])];
    let all = forced(&ResidentKind::ALL);
    for name in fixtures::scene_worlds() {
        let world = world_of(name);
        let mut held = [0usize; 2];
        for seed in 0..15u64 {
            for (i, picks) in [Picks::default(), all.clone()].iter().enumerate() {
                let plain = scene(&world, seed, picks).scene.residents.clone();
                held[i] += usize::from(plain != Residents::default());
                for c in &clocks {
                    let s = new_scene_picked(&world, seed, 0, None, c, picks);
                    assert_eq!(s.scene.residents, plain, "{name} s{seed} {picks:?}");
                }
            }
        }
        // Not vacuous: every fixture holds some resident in some seed, picked and forced.
        assert!(held.iter().all(|&n| n > 0), "{name}: scenes with residents (picked, forced) {held:?}");
    }
}

/// Every window list of every kind (forced), docked/row3/mobile: inside [FIRST_STEP, LAST_STEP], in order, apart.
#[test]
fn behaviour_windows_lie_inside_the_segment_and_never_overlap() {
    let ok = |name: &str, ws: &[Window]| {
        let mut prev = FIRST_STEP;
        for w in ws {
            assert!(w.start_step >= prev && w.start_step < w.end_step && w.end_step <= LAST_STEP, "{name}: {ws:?}");
            prev = w.end_step;
        }
    };
    for fixture in ["docked", "row3", "mobile"] {
        let world = world_of(fixture);
        for seed in 0..10u64 {
            let s = scene(&world, seed, &forced(&ResidentKind::ALL));
            let r = &s.scene.residents;
            if let Some(f) = &r.flounder {
                let ws: Vec<Window> = f.moves.iter().map(|m| Window { start_step: m.start_step, end_step: m.start_step + 3 * STEP_HZ }).collect();
                ok("flounder", &ws);
            }
            if let Some(o) = &r.octopus {
                ok("octopus", &o.peeks);
            }
            if let Some(h) = &r.seahorses {
                ok("seahorses", &h.turns);
            }
            if let Some(l) = &r.lid {
                ok("lid", &l.burps);
            }
            if let Some(c) = &r.cleaner {
                ok("cleaner", &c.visits);
            }
            if let Some(g) = &r.ghost {
                ok("ghost", &g.glows);
            }
            if let Some(g) = &r.ring {
                ok("ring", &g.rings);
            }
        }
    }
}

/// Scenes (docked and row3, 30 seeds each) where `kind` is forced and placed.
fn with_kind(kind: ResidentKind) -> Vec<(String, World, State)> {
    let mut out = Vec::new();
    for fixture in ["docked", "row3"] {
        let world = world_of(fixture);
        for seed in 0..30u64 {
            let s = scene(&world, seed, &forced(&[kind]));
            if s.scene.residents.has(kind) {
                out.push((format!("{fixture} s{seed}"), world.clone(), s));
            }
        }
    }
    assert!(out.len() >= 5, "{kind:?} placed in only {} of 60 scenes", out.len());
    out
}

#[test]
fn the_starfish_crosses_a_boulder_alone_on_one_screen() {
    for (name, w, s) in with_kind(ResidentKind::Starfish) {
        let st = s.scene.residents.starfish.unwrap();
        let b = s.scene.boulders[st.boulder];
        assert!(one_screen(&w, &s.terrain, b.x - b.rx - 6.0, b.x + b.rx + 6.0).is_some(), "{name}");
        for (k, o) in s.scene.boulders.iter().enumerate() {
            assert!(k == st.boulder || o.x + o.rx <= b.x - b.rx || o.x - o.rx >= b.x + b.rx, "{name}: another boulder leans on it");
        }
    }
    assert_eq!(Starfish::progress(0), 0.0);
    assert_eq!(Starfish::progress(SEGMENT_STEPS - 1), 1.0);
    assert!((1..SEGMENT_STEPS).all(|s| Starfish::progress(s) >= Starfish::progress(s - 1)));
}

#[test]
fn the_seahorses_hold_a_kelp_that_is_not_the_advent_tree() {
    for (name, w, s) in with_kind(ResidentKind::Seahorses) {
        let h = s.scene.residents.seahorses.as_ref().unwrap();
        let p = &s.plants[h.plant];
        assert!(matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp), "{name}");
        assert_ne!(Some(h.plant), crate::calendar::schedule::tree(&w, &s.plants), "{name}: the advent tree");
        assert!((0.4..0.6).contains(&h.at), "{name}");
        let v = w.screens[one_screen(&w, &s.terrain, p.x, p.x).unwrap()].visible;
        let y = p.base_y - h.at * p.height;
        assert!(y - 9.0 >= v.y && y + 9.0 <= v.bottom(), "{name}: the pair is off its screen");
    }
}

#[test]
fn lid_ghost_and_ring_take_the_right_piece_and_vent() {
    for (name, _, s) in with_kind(ResidentKind::Lid) {
        assert_eq!(s.scene.pieces[s.scene.residents.lid.as_ref().unwrap().piece].kind, PieceKind::Chest, "{name}");
    }
    for (name, _, s) in with_kind(ResidentKind::Ghost) {
        assert_eq!(s.scene.pieces[s.scene.residents.ghost.as_ref().unwrap().piece].kind, PieceKind::Wreck, "{name}");
    }
    for (name, _, s) in with_kind(ResidentKind::Ring) {
        let v = s.scene.residents.ring.as_ref().unwrap().vent;
        let floor_vents = (0..s.scene.vents.len()).any(|i| !s.scene.is_chest_vent(i));
        assert!(!floor_vents || !s.scene.is_chest_vent(v), "{name}: the chest's vent while a floor vent was free");
    }
}

/// A docked sim with `picks` and one without residents, the same seed.
fn on_and_off(seed: u64, picks: Picks) -> (crate::sim::Sim, crate::sim::Sim) {
    let world = world_of("docked");
    let on = crate::sim::Sim::with_residents(world.clone(), seed, 0, LocalClock::none(), picks);
    let off = crate::sim::Sim::with_residents(world, seed, 0, LocalClock::none(), Picks { mode: Mode::Off, force: Vec::new() });
    (on, off)
}

/// The hash of everything the old tank has too: not the plan, not the babies' own trail.
fn without_babies(on: &State, off: &State) -> u64 {
    let mut same = on.clone();
    same.scene = off.scene.clone();
    same.babies = None;
    same.hash()
}

/// Residents never draw from `State::rng` and only the cleaner steers a fish: with every other kind on, everything the
/// old tank moves is the same, every 300 steps through the segment and past the next segment's start.
#[test]
fn residents_but_the_cleaner_change_nothing_that_moves() {
    let others: Vec<ResidentKind> = ResidentKind::ALL.into_iter().filter(|&k| k != ResidentKind::Cleaner).collect();
    for seed in [3u64, 8] {
        let (mut on, mut off) = on_and_off(seed, forced(&others));
        for step in (0..=SEGMENT_STEPS + 300).step_by(300) {
            on.advance_to(step);
            off.advance_to(step);
            let r = &on.state.scene.residents;
            assert!(!r.kinds().is_empty() && r.cleaner.is_none(), "seed {seed} step {step}: {:?}", r.kinds());
            assert_eq!(without_babies(&on.state, &off.state), off.state.hash(), "seed {seed} step {step}");
        }
    }
}

/// The cleaner steers its host, so the tanks part at its first run; until then they are the same, and `State::rng`
/// stays the same all the way.
#[test]
fn the_cleaner_changes_nothing_before_its_first_run_and_never_the_rng() {
    for seed in [3u64, 8] {
        let (mut on, mut off) = on_and_off(seed, forced(&ResidentKind::ALL));
        assert!(on.state.scene.residents.cleaner.is_some(), "seed {seed}");
        let (mut before, mut ran) = (0, false);
        for step in (0..SEGMENT_STEPS).step_by(300) {
            on.advance_to(step);
            off.advance_to(step);
            // The next number tells the generators apart without giving `Rng` an `Eq` for a test.
            assert_eq!(on.state.rng.clone().next_u64(), off.state.rng.clone().next_u64(), "seed {seed} step {step}");
            ran |= on.state.cleaning.is_some();
            if !ran {
                before += 1;
                assert_eq!(without_babies(&on.state, &off.state), off.state.hash(), "seed {seed} step {step}");
            }
        }
        assert!(ran && before > 30, "seed {seed}: ran {ran}, {before} samples before");
    }
}

/// Stepping one step at a time across a segment boundary gives the state a sim built at the target has, with the
/// sim's own picks: `advance_to` builds the next scene with them, not with the saver's default.
#[test]
fn walking_across_a_segment_boundary_keeps_the_picks() {
    let world = world_of("docked");
    let target = SEGMENT_STEPS + 300;
    for picks in [Picks { mode: Mode::Off, force: Vec::new() }, forced(&ResidentKind::ALL)] {
        let jumped = crate::sim::Sim::with_residents(world.clone(), 9, target, LocalClock::none(), picks.clone());
        let mut walked = crate::sim::Sim::with_residents(world.clone(), 9, 0, LocalClock::none(), picks.clone());
        for step in 1..=target {
            walked.advance_to(step);
        }
        assert_eq!(walked.state.segment, 1);
        assert_eq!(walked.state.hash(), jumped.state.hash(), "{picks:?}");
        if picks.mode == Mode::Off {
            assert_eq!(walked.state.scene.residents, Residents::default());
        } else {
            assert!(walked.state.scene.residents.kinds().len() >= 3, "{:?}", walked.state.scene.residents.kinds());
        }
    }
}

#[test]
fn flounder_spots_are_clear_level_and_spaced() {
    for (name, w, s) in with_kind(ResidentKind::Flounder) {
        let f = s.scene.residents.flounder.as_ref().unwrap();
        let (t, sc) = (&s.terrain, &s.scene);
        assert!((2..=3).contains(&f.spots.len()), "{name}");
        let screen = one_screen(&w, t, f.spots[0] - SPOT / 2.0, f.spots[0] + SPOT / 2.0);
        assert!(screen.is_some(), "{name}: the first spot is not on one screen's shown floor");
        for (i, &x) in f.spots.iter().enumerate() {
            let (a, b) = (x - SPOT / 2.0, x + SPOT / 2.0);
            assert_eq!(one_screen(&w, t, a, b), screen, "{name}: spots on different screens");
            let clear = |lo: f64, hi: f64| hi <= a || lo >= b;
            assert!(sc.pieces.iter().all(|p| clear(p.span().0, p.span().1)), "{name}: on a piece");
            assert!(sc.clusters.iter().all(|&(lo, hi)| clear(lo, hi)), "{name}: on a cluster");
            assert!(sc.anemones.iter().all(|&e| clear(e - 12.5, e + 12.5)), "{name}: on an anemone");
            assert!(sc.crab.is_none_or(|(lo, hi)| clear(lo, hi)), "{name}: on the crab's path");
            assert!(sc.eels.iter().all(|&e| clear(e, e)), "{name}: on the eels");
            assert!(sc.vents.iter().all(|&v| clear(v - VENT_CLEAR, v + VENT_CLEAR)), "{name}: by a vent");
            assert!(s.plants.iter().filter(|p| matches!(p.kind, PlantKind::Kelp | PlantKind::GiantKelp)).all(|p| (p.x - x).abs() >= ROOT_CLEAR), "{name}: kelp on the eyes");
            assert!(t.cliffs().iter().all(|c| c.x <= a - 45.0 || c.x >= b + 45.0), "{name}: near a cliff");
            let (lo, hi) = t.ground_range(a, b).unwrap();
            assert!(hi - lo <= SPOT_VAR, "{name}: ground varies {:.1}", hi - lo);
            for &y in &f.spots[..i] {
                assert!((x - y).abs() >= SPOT_NEAR, "{name}: spots {x:.1} {y:.1}");
            }
            if i > 0 {
                assert!((x - f.spots[i - 1]).abs() <= SPOT_FAR, "{name}: spots {x:.1} {:.1}", f.spots[i - 1]);
            }
        }
        let mut at = 0u8;
        for m in &f.moves {
            assert!(m.from == at && m.to != m.from && usize::from(m.to) < f.spots.len(), "{name}: {:?}", f.moves);
            at = m.to;
        }
        assert!(!f.moves.is_empty(), "{name}");
    }
}

#[test]
fn the_hermit_walks_continuously_and_swaps_at_the_spare_shell() {
    let mut swaps = 0;
    for (name, _, s) in with_kind(ResidentKind::Hermit) {
        let h = s.scene.residents.hermit.as_ref().unwrap();
        assert!((h.x1 - h.x0 - 70.0).abs() < 1e-9, "{name}");
        assert!((h.spare_x - h.x0 - SPARE_INSET).abs() < 1e-9 || (h.x1 - SPARE_INSET - h.spare_x).abs() < 1e-9, "{name}");
        for p in h.legs.windows(2) {
            assert_eq!(p[0].end_step, p[1].start_step, "{name}: legs not contiguous");
            assert_eq!(p[0].to, p[1].from, "{name}: legs jump");
        }
        assert_eq!(h.legs[0].start_step, 0);
        // The legs cover the whole segment: past the last one it would stand still.
        assert!(h.legs.last().is_some_and(|l| l.end_step >= SEGMENT_STEPS), "{name}: legs end before the segment");
        let mut prev = leg_at(&h.legs, 0).unwrap();
        for step in 0..SEGMENT_STEPS {
            let p = leg_at(&h.legs, step).unwrap();
            assert!((p.x - prev.x).abs() <= 0.2 && p.x >= h.x0 && p.x <= h.x1, "{name} step {step}: {:.2} -> {:.2}", prev.x, p.x);
            // Away from the swap (the walk there, 6 s, the walk back), it keeps off the spare shell.
            let near_swap = h.swap.is_some_and(|sw| step + 30 * STEP_HZ >= sw && step < sw + 36 * STEP_HZ);
            assert!(near_swap || (p.x - h.spare_x).abs() >= SPARE_ROOM - 1e-9, "{name} step {step}: walks over the spare shell");
            prev = p;
        }
        if let Some(sw) = h.swap {
            swaps += 1;
            assert!((SEGMENT_STEPS / 4..=3 * SEGMENT_STEPS / 4 + 60 * STEP_HZ).contains(&sw), "{name}: swap at {sw}");
            for step in sw..sw + 6 * STEP_HZ {
                assert!((leg_at(&h.legs, step).unwrap().x - h.spare_x).abs() < 1e-9, "{name}: not at the spare shell while swapping");
            }
        }
    }
    assert!(swaps > 0, "no hermit swapped");
}

/// Half the width of the hermit's 7-cell shells, mm (1.5 mm cells).
const SHELL_HALF: f64 = 5.25;

#[test]
fn the_hermits_new_shell_lies_inside_its_range() {
    for (name, _, s) in with_kind(ResidentKind::Hermit) {
        let h = s.scene.residents.hermit.as_ref().unwrap();
        let (x, _) = h.at(0).and_then(|a| a.lying[0]).expect("the new shell lies before the swap");
        assert!(x - SHELL_HALF >= h.x0 - 1e-9 && x + SHELL_HALF <= h.x1 + 1e-9, "{name}: shell at {x:.1} in {:.1}-{:.1}", h.x0, h.x1);
    }
}

#[test]
fn the_hermit_keeps_8_mm_from_the_range_end_away_from_the_spare_shell() {
    for (name, _, s) in with_kind(ResidentKind::Hermit) {
        let h = s.scene.residents.hermit.as_ref().unwrap();
        let spare_left = h.spare_x < (h.x0 + h.x1) / 2.0;
        for l in &h.legs {
            let room = if spare_left { h.x1 - l.to.x } else { l.to.x - h.x0 };
            assert!(room >= 8.0 - 1e-9, "{name}: walks to {:.1} in {:.1}-{:.1}", l.to.x, h.x0, h.x1);
        }
    }
}

#[test]
fn the_octopus_crawl_fits_its_gap_and_comes_home() {
    let mut crawls = 0;
    for (name, w, s) in with_kind(ResidentKind::Octopus) {
        let o = s.scene.residents.octopus.as_ref().unwrap();
        let (i, kind) = match o.den {
            Den::Wreck(i) => (i, PieceKind::Wreck),
            Den::Chest(i) => (i, PieceKind::Chest),
        };
        assert_eq!(s.scene.pieces[i].kind, kind, "{name}");
        let Some(c) = &o.crawl else { continue };
        crawls += 1;
        let den = den_point(&s.scene, &s.terrain, o.den).unwrap();
        let (first, last) = (c.legs[0], *c.legs.last().unwrap());
        assert!(first.from == den && last.to == den, "{name}: the crawl starts and ends in the den");
        for p in c.legs.windows(2) {
            assert!(p[0].end_step == p[1].start_step && p[0].to == p[1].from, "{name}: legs not contiguous");
        }
        let (a, b) = (first.start_step, last.end_step);
        assert!(b - a <= (CRAWL_MAX_SECS * STEP_HZ as f64) as u64, "{name}: crawl {} s", (b - a) / STEP_HZ);
        assert!(a >= FIRST_STEP && b <= LAST_STEP, "{name}");
        for p in &o.peeks {
            assert!(p.end_step + 5 * STEP_HZ <= a || p.start_step >= b + 5 * STEP_HZ, "{name}: crawl {a}..{b} meets peek {p:?}");
        }
        let (pa, pb) = s.scene.pieces[i].span();
        let d = if c.target_x > pb { c.target_x - pb } else { pa - c.target_x };
        assert!((CRAWL_REACH.0..=CRAWL_REACH.1).contains(&d), "{name}: rock {d:.1} mm beyond the piece");
        let (lo, hi) = (c.target_x.min(c.exit.x), c.target_x.max(c.exit.x));
        assert!(one_screen(&w, &s.terrain, lo, hi).is_some(), "{name}: crawl leaves the screen's floor");
        assert!(s.terrain.cliffs().iter().all(|k| k.x <= lo || k.x >= hi), "{name}: crawl crosses a cliff");
    }
    assert!(crawls >= 3, "only {crawls} crawls");
}

/// Open sand starts where the drawn hull leaves it, well inside the footprint: under the bow and past the stern the
/// octopus wears the sand's coat (or the rock's), out and back, and its own against the hull.
#[test]
fn the_octopus_wears_the_sands_coat_under_the_wrecks_bow() {
    // The change takes 2 s, 12 mm of the crawl.
    const CHANGE: f64 = 12.5;
    let (mut bows, mut sterns) = (0, 0);
    for (name, _, s) in with_kind(ResidentKind::Octopus) {
        let o = s.scene.residents.octopus.as_ref().unwrap();
        let (Den::Wreck(i), Some(c)) = (o.den, &o.crawl) else { continue };
        let p = s.scene.pieces[i];
        let bow = (c.target_x > p.x) != p.flip;
        *(if bow { &mut bows } else { &mut sterns }) += 1;
        let sand = p.scale * if bow { BOW.0 } else { STERN };
        for step in c.legs[0].end_step..c.legs[6].start_step {
            let a = c.at(step).unwrap();
            let (d, back) = ((a.pos.x - p.x).abs(), step >= c.legs[4].start_step);
            let (_, coat, thirds) = a.coat;
            if d > sand + if back { 0.5 } else { CHANGE } {
                assert!(coat != Coat::Own && (coat == Coat::Rock || back || thirds == 3), "{name} step {step}: {:?} {d:.1} mm out", a.coat);
            } else if d < sand - if back { CHANGE } else { 0.5 } {
                assert_eq!((coat, thirds), (Coat::Own, 3), "{name} step {step}: {d:.1} mm out");
            }
        }
    }
    assert!(bows > 0 && sterns > 0, "{bows} crawls past a bow, {sterns} past a stern");
}

#[test]
fn the_cleaner_host_is_a_loner_that_fits_over_its_boulder() {
    for (name, w, s) in with_kind(ResidentKind::Cleaner) {
        let c = s.scene.residents.cleaner.as_ref().unwrap();
        let f = &s.fish[c.host];
        assert!(f.school == 0 && f.species == c.species && [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly].contains(&f.species), "{name}");
        assert!(f.home.contains(c.stop), "{name}: stop outside the host's home");
        let b = s.scene.boulders[c.boulder];
        assert!((c.stop.x - b.x).abs() < 1e-9 && c.stop.y < b.base_y(&s.terrain) - b.ry, "{name}: stop not over the boulder");
        let v = w.screens[one_screen(&w, &s.terrain, b.x - b.rx, b.x + b.rx).unwrap()].visible;
        assert!(v.contains(c.stop) && !s.terrain.solid(c.stop.x, c.stop.y), "{name}");
        // No longer loner of a host species could stop over a free boulder (the longest first).
        let longer = s.fish.iter().enumerate().any(|(i, o)| i != c.host && o.school == 0 && [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly].contains(&o.species) && o.len > f.len && {
            let cx = Ctx::new(&w, &s.terrain, &s.scene, &s.plants, &s.fish, s.scene_seed);
            place::fits_any_boulder(&cx, o)
        });
        assert!(!longer, "{name}: a longer host was passed over");
    }
}

#[test]
fn the_baby_parent_is_a_loner_of_a_parent_species() {
    for (name, _, s) in with_kind(ResidentKind::Baby) {
        let b = s.scene.residents.baby.unwrap();
        let f = &s.fish[b.parent];
        assert!(f.school == 0 && f.species == b.species && (1..=2).contains(&b.count), "{name}");
        assert!([Species::Tang, Species::Butterfly, Species::Idol, Species::Parrot, Species::Puffer].contains(&f.species), "{name}");
    }
}

#[test]
fn a_place_offered_twice_counts_once() {
    assert_eq!(distinct(vec![9.0, 3.0, 6.0, 9.0, 3.0 + 1e-9]), vec![3.0, 6.0, 9.0]);
    assert!(distinct(Vec::new()).is_empty());
}

/// Pinned draws that a repeated slot would change: red if either caller drops `distinct`.
#[test]
fn the_flounder_and_hermit_draw_from_distinct_places() {
    let w = world_of("docked");
    let f = scene(&w, 10, &forced(&[ResidentKind::Flounder]));
    assert_eq!(f.scene.residents.flounder.as_ref().map(|f| f.spots.clone()), Some(vec![217.0, 457.0]), "flounder");
    let h = scene(&w, 20, &forced(&[ResidentKind::Hermit]));
    assert_eq!(h.scene.residents.hermit.as_ref().map(|h| h.x0), Some(25.0), "hermit");
}
