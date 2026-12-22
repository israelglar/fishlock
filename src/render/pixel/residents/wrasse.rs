//! The cleaner wrasse (spec 2.7): three tiny fish, blue over a black stripe over white. Idle, each swims its own small
//! figure-eight over the station's boulder on the 10 Hz tick. When the host holds still they dart to it and pick at it,
//! and swim home once it is let go. A pure function of the plan, the step, the host and `State::cleaning`.
use super::{ahead, ground_foot, put, tone, Canvas, Env, State};
use crate::geom::V2;
use crate::noise::{lerp, smoothstep};
use crate::render::pixel::frame::PX;
use crate::render::pixel::props::top_run;
use crate::sim::residents::cleaner::{Phase, DART_STEPS, HOLD_STEPS};
use crate::sim::{Fish, DT, PLANT_DIV};
use std::f64::consts::TAU;

/// (stripe, back, belly).
const TONES: [u32; 3] = [0x10121c, 0x6cc4ff, 0xf8fbff];

/// How a wrasse holds itself: its cells facing right in two tail beats, centred on their middle cell, and the way it noses.
struct Pose {
    art: [&'static [&'static str]; 2],
    /// From the middle cell to the snout's.
    snout: (i32, i32),
    /// The way a peck goes, one cell.
    peck: (i32, i32),
}

const LEVEL: Pose = Pose { art: [&["b.bbbb.", "ddddddb", "b.llll."], &["..bbbb.", "bdddddb", "..llll."]], snout: (3, 0), peck: (1, 0) };
const NOSE_DOWN: Pose = Pose {
    art: [&["b.bb...", "dddbbb.", "b.ldddb", "...lldb"], &["bbbb...", "dddbbb.", "..ldddb", "...lldb"]],
    snout: (3, 1),
    peck: (1, 1),
};
const NOSE_UP: Pose = Pose {
    art: [&["...bbdb", "b.bdddl", "ddddll.", "b.ll..."], &["...bbdb", "..bdddl", "ddddll.", "bbll..."]],
    snout: (3, -2),
    peck: (1, -1),
};

/// One wrasse's ways: where over the crown it lives, how it loops there, and what it does on the host.
struct Wrasse {
    /// Its loop's middle, mm to the right of the crown's.
    home: f64,
    /// Seconds per figure-eight, and where in it it starts (turns).
    period: f64,
    turn: f64,
    pose: &'static Pose,
    /// It points the way the host does (1) or against it (-1).
    along: f64,
    /// Where its snout touches the host, as shares of the host's length towards its nose and height downwards from its centre.
    spots: [(f64, f64); 2],
    /// Steps between pecks, and steps it stays on a spot.
    beat: u64,
    stay: u64,
}

/// At the gill, on the back and under the belly.
const WRASSE: [Wrasse; 3] = [
    Wrasse { home: -13.0, period: 5.3, turn: 0.0, pose: &LEVEL, along: -1.0, spots: [(0.40, 0.12), (0.34, 0.30)], beat: 13, stay: 104 },
    Wrasse { home: 0.0, period: 6.1, turn: 0.4, pose: &NOSE_DOWN, along: 1.0, spots: [(0.20, -0.46), (0.06, -0.48)], beat: 10, stay: 80 },
    Wrasse { home: 13.0, period: 4.7, turn: 0.7, pose: &NOSE_UP, along: 1.0, spots: [(0.02, 0.46), (0.13, 0.46)], beat: 15, stay: 135 },
];

/// The figure-eight, mm: half its width, half its height, and its middle's height over the crown (so 4 to 8 mm above it).
const LOOP: V2 = V2 { x: 4.5, y: 2.0 };
const HOVER: f64 = 6.0;
/// Steps a wrasse takes from one spot on the host to its other.
const SHIFT: u64 = 12;
/// Steps of each beat the snout is in.
const NIP: u64 = 5;
/// This far along the dart it takes its picking pose.
const POSED: f64 = 0.9;
/// Steps per tail beat: at rest on the 10 Hz tick, darting at 30 Hz.
const TAIL_IDLE: u64 = 4 * PLANT_DIV;
const TAIL_DART: u64 = 3;

