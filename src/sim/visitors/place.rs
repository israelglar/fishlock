//! Where a visitor that does not just cross fits in the scene.

use crate::geom::V2;
use crate::sim::floor_plan::{distinct, FloorPlan};
use crate::sim::place::open_ground;
use crate::sim::{PieceKind, Scene};
use crate::terrain::Terrain;
use crate::world::{Screen, World};

use super::{Detail, Visit, RARE_MIN_WIDTH};

/// Floor a lying bottle takes, mm.
pub(super) const BOTTLE_W: f64 = 30.0;
/// A vent keeps this far from it, and its ground varies at most this much, mm.
const VENT_CLEAR: f64 = 10.0;
const BOTTLE_VAR: f64 = 6.0;

/// Floor the anchor needs, mm.
pub(super) const ANCHOR_W: f64 = 20.0;
/// An anchor comes down at least this far from a lying bottle, mm.
const BOTTLE_CLEAR: f64 = 40.0;
/// From the boat's centre forward to its anchor, and from it to either end of its hull, mm.
pub(super) const BOW: f64 = 72.0;
const HULL_HALF: f64 = 80.0;
/// A screen whose top is at most this far under the waterline shows the surface, mm.
const SURFACE_SHOWN: f64 = 12.0;
/// The dolphins dive where the ground is at least this far under the surface, mm, their centre at least this far
/// inside the screen (half of what a whole dive takes).
const DIVE_WATER: f64 = 150.0;
const DIVE_HALF: f64 = 138.0;

/// The column (mm) for a thing `width` wide: the middle of one of the slots of free floor with open water up to the
/// surface that pass `ok` (given that middle), picked by a roll in 0..1. None when there is none.
fn column(world: &World, terrain: &Terrain, scene: &Scene, width: f64, roll: f64, ok: &dyn Fn(f64) -> bool) -> Option<f64> {
    let mut plan = FloorPlan::new(world, terrain);
    plan.reserve_scene(scene);
    // `ok` first: `open_ground` is the costly test.
    let open = |a: f64, b: f64| {
        ok((a + b) / 2.0) && terrain.ground_range(a, b).is_some_and(|(_, low)| low > terrain.surface && open_ground(terrain, a, b, low - terrain.surface, BOTTLE_VAR))
    };
    let slots = distinct(plan.slots(width, 0.0, None, &open));
    let i = ((roll * slots.len() as f64) as usize).min(slots.len().checked_sub(1)?);
    Some(slots[i] + width / 2.0)
}

/// The column the bottle sinks in, not over a vent.
pub(super) fn bottle_column(world: &World, terrain: &Terrain, scene: &Scene, roll: f64) -> Option<f64> {
    let clear = BOTTLE_W / 2.0 + VENT_CLEAR;
    column(world, terrain, scene, BOTTLE_W, roll, &|x| scene.vents.iter().all(|&v| (v - x).abs() > clear))
}

/// The column the anchor comes down in: the boat, stopped with its bow over it, is wholly in the tank, and no bottle
/// of an `earlier` slot is near.
pub(super) fn anchor_column(world: &World, terrain: &Terrain, scene: &Scene, earlier: &[Visit], left_to_right: bool, roll: f64) -> Option<f64> {
    let ahead = if left_to_right { BOW } else { -BOW };
    column(world, terrain, scene, ANCHOR_W, roll, &|x| {
        (terrain.x_min + HULL_HALF..=terrain.x_max - HULL_HALF).contains(&(x - ahead))
            && earlier.iter().all(|v| !matches!(v.detail, Detail::Bottle { x: b } if (b - x).abs() < BOTTLE_CLEAR))
    })
}

/// Whether the waterline's underside is seen on the screen.
pub(super) fn shows_surface(terrain: &Terrain, s: &Screen) -> bool {
    !s.mirror && s.visible.y <= terrain.surface + SURFACE_SHOWN
}

