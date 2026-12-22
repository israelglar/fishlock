//! The tiny diver (spec 2.7) and what he does to the chest: its lid held up, warm light and glints under it, and the
//! bubbles he breathes. His body is drawn as the dolphins' are: each cell round him turned into mm along and across the
//! body, the heading snapped to 16 directions and the centre to a cell.
use super::dolphins::fading;
use super::{Canvas, Env, State};
use crate::geom::V2;
use crate::noise::lerp;
use crate::render::pixel::creatures::bubble_colour;
use crate::render::pixel::elevens::{chest_lid_wide, CRACK, CRACK_A};
use crate::render::pixel::glow::glint_at;
use crate::render::pixel::light::{hex, mix};
use crate::render::pixel::props::{anchor, chest, place};
use crate::render::pixel::residents::sway;
use crate::sim::{diver_at, lid_window, Detail, DiverAt, Piece, Visit, VisitorKind, DT};
use std::f64::consts::TAU;

/// Suit, its far leg, the arm, and the suit's lit edge: deep water, and the laptop's at night, is as dark as the suit.
const SUIT: u32 = 0x222c40;
const SUIT_FAR: u32 = 0x141a26;
const SLEEVE: u32 = 0x4a5a74;
const SUIT_EDGE: u32 = 0xdcecf4;
/// How far the sleeve goes towards the edge's colour at night, or the reaching arm is lost.
const SLEEVE_NIGHT: f64 = 0.45;
/// How strong that edge is by day at the bottom of the tank; at night it is whole.
const EDGE_DEEP: f64 = 0.55;
/// The tank on his back, lit and shaded, and its valve.
const TANK: [u32; 2] = [0xffdc4a, 0xc8921e];
const VALVE: u32 = 0xaab4be;
/// The mask's glass, his skin, the fins.
const GLASS: u32 = 0xc4f6ff;
const SKIN: u32 = 0xe8b48c;
const FIN: [u32; 2] = [0xff7a3c, 0xb84a24];

/// Everything below is in mm: `s` along the body from its centre, positive towards the head, `y` from the back (negative)
/// to the belly. The head's centre and radius; the mask's middle, where he also breathes out.
const HEAD: (f64, f64) = (10.2, 0.6);
const HEAD_R: f64 = 4.0;
const MASK: (f64, f64) = (10.8, 2.8);
/// Hips, ankles and the ends of the fins, and half the way an ankle and a fin's end swing.
const HIP: f64 = -2.0;
const ANKLE: f64 = -8.4;
const FIN_END: f64 = -14.4;
const SWING: f64 = 2.7;
const FIN_SWING: f64 = 4.6;
/// Shoulder, and the hand of the arm that reaches for the lid.
const SHOULDER: (f64, f64) = (4.6, 1.6);
const HAND: (f64, f64) = (-1.4, 13.0);
/// Kicks a second, swimming and while he has the lid open.
const KICK_HZ: f64 = 1.2;
const SLOW_HZ: f64 = 0.4;
/// Directions he is drawn in.
const HEADINGS: f64 = 16.0;

/// A burst every so many steps, in which it also fades; its bubbles' sizes in cells and how far each rises, mm.
const BREATH_EVERY: u64 = 60;
const BURST: [(i32, f64); 4] = [(2, 46.0), (1, 38.0), (2, 31.0), (1, 24.0)];
/// How white a bubble is against the water, before it fades.
const BUBBLE_MIX: f64 = 0.8;
/// A new glint after this many steps, which shows for `GLINT_ON` of them.
const GLINT_EVERY: u64 = 12;
const GLINT_ON: u64 = 9;

/// Distance of `p` from the line from `a` to `b`.
fn off_line(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let k = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (p.0 - a.0 - k * dx).hypot(p.1 - a.1 - k * dy)
}