/// A wrasse at one step.
struct Swim {
    /// Its middle, mm.
    pos: V2,
    dir: f64,
    pose: &'static Pose,
    nip: bool,
    tail: u64,
}

/// The middle of the three loops, mm: over the crown's middle and its highest rock.
fn station(e: &Env, crown: &[(i32, i32)]) -> Option<V2> {
    let cx = crown.get(crown.len() / 2)?.0;
    let top = crown.iter().map(|c| c.1).min()?;
    Some(V2::new(e.f.col_x(cx), e.f.row_y(top) - HOVER))
}

/// Where `w` is on its loop over the station at `step`, and the way it swims.
fn idle(w: &Wrasse, station: V2, step: u64) -> (V2, f64) {
    let t = (step - step % PLANT_DIV) as f64 * DT;
    let a = TAU * (t / w.period + w.turn);
    (station + V2::new(w.home + LOOP.x * a.sin(), LOOP.y * (2.0 * a).sin()), if a.cos() < 0.0 { -1.0 } else { 1.0 })
}

/// Where on the host (`spots`' shares) `w` is `k` steps after its dart, and whether its snout is in.
fn picking(w: &Wrasse, k: u64) -> ((f64, f64), bool) {
    let (round, r) = (k / (w.stay + SHIFT), k % (w.stay + SHIFT));
    let i = (round % 2) as usize;
    let (from, to) = (w.spots[i], w.spots[1 - i]);
    let u = smoothstep(r.saturating_sub(w.stay) as f64 / SHIFT as f64);
    ((lerp(from.0, to.0, u), lerp(from.1, to.1, u)), r < w.stay && r % w.beat >= w.beat - NIP)
}

/// The middle of `w` with its snout on `spot` of `host`, mm. It follows `facing` through a turn, so nothing jumps.
fn on_host(e: &Env, w: &Wrasse, host: &Fish, dir: f64, spot: (f64, f64)) -> V2 {
    let snout = V2::new(f64::from(w.pose.snout.0) * dir * e.f.kx, f64::from(w.pose.snout.1) * e.f.ky);
    host.pos + V2::new(spot.0 * host.len * host.facing, spot.1 * host.species.spec().height * PX) - snout
}

fn swim(e: &Env, w: &Wrasse, station: V2, host: &Fish, phase: Phase, step: u64) -> Swim {
    let (rest, way) = idle(w, station, step);
    let dir = if host.facing < 0.0 { -w.along } else { w.along };
    // `out`: 0 at home, 1 on the host.
    let dart = |spot, out: f64| {
        let there = on_host(e, w, host, dir, spot);
        (rest + (there - rest) * out, there.x - rest.x)
    };
    match phase {
        Phase::Approach | Phase::Over => Swim { pos: rest, dir: way, pose: &LEVEL, nip: false, tail: step / TAIL_IDLE },
        Phase::Hold(k) => {
            let out = smoothstep(k as f64 / DART_STEPS as f64);
            let (spot, nip) = picking(w, k.saturating_sub(DART_STEPS));
            let (pos, dx) = dart(spot, out);
            if out < POSED {
                Swim { pos, dir: dx.signum(), pose: &LEVEL, nip: false, tail: step / TAIL_DART }
            } else {
                Swim { pos, dir, pose: w.pose, nip: nip && k >= DART_STEPS, tail: step / TAIL_IDLE }
            }
        }
        Phase::Leaving(k) => {
            let (spot, _) = picking(w, HOLD_STEPS - DART_STEPS);
            let (pos, dx) = dart(spot, 1.0 - smoothstep(k as f64 / DART_STEPS as f64));
            Swim { pos, dir: -dx.signum(), pose: &LEVEL, nip: false, tail: step / TAIL_DART }
        }
    }
}

/// The three wrasse at this state's step; none on a screen that does not show the foot of their boulder, or without their host.
fn swims(c: &Canvas, e: &Env, state: &State) -> Vec<Swim> {
    let Some(plan) = state.scene.residents.cleaner.as_ref() else { return Vec::new() };
    let Some(b) = state.scene.boulders.get(plan.boulder) else { return Vec::new() };
    let Some(host) = state.fish.get(plan.host).filter(|f| f.species == plan.species) else { return Vec::new() };
    if ground_foot(c, e, b.x, 0.0).is_none() {
        return Vec::new();
    }
    let phase = state.cleaning.as_ref().map_or(Phase::Over, |r| r.phase(state.local_step));
    let Some(station) = station(e, &top_run(e.f, e.terrain, b)) else { return Vec::new() };
    WRASSE.iter().map(|w| swim(e, w, station, host, phase, state.local_step)).collect()
}