/// The centres of the three dives: the x-ranges in which a whole dive is on one screen, laid end to end from left to
/// right and split in three, one roll each, counted from the side the pod comes from. None when no screen can hold a
/// dive.
pub(super) fn dive_centres(world: &World, terrain: &Terrain, left_to_right: bool, rolls: [f64; 3]) -> Option<[f64; 3]> {
    let mut ranges: Vec<(f64, f64)> = world
        .screens
        .iter()
        .filter(|s| shows_surface(terrain, s) && s.visible.w >= RARE_MIN_WIDTH)
        .filter(|s| terrain.ground_range(s.visible.x, s.visible.right()).is_some_and(|(top, _)| top - terrain.surface >= DIVE_WATER))
        .map(|s| (s.visible.x + DIVE_HALF, s.visible.right() - DIVE_HALF))
        .collect();
    ranges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let length: f64 = ranges.iter().map(|(a, b)| b - a).sum();
    let at = |mut d: f64| {
        for &(a, b) in &ranges {
            if d <= b - a {
                return Some(a + d);
            }
            d -= b - a;
        }
        ranges.last().map(|r| r.1)
    };
    let mut cx = [0.0; 3];
    for (k, (x, roll)) in cx.iter_mut().zip(rolls).enumerate() {
        let d = (k as f64 + roll) / 3.0 * length;
        *x = at(if left_to_right { d } else { length - d })?;
    }
    Some(cx)
}

/// The diver hovers this far beside the chest's middle and this far over its ground, mm, at least `HOVER_WATER` under
/// the surface.
const HOVER_BESIDE: f64 = 28.0;
const HOVER_OVER: f64 = 45.0;
const HOVER_WATER: f64 = 60.0;
/// How much further out than the hover point he may cross the surface, mm, the furthest tried first.
const WAY_OUT: [f64; 5] = [160.0, 120.0, 80.0, 40.0, 0.0];
/// Water his line needs to either side and below, and how far inside the tank it stays, mm.
const WAY_CLEAR: f64 = 12.0;
const WAY_INSIDE: f64 = 15.0;

/// Whether the straight line from `a` to `b` is a way for the diver.
pub(super) fn clear_way(terrain: &Terrain, a: V2, b: V2) -> bool {
    let inside = terrain.x_min + WAY_INSIDE..=terrain.x_max - WAY_INSIDE;
    let water = |p: V2| terrain.wall(p.x, p.y).is_none() && p.y < terrain.ground(p.x);
    // A look every 2 mm or less; the line is at most a tank's depth and 160 mm long.
    let n = ((b - a).len() / 2.0).ceil().clamp(1.0, 1.0e4) as u32;
    inside.contains(&a.x)
        && inside.contains(&b.x)
        && (0..=n).all(|i| {
            let p = a + (b - a) * (f64::from(i) / f64::from(n));
            [V2::new(-WAY_CLEAR, 0.0), V2::new(WAY_CLEAR, 0.0), V2::new(0.0, WAY_CLEAR)].into_iter().all(|d| water(p + d))
        })
}

/// Where his line from `hover` crosses the surface, `d` further left (`side` -1) or right (1) than `from`, the hover
/// point of that side of the chest.
fn surface_end(terrain: &Terrain, hover: V2, from: f64, side: f64) -> Option<V2> {
    WAY_OUT.into_iter().map(|d| V2::new(from + side * d, terrain.surface)).find(|&end| clear_way(terrain, end, hover))
}

/// The diver's way to the scene's chest: whether he comes from the left (the side asked for, else the other) and his
/// `Detail`. None without a chest, or without a way down to it.
pub(super) fn diver_way(terrain: &Terrain, scene: &Scene, from_left: bool) -> Option<(bool, Detail)> {
    let (piece, chest) = scene.pieces.iter().enumerate().find(|(_, p)| p.kind == PieceKind::Chest)?;
    [from_left, !from_left].into_iter().find_map(|from_left| {
        let side = if from_left { -1.0 } else { 1.0 };
        let hover = V2::new(chest.x + side * HOVER_BESIDE, terrain.ground(chest.x) - HOVER_OVER);
        if !(hover.y - terrain.surface >= HOVER_WATER) {
            return None;
        }
        let enter = surface_end(terrain, hover, hover.x, side)?;
        // Over the chest and up the other side; blocked: back the way he came.
        let leave = surface_end(terrain, hover, chest.x - side * HOVER_BESIDE, -side).unwrap_or(enter);
        Some((from_left, Detail::Diver { piece, enter, hover, leave }))
    })
}
