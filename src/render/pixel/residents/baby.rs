//! The babies behind their parent (spec 2.8): its species' small sprite at each of the sim's poses.
use super::super::canvas::Canvas;
use super::super::fish;
use super::super::plants::Env;
use crate::geom::V2;
use crate::sim::{Fish, State};

/// Swim frames baby `k` is ahead of its parent: never a whole number, so no two of them change frame together.
const BEATS_AHEAD: [f64; 2] = [1.4, 2.7];

pub(super) fn draw(c: &mut Canvas, e: &Env, state: &State) {
    let Some(b) = &state.babies else { return };
    let Some(parent) = state.fish.get(b.parent).filter(|f| f.species == b.species) else { return };
    for (k, ahead) in (0..b.count).zip(BEATS_AHEAD) {
        let Some((pos, facing)) = b.pose(k, &state.terrain, state.local_step) else { continue };
        let baby = Fish { facing, phase: parent.phase + ahead, ..Fish::new(b.species, pos, V2::ZERO) };
        let (x, y) = (e.f.u(pos.x), (pos.y - e.f.oy) / e.f.ky);
        fish::draw_baby(c, &baby, state.time(), x, y, e.light, &|row| e.f.t(e.f.row_y(row)));
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{forced_sim, incremental_equals_full_with};
    use super::*;
    use crate::render::pixel::events::tests::{canvas, differing};
    use crate::render::pixel::plants::tests::{vp_of, with_env, world_of};
    use crate::sim::{ResidentKind, Sim};
    use crate::world::World;

    /// Docked seed 2 forced: two baby Tangs (`fishlock residents --fixture docked --seed 2 --resident baby`).
    const SEED: u64 = 2;

    fn sim_at(world: &World, step: u64) -> Sim {
        forced_sim(world, SEED, step, &[ResidentKind::Baby])
    }

    /// The cells of screen `i` that the babies change.
    fn changed(world: &World, i: usize, on: &State) -> Vec<(i32, i32)> {
        let mut off = on.clone();
        off.babies = None;
        differing(&canvas(world, i, on, 12.0), &canvas(world, i, &off, 12.0))
    }

    #[test]
    fn a_baby_draws_only_near_its_pose_and_nothing_before_it_has_one() {
        let world = world_of("docked");
        let delay = sim_at(&world, 0).state.babies.expect("babies").delay;
        // Before any baby has a pose, with one out, and with both.
        for (step, out) in [(delay - 1, 0), (2 * delay - 1, 1), (900, 2)] {
            let on = sim_at(&world, step).state;
            let b = on.babies.as_ref().expect("babies");
            let poses: Vec<V2> = (0..b.count).filter_map(|k| b.pose(k, &on.terrain, step)).map(|p| p.0).collect();
            assert_eq!(poses.len(), out, "step {step}");
            let mut drawn = vec![0; out];
            for i in 0..world.screens.len() {
                let diff = changed(&world, i, &on);
                // Half a baby Tang is 7 x 5 cells.
                let boxes: Vec<(f64, f64)> = with_env(&on, &vp_of(&world, i), |_, e| poses.iter().map(|p| (e.f.u(p.x), (p.y - e.f.oy) / e.f.ky)).collect());
                for &(x, y) in &diff {
                    let near = boxes.iter().position(|b| (f64::from(x) + 0.5 - b.0).abs() <= 9.0 && (f64::from(y) + 0.5 - b.1).abs() <= 7.0);
                    let Some(k) = near else { panic!("screen {i} step {step}: ({x},{y}) away from {boxes:?}") };
                    drawn[k] += 1;
                }
            }
            assert!(drawn.iter().all(|&n| n >= 30), "step {step}: the babies changed {drawn:?} cells");
        }
    }

    #[test]
    fn a_puffer_baby_never_puffs_up_near_the_shark() {
        use crate::sim::{fear, forced_visit, shark_at, Species, VisitorKind};
        let world = world_of("docked");
        let mut st = sim_at(&world, 900).state;
        let (visit, step) = forced_visit(&world, &st.terrain, &st.scene, VisitorKind::Shark, 0.3, 900).expect("a shark");
        st.local_step = step;
        let shark = shark_at(std::slice::from_ref(&visit), &st.terrain, step).expect("crossing");
        // Babies of a pufferfish 100 mm under the shark; the parent itself is far off.
        let b = st.babies.as_mut().expect("babies");
        b.species = Species::Puffer;
        b.trail.iter_mut().for_each(|t| *t = (shark + V2::new(0.0, 100.0), 1.0));
        let parent = b.parent;
        st.fish[parent] = Fish::new(Species::Puffer, V2::new(st.terrain.x_max, shark.y), V2::ZERO);
        let near = super::super::tests::edited(&st, |s| s.visits = vec![visit]);
        let none = super::super::tests::edited(&st, |s| s.visits.clear());
        let (pos, _) = near.babies.as_ref().and_then(|b| b.pose(0, &near.terrain, step)).expect("a pose");
        assert_eq!(fear(shark_at(&near.scene.visits, &near.terrain, step), pos), 1.0);
        let screen = world.screens.iter().position(|s| s.visible.contains(pos)).expect("on a screen");
        let cells = changed(&world, screen, &none);
        assert!(cells.len() >= 30, "{} cells of babies", cells.len());
        assert_eq!(changed(&world, screen, &near), cells);
    }

    #[test]
    fn incremental_equals_full_while_the_parent_turns_round() {
        let world = world_of("docked");
        let mut sim = sim_at(&world, 900);
        let (delay, parent) = sim.state.babies.as_ref().map(|b| (b.delay, b.parent)).expect("babies");
        let faced = sim.state.fish[parent].facing.signum();
        let turn = (901..9000).find(|&s| {
            sim.advance_to(s);
            sim.state.fish[parent].facing.signum() != faced
        });
        let (turn, x) = (turn.expect("a turn"), sim.state.fish[parent].pos.x);
        // As the parent turns, and as each baby gets to that point.
        let ranges = [0, delay, 2 * delay].map(|lag| (turn + lag - 8, turn + lag + 2));
        let n = incremental_equals_full_with(&world, 12.0, &ranges, |e| e.sees(x, 0.0), &|s| sim_at(&world, s));
        assert!(n >= ranges.len(), "no screen shows the turn at {x}");
    }
}