/// The canvas cell of a wrasse's middle, its peck included.
fn cell(e: &Env, s: &Swim) -> (i32, i32) {
    let nip = if s.nip { s.pose.peck } else { (0, 0) };
    let whole = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
    (ahead(whole(e.f.u(s.pos.x)), s.dir, nip.0), whole((s.pos.y - e.f.oy) / e.f.ky) + nip.1)
}

pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    for s in swims(c, e, state) {
        let (cx, cy) = cell(e, &s);
        let art = s.pose.art[(s.tail % 2) as usize];
        for (row, line) in art.iter().enumerate() {
            for (col, &ch) in line.as_bytes().iter().enumerate() {
                if let Some(hex) = tone(ch, TONES, TONES[0], TONES[0]) {
                    put(c, e, ahead(cx, s.dir, col as i32 - line.len() as i32 / 2), cy + row as i32 - art.len() as i32 / 2, hex);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{edited, forced_sim, incremental_equals_full_with};
    use super::*;
    use crate::render::pixel::events::tests::{canvas, differing};
    use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
    use crate::render::Viewport;
    use crate::sim::{ResidentKind, Sim, Species, SEGMENT_STEPS};
    use crate::world::World;

    const KINDS: [ResidentKind; 1] = [ResidentKind::Cleaner];
    /// Before docked seed 1's first visit.
    const IDLE_STEP: u64 = 9000;

    /// Docked seed 1 at the step its first host arrives.
    fn arrival(world: &World) -> Sim {
        let mut sim = forced_sim(world, 1, 15_000, &KINDS);
        while sim.state.cleaning.as_ref().is_none_or(|r| r.arrived.is_none()) {
            assert!(sim.state.local_step < SEGMENT_STEPS - 1, "no hold");
            sim.advance_to(sim.state.local_step + 1);
        }
        sim
    }

    /// The one screen that shows the wrasse.
    fn station_screen(world: &World, state: &State) -> Viewport {
        let mut on: Vec<Viewport> = (0..world.screens.len()).map(|i| vp_of(world, i)).filter(|vp| with_env(state, vp, |c, e| !swims(c, e, state).is_empty())).collect();
        assert_eq!(on.len(), 1, "screens with wrasse");
        on.remove(0)
    }

    fn without(state: &State) -> State {
        edited(state, |s| s.residents.cleaner = None)
    }

    #[test]
    fn idle_wrasse_stay_over_the_crown_of_their_boulder_on_its_screen() {
        let world = world_of("docked");
        for seed in 1..=4u64 {
            let on = forced_sim(&world, seed, IDLE_STEP, &KINDS).state;
            let off = without(&on);
            let b = on.scene.boulders[on.scene.residents.cleaner.as_ref().expect("a station").boulder];
            let mut screens = 0;
            for i in 0..world.screens.len() {
                let diff = differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &off, 12.0));
                let (mid, top, shown) = with_env(&on, &vp_of(&world, i), |c, e| {
                    let run = top_run(e.f, e.terrain, &b);
                    (e.col_round(b.x), run.iter().map(|c| c.1).min().unwrap(), (0..c.h).contains(&e.ground_row(e.col_round(b.x))) && (0..c.w).contains(&e.col_round(b.x)))
                });
                if !shown {
                    assert!(diff.is_empty(), "seed {seed} screen {i}: {} cells of a ghost", diff.len());
                    continue;
                }
                screens += 1;
                assert!(diff.len() >= 20, "seed {seed} screen {i}: only {} cells", diff.len());
                for (x, y) in diff {
                    assert!((x - mid).abs() <= 18 && (top - 8..top).contains(&y), "seed {seed} screen {i}: ({x},{y}) away from the crown at ({mid},{top})");
                }
            }
            assert_eq!(screens, 1, "seed {seed}");
        }
    }

    /// The laptop hangs under the externals, so both see the columns of a station on its floor.
    #[test]
    fn a_station_on_the_laptop_has_no_wrasse_on_the_external_above() {
        let world = world_of("docked");
        let first = forced_sim(&world, 1, IDLE_STEP, &KINDS).state;
        let i = first.scene.residents.cleaner.as_ref().expect("a station").boulder;
        let v = world.screens[2].visible;
        for share in [0.25, 0.5, 0.75] {
            let x = v.x + v.w * share;
            let on = edited(&first, |s| s.boulders[i].x = x);
            assert!((0..2).any(|k| with_env(&on, &vp_of(&world, k), |_, e| e.sees(x, 0.0))), "no external over x {x}");
            assert_eq!(station_screen(&world, &on).screen.visible, v, "at x {x}");
        }
    }

    #[test]
    fn they_work_on_the_host_in_a_hold_and_never_jump() {
        let world = world_of("docked");
        let mut sim = arrival(&world);
        let a = sim.state.local_step;
        let vp = station_screen(&world, &sim.state);
        // A dart of 60 mm peaks at 1.5 / DART_STEPS of it a step.
        let most = 60.0 * 1.5 / DART_STEPS as f64;
        let mut last: Option<Vec<V2>> = None;
        let mut nips = [0; 3];
        for step in a - 6..a + HOLD_STEPS + DART_STEPS + 30 {
            if step < a {
                sim = forced_sim(&world, 1, step, &KINDS);
            } else {
                sim.advance_to(step);
            }
            let st = &sim.state;
            let host = &st.fish[st.scene.residents.cleaner.as_ref().unwrap().host];
            let now = with_env(st, &vp, |c, e| {
                let all = swims(c, e, st);
                if (a + DART_STEPS..=a + HOLD_STEPS).contains(&step) {
                    let (hx, hy) = (e.f.u(host.pos.x), (host.pos.y - e.f.oy) / e.f.ky);
                    let (hw, hh) = (host.len / e.f.kx / 2.0, host.species.spec().height / 2.0);
                    for (k, s) in all.iter().enumerate() {
                        let (x, y) = cell(e, s);
                        let far = ((f64::from(x) - hx).abs() - hw).max((f64::from(y) - hy).abs() - hh);
                        assert!(far <= 4.0, "step {step}: wrasse {k} is {far:.1} cells off the host");
                        nips[k] += i32::from(s.nip);
                    }
                }
                all.iter().map(|s| s.pos).collect::<Vec<V2>>()
            });
            assert_eq!(now.len(), 3, "step {step}");
            for (k, (p, q)) in last.iter().flatten().zip(&now).enumerate() {
                assert!((*q - *p).len() <= most, "step {step}: wrasse {k} jumps {:.1} mm", (*q - *p).len());
            }
            last = Some(now);
        }
        assert!(nips.iter().all(|&n| n > 60), "steps with the snout in: {nips:?}");
    }

    #[test]
    fn incremental_equals_full_through_a_visit() {
        let world = world_of("docked");
        let sim = arrival(&world);
        let a = sim.state.local_step;
        let x = sim.state.scene.residents.cleaner.as_ref().unwrap().stop.x;
        let release = a + HOLD_STEPS;
        // Idle into the dart, onto the host, pecks and a change of spot, the way back, home.
        let ranges = [(a - 5, a + 15), (a + 15, a + DART_STEPS + 20), (a + 100, a + 160), (release - 5, release + 15), (release + 15, release + DART_STEPS + 10)];
        let n = incremental_equals_full_with(&world, 12.0, &ranges, |e| e.sees(x, 0.0), &|s| forced_sim(&world, 1, s, &KINDS));
        assert!(n >= ranges.len(), "no screen shows the station");
    }

    #[test]
    fn without_their_host_they_are_not_drawn() {
        let world = world_of("docked");
        let on = arrival(&world).state;
        let host = on.scene.residents.cleaner.as_ref().unwrap().host;
        let (mut gone, mut other) = (on.clone(), on);
        gone.fish.truncate(host);
        other.fish[host].species = Species::Tang;
        for st in [gone, other] {
            for i in 0..world.screens.len() {
                assert!(differing(&canvas(&world, i, &st, 12.0), &canvas(&world, i, &without(&st), 12.0)).is_empty(), "screen {i}");
            }
        }
    }
}