/// A leg and its fin at (s, y), `kick` (-1..=1) to its side of the body.
fn leg(s: f64, y: f64, kick: f64, suit: u32, fin: u32) -> Option<u32> {
    if (FIN_END..ANKLE).contains(&s) {
        let q = (ANKLE - s) / (ANKLE - FIN_END);
        return ((y - kick * lerp(SWING, FIN_SWING, q)).abs() <= lerp(0.9, 1.7, q)).then_some(fin);
    }
    let q = (HIP - s) / (HIP - ANKLE);
    ((0.0..=1.0).contains(&q) && (y - kick * lerp(0.6, SWING, q)).abs() <= lerp(1.6, 1.0, q)).then_some(suit)
}

/// The colour of the point (s, y) of him, if he covers it.
fn shade(s: f64, y: f64, kick: f64, reaching: bool) -> Option<u32> {
    if reaching && off_line((s, y), SHOULDER, HAND) <= 1.4 {
        return Some(if y > HAND.1 - 1.6 { SKIN } else { SLEEVE });
    }
    // The tank, round at both ends, and the valve towards his head.
    let round = if (-1.6..5.0).contains(&s) { 0.0 } else { 0.9 };
    if (-3.0..6.4).contains(&s) && (-6.2 + round..-2.6).contains(&y) {
        return Some(TANK[usize::from(y > -4.0)]);
    }
    if (6.4..7.9).contains(&s) && (-5.0..-3.0).contains(&y) {
        return Some(VALVE);
    }
    if (s - HEAD.0).hypot(y - HEAD.1) <= HEAD_R {
        return Some(if (s - MASK.0).abs() <= 1.6 && y > 0.6 {
            GLASS
        } else if s < MASK.0 && y > 1.6 {
            SKIN
        } else {
            SUIT
        });
    }
    if (HIP..7.2).contains(&s) && (-2.6..=if s > 5.4 { 1.4 } else { lerp(2.2, 3.6, (s - HIP) / 7.4) }).contains(&y) {
        let sleeve = !reaching && (-1.0..5.0).contains(&s) && (0.2..1.7).contains(&y);
        return Some(if sleeve { SLEEVE } else { SUIT });
    }
    leg(s, y, kick, SUIT, FIN[0]).or_else(|| leg(s, y, -kick, SUIT_FAR, FIN[1]))
}

/// Sine and cosine of the direction he is drawn in.
fn snapped(heading: f64) -> (f64, f64) {
    ((heading / TAU * HEADINGS).round().rem_euclid(HEADINGS) * TAU / HEADINGS).sin_cos()
}

fn side(faces_right: bool) -> f64 {
    if faces_right { 1.0 } else { -1.0 }
}

/// Draws him with his centre in the cell of `at.pos`.
fn body(c: &mut Canvas, e: &Env, at: &DiverAt, kick: f64) {
    let (f, reach) = (e.f, VisitorKind::Diver.extent().half_w);
    if !(at.pos.y.is_finite() && at.heading.is_finite()) || !e.sees(at.pos.x, reach) {
        return;
    }
    let (sin, cos) = snapped(at.heading);
    let cell = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
    let (ax, ay) = (cell(f.u(at.pos.x)), cell((at.pos.y - f.oy) / f.ky));
    let (nx, ny) = (cell(reach / f.kx), cell(reach / f.ky));
    let look = |cx: i32, cy: i32| {
        let (dx, dy) = (side(at.faces_right) * f64::from(cx - ax) * f.kx, f64::from(cy - ay) * f.ky);
        shade(dx * cos + dy * sin, dy * cos - dx * sin, kick, at.lid > 0)
    };
    for cy in (ay - ny).max(0)..=(ay + ny).min(c.h - 1) {
        for cx in (ax - nx).max(0)..=(ax + nx).min(c.w - 1) {
            let Some(col) = look(cx, cy) else { continue };
            let dark = col == SUIT || col == SUIT_FAR;
            let edge = dark && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| look(cx + d.0, cy + d.1).is_none());
            let lit = f64::from(e.light.night).max(EDGE_DEEP * f64::from(f.t(f.row_y(cy))));
            let light = if edge {
                lit
            } else if col == SLEEVE {
                SLEEVE_NIGHT * f64::from(e.light.night)
            } else {
                0.0
            };
            let rgb = mix(hex(col), hex(SUIT_EDGE), light);
            e.pl(c, f64::from(cx), f64::from(cy), rgb);
        }
    }
}

