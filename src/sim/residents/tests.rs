//! Picker, placement, timeline and hash tests (spec 7).
use super::*;
use crate::sim::testkit::world_of;

/// A full set of residents with made-up values, every vector non-empty.
fn full() -> Residents {
    let w = |a: u64| Window { start_step: a, end_step: a + 30 };
    let leg = Leg { start_step: 5, end_step: 9, from: V2::new(1.0, 2.0), to: V2::new(3.0, 4.0) };
    Residents {
        flounder: Some(Flounder { spots: vec![10.0, 80.0], moves: vec![Move { start_step: 700, from: 0, to: 1 }] }),
        octopus: Some(Octopus { den: Den::Wreck(0), peeks: vec![w(800)], crawl: Some(Crawl { exit: V2::new(5.0, 6.0), target_x: 7.0, legs: vec![leg] }) }),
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
