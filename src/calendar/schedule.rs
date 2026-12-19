//! Per-segment event schedule.
use super::clock::LocalClock;
use crate::sim::Plant;
use crate::world::World;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Events {}

impl Events {
    pub fn is_empty(&self) -> bool {
        true
    }
    pub fn hash_into(&self, _h: &mut u64) {}
}

pub fn schedule(_clock: &LocalClock, _world: &World, _plants: &[Plant], _segment: u64) -> Events {
    Events::default()
}