/// Where his legs are at `step`, -1..=1: they kick slowly from the lid's first row to its last, without a jump.
fn kick(visit: &Visit, e: &Env, step: u64) -> f64 {
    let Some((from, to)) = lid_window(visit, e.terrain) else { return 0.0 };
    let since = |s: u64| (step as f64 - s as f64) * DT;
    let swimming = since(from).min(0.0) + since(to).max(0.0);
    (TAU * (SLOW_HZ * since(from) + (KICK_HZ - SLOW_HZ) * swimming)).sin()
}

/// Does a diver hold the lid of piece `piece` open? Then nobody else draws that lid.
pub(in crate::render::pixel) fn has_lid(state: &State, piece: usize) -> bool {
    window_on(state, piece).is_some_and(|(from, to)| (from..=to).contains(&state.local_step))
}

/// The first and last step at which a diver holds the lid of piece `piece` open, the nearest such time to now.
pub(in crate::render::pixel) fn window_on(state: &State, piece: usize) -> Option<(u64, u64)> {
    let of = |v: &Visit| match v.detail {
        Detail::Diver { piece: p, .. } if p == piece => lid_window(v, &state.terrain),
        _ => None,
    };
    state.scene.visits.iter().filter_map(of).min_by_key(|&(from, to)| from.saturating_sub(state.local_step).max(state.local_step.saturating_sub(to)))
}

/// The chest a diver holds open, its anchor and the diver, if this screen's canvas holds its ground row (`sees` checks x
/// only, and the external above the laptop shares its columns).
fn open_chest<'a>(c: &Canvas, e: &Env, state: &'a State) -> Option<(&'a Piece, (i32, i32), DiverAt)> {
    let (piece, at) = state.scene.visits.iter().find_map(|v| {
        let Detail::Diver { piece, .. } = v.detail else { return None };
        diver_at(v, &state.terrain, state.local_step).filter(|at| at.lid > 0).map(|at| (piece, at))
    })?;
    let p = state.scene.pieces.get(piece)?;
    let (ax, ay) = anchor(e.f, e.terrain, p);
    (e.sees(p.x, p.footprint().0 / 2.0 + 10.0) && (0..c.h).contains(&ay)).then_some((p, (ax, ay), at))
}

/// The chest's lid while he holds it open, with 11:11's warm light in the crack and the mouth.
pub(super) fn lid(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, (ax, ay), at)) = open_chest(c, e, state) else { return };
    let light = (hex(CRACK), CRACK_A);
    for cell in chest::mouth(at.lid) {
        let (x, y) = place(ax, ay, p.flip, cell);
        c.blend(x, y, light.0, light.1);
    }
    chest_lid_wide(c, e, p, at.lid, light);
}

/// The diver himself.
pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    for v in &state.scene.visits {
        if let Some(at) = diver_at(v, e.terrain, state.local_step) {
            body(c, e, &at, kick(v, e, state.local_step));
        }
    }
}

/// Where his mask is.
fn mask(at: &DiverAt) -> V2 {
    let (sin, cos) = snapped(at.heading);
    at.pos + V2::new(side(at.faces_right) * (MASK.0 * cos - MASK.1 * sin), MASK.0 * sin + MASK.1 * cos)
}

/// The bubbles he breathes out: a burst from where his mask was, which goes on without him.
pub(super) fn breath(c: &mut Canvas, e: &Env, state: &State) {
    let f = e.f;
    let cell = |v: f64| v.floor().clamp(-1.0e6, 1.0e6) as i32;
    for v in &state.scene.visits {
        let Some(k) = state.local_step.checked_sub(v.start_step) else { continue };
        let since = k % BREATH_EVERY;
        let Some(from) = diver_at(v, e.terrain, state.local_step - since).map(|at| mask(&at)) else { continue };
        if !(from.y > e.terrain.surface) || !e.sees(from.x, 8.0) {
            continue;
        }
        let age = since as f64 / BREATH_EVERY as f64;
        for (i, (size, rise)) in BURST.into_iter().enumerate() {
            let y = from.y - rise * age;
            if y <= e.terrain.surface {
                continue;
            }
            // Side by side at first, each with its own sway.
            let x = cell(f.u(from.x)) + i as i32 - 1 + sway(since as f64 * DT + 0.4 * i as f64);
            let y = cell((y - f.oy) / f.ky);
            for (dx, dy) in (0..size).flat_map(|dy| (0..size).map(move |dx| (dx, dy))) {
                // The big ones are lit from the top left.
                let k = if dx + dy == 0 { 1.0 } else { 0.6 };
                c.blend(x + dx, y + dy, bubble_colour(e, y + dy, BUBBLE_MIX), fading(age) * k);
            }
        }
    }
}

/// The gold glints over the open chest, one after the other round its heap.
pub(super) fn glints(c: &mut Canvas, e: &Env, state: &State) {
    let Some((p, (ax, ay), _)) = open_chest(c, e, state).filter(|o| o.2.glint) else { return };
    if state.local_step % GLINT_EVERY < GLINT_ON {
        let spots = chest::glint_spots();
        let (x, y) = place(ax, ay, p.flip, spots[(state.local_step / GLINT_EVERY % spots.len() as u64) as usize]);
        glint_at(c, x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calendar::Window;
    use crate::render::pixel::events::tests::{canvas, differing};
    use crate::render::pixel::plants::tests::{drawn, vp_of, with_env, world_of};
    use crate::render::pixel::residents::tests::edited;
    use crate::render::pixel::testrig::Rig;
    use crate::sim::residents::{Den, Lid, Octopus};
    use crate::sim::{Scene, Sim, SEGMENT_STEPS};
    use crate::world::World;

    const EXT: f64 = 4.288;
    const LAP: f64 = 7.442;
    /// Off the middle of a cell.
    const AT: V2 = V2 { x: 60.3, y: 60.4 };

    fn pose(rig: &Rig, heading: f64, kick: f64, lid: i32, faces_right: bool) -> Canvas {
        let mut c = rig.canvas();
        body(&mut c, &rig.env(), &DiverAt { pos: AT, heading, faces_right, working: lid > 0, lid, glint: false }, kick);
        c
    }

    /// Every heading, at both ends and the middle of the kick, with and without the arm out.
    fn poses() -> impl Iterator<Item = (f64, f64, i32)> {
        (0..16).flat_map(|k| [-1.0, 0.0, 1.0].into_iter().flat_map(move |kick| [0, 4].map(|lid| (f64::from(k) * TAU / HEADINGS, kick, lid))))
    }

    #[test]
    fn he_stays_inside_his_extent_at_every_heading() {
        let ext = VisitorKind::Diver.extent();
        for ppm in [EXT, LAP] {
            let rig = Rig::new(ppm, 120.0, 120.0);
            for (heading, kick, lid) in poses() {
                let cells = drawn(&pose(&rig, heading, kick, lid, true));
                assert!(cells.len() > 60, "ppm {ppm} heading {heading:.2}: {} cells", cells.len());
                for (x, y) in cells {
                    let (dx, dy) = (rig.frame.col_x(x) - AT.x, rig.frame.row_y(y) - AT.y);
                    assert!(dx.abs() <= ext.half_w && -dy <= ext.up && dy <= ext.down, "ppm {ppm} heading {heading:.2} kick {kick} lid {lid}: a cell at ({dx:.1}, {dy:.1})");
                }
            }
        }
    }

    #[test]
    fn facing_left_he_is_the_mirror_image() {
        let rig = Rig::new(EXT, 120.0, 120.0);
        let ax = rig.frame.u(AT.x).floor() as i32;
        for (heading, kick, lid) in poses() {
            let (a, b) = (pose(&rig, heading, kick, lid, true), pose(&rig, heading, kick, lid, false));
            for y in 0..a.h {
                for x in 0..a.w {
                    assert_eq!(a.get(x, y), b.get(2 * ax - x, y), "heading {heading:.2} cell ({x},{y})");
                }
            }
        }
    }

    /// Docked seed 3 with a diver forced in, the first and last step he holds the lid, and the chest's index.
    fn scene(world: &World) -> (State, (u64, u64), usize) {
        let state = Sim::with_forced_visit(world.clone(), 3, 900, VisitorKind::Diver, 0.5).expect("docked holds a diver").state;
        let state = edited(&state, |s| {
            s.visits.retain(|v| v.kind == VisitorKind::Diver);
            s.events.elevens.clear();
            s.residents.lid = None;
            s.residents.octopus = None;
        });
        let v = &state.scene.visits[0];
        let Detail::Diver { piece, .. } = v.detail else { panic!("{v:?}") };
        let window = lid_window(v, &state.terrain).expect("a window");
        (state, window, piece)
    }

    fn at_step(state: &State, step: u64) -> State {
        let mut s = state.clone();
        s.local_step = step;
        s
    }

    /// The screen whose canvas holds the chest's ground row, and the chest's anchor there.
    fn chest_screen(world: &World, state: &State, piece: usize) -> (usize, (i32, i32)) {
        let p = &state.scene.pieces[piece];
        (0..world.screens.len())
            .find_map(|i| {
                with_env(state, &vp_of(world, i), |c, e| {
                    let at = anchor(e.f, e.terrain, p);
                    (e.sees(p.x, 0.0) && (0..c.h).contains(&at.1)).then_some((i, at))
                })
            })
            .expect("a screen with the chest")
    }

    #[test]
    fn at_work_he_is_only_on_the_chests_screen() {
        let world = world_of("docked");
        let (state, (from, to), piece) = scene(&world);
        let (home, _) = chest_screen(&world, &state, piece);
        let x = state.scene.pieces[piece].x;
        let mut above = 0;
        for i in 0..world.screens.len() {
            above += usize::from(i != home && with_env(&state, &vp_of(&world, i), |_, e| e.sees(x, 0.0)));
            for step in [from, from + 40, from + 90, to] {
                let on = at_step(&state, step);
                let off = edited(&on, |s| s.visits.clear());
                let n = differing(&canvas(&world, i, &on, 12.0), &canvas(&world, i, &off, 12.0)).len();
                assert_eq!(n > 0, i == home, "screen {i} step {step}: {n} cells");
            }
        }
        assert_eq!(above, 1, "an external shares the chest's columns");
    }

    #[test]
    fn the_lid_is_shut_right_before_and_after_his_window() {
        let world = world_of("docked");
        let (state, (from, to), piece) = scene(&world);
        let (home, _) = chest_screen(&world, &state, piece);
        let cells = |step: u64| {
            let s = at_step(&state, step);
            with_env(&s, &vp_of(&world, home), |c, e| {
                lid(c, e, &s);
                glints(c, e, &s);
                drawn(c).len()
            })
        };
        assert_eq!([cells(from - 1), cells(to + 1)], [0, 0]);
        assert!(cells(from) > 0 && cells(to) > 0);
    }

    /// Each rival changes the chest without the diver, and nothing of it while he holds the lid.
    #[test]
    fn the_chest_shows_one_lid_when_he_meets_another() {
        let world = world_of("docked");
        let (state, (from, _), piece) = scene(&world);
        let (home, (ax, ay)) = chest_screen(&world, &state, piece);
        let near = |a: &State, b: &State| {
            let diff = differing(&canvas(&world, home, a, 12.0), &canvas(&world, home, b, 12.0));
            diff.into_iter().filter(|&(x, y)| (x - ax).abs() <= 18 && (ay - 45..=ay + 1).contains(&y)).count()
        };
        type Edit = Box<dyn Fn(&mut Scene, u64)>;
        let eleven: Edit = Box::new(|s, _| s.events.elevens = vec![Window { start_step: 0, end_step: SEGMENT_STEPS }]);
        // The lid is up and its bubble not out yet.
        let burp: Edit = Box::new(move |s, step| s.residents.lid = Some(Lid { piece, burps: vec![Window { start_step: step - 12, end_step: step + 378 }] }));
        let peek: Edit = Box::new(move |s, step| s.residents.octopus = Some(Octopus { den: Den::Chest(piece), peeks: vec![Window { start_step: step - 400, end_step: step + 400 }], crawl: None }));
        for (name, rival) in [("11:11", eleven), ("burp", burp), ("peek", peek)] {
            // Steps with and without 11:11's glint and his own.
            for step in [from + 3, from + 40, from + 55, from + 70, from + 85] {
                let diver = at_step(&state, step);
                let nobody = edited(&diver, |s| s.visits.clear());
                assert!(near(&edited(&nobody, |s| rival(s, step)), &nobody) > 10, "{name} step {step}: it shows without him");
                assert_eq!(near(&edited(&diver, |s| rival(s, step)), &diver), 0, "{name} step {step}: two lids");
            }
        }
    }

    #[test]
    fn a_burped_bubble_goes_on_when_he_takes_the_lid() {
        let world = world_of("docked");
        let (state, (from, _), piece) = scene(&world);
        let (home, _) = chest_screen(&world, &state, piece);
        let cells = |step: u64| {
            let s = edited(&at_step(&state, step), |s| s.residents.lid = Some(Lid { piece, burps: vec![Window { start_step: from - 50, end_step: from + 340 }] }));
            with_env(&s, &vp_of(&world, home), |c, e| {
                crate::render::pixel::residents::after_bubbles(c, e, &edited(&s, |s| s.residents.ring = None));
                drawn(c).len()
            })
        };
        assert!(cells(from - 1) > 0);
        assert_eq!(cells(from), cells(from - 1));
    }

    #[test]
    fn a_burst_rises_from_where_he_breathed_it_and_never_before() {
        let world = world_of("docked");
        let (state, _, _) = scene(&world);
        let v = state.scene.visits[0].clone();
        let end = v.start_step + v.steps(&state.terrain);
        let gone = (v.start_step..=end).find(|&s| diver_at(&v, &state.terrain, s).is_none()).expect("he leaves");
        let mut seen = vec![0usize; world.screens.len()];
        for i in 0..world.screens.len() {
            for step in v.start_step..end + 5 {
                let s = at_step(&state, step);
                with_env(&s, &vp_of(&world, i), |c, e| {
                    breath(c, e, &s);
                    let cells = drawn(c);
                    // The mask at every breath up to now that can still show.
                    let masks: Vec<V2> = (step.saturating_sub(BREATH_EVERY - 1).max(v.start_step)..=step)
                        .filter(|b| (b - v.start_step) % BREATH_EVERY == 0)
                        .filter_map(|b| diver_at(&v, e.terrain, b).map(|at| mask(&at)))
                        .collect();
                    for &(x, y) in &cells {
                        let ok = masks.iter().any(|m| (e.f.col_x(x) - m.x).abs() <= 8.0 && (-50.0..=2.0 * e.f.ky).contains(&(e.f.row_y(y) - m.y)));
                        assert!(ok, "screen {i} step {step}: a bubble at ({x},{y}), breaths at {masks:?}");
                    }
                    seen[i] += cells.len();
                });
            }
        }
        assert!(seen.iter().filter(|&&n| n > 0).count() >= 2, "bubbles on the external and the laptop: {seen:?}");
        // One breathed under water goes on when he is gone: here he goes right after a breath.
        let rig = Rig::new(EXT, 600.0, 300.0);
        let top = rig.terrain.surface;
        let went_on = (0..60).any(|d| {
            let hover = V2::new(300.0, 160.0 + f64::from(d));
            let v = Visit { start_step: 100, detail: Detail::Diver { piece: 0, enter: V2::new(280.0, top), hover, leave: V2::new(320.0, top) }, ..v.clone() };
            let s = edited(&state, |s| s.visits = vec![v.clone()]);
            (100..100 + v.steps(&rig.terrain)).filter(|&k| diver_at(&v, &rig.terrain, k).is_none()).any(|k| {
                let mut c = rig.canvas();
                breath(&mut c, &rig.env(), &at_step(&s, k));
                !drawn(&c).is_empty()
            })
        });
        assert!(gone < end && went_on, "his last bubbles vanish with him");
    }
}
