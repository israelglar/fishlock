//! The nine species and the numbers the sim and the renderer must agree on. The renderer builds
//! each sprite from `body`, `tail` and `height`, so a fish's `len` can never drift from its picture.

use crate::world::ART_MM;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Tetra,
    Silver,
    Clown,
    Tang,
    Butterfly,
    Idol,
    Parrot,
    Puffer,
    Angler,
}

pub struct SpeciesSpec {
    /// Body length, art px (the mockup's `L`).
    pub body: f64,
    /// Tail length at full spread, art px.
    pub tail: f64,
    /// Body height, art px (the mockup's `H`).
    pub height: f64,
    /// Cruise speed, mm/s (the mockup's speed in art px/s x 1.5).
    pub speed: f64,
}

/// Slowest and fastest a fish goes, as a share of its cruise speed (the mockup's clamp).
pub const MIN_SPEED: f64 = 0.65;
pub const MAX_SPEED: f64 = 1.35;

const fn spec(body: f64, tail: f64, height: f64, speed_art: f64) -> SpeciesSpec {
    SpeciesSpec { body, tail, height, speed: speed_art * ART_MM }
}

/// Indexed by `Species as usize`.
static SPECS: [SpeciesSpec; 9] = [
    spec(12.0, 3.0, 5.0, 23.0),  // Tetra
    spec(9.0, 2.0, 4.0, 30.0),   // Silver
    spec(17.0, 4.0, 10.0, 9.0),  // Clown
    spec(25.0, 6.0, 15.0, 15.0), // Tang
    spec(18.0, 4.0, 14.0, 12.0), // Butterfly
    spec(20.0, 4.0, 16.0, 11.0), // Idol
    spec(29.0, 6.0, 12.0, 16.0), // Parrot
    spec(17.0, 4.0, 13.0, 8.0),  // Puffer
    spec(24.0, 5.0, 18.0, 6.0),  // Angler
];

impl Species {
    pub const ALL: [Species; 9] = [
        Species::Tetra,
        Species::Silver,
        Species::Clown,
        Species::Tang,
        Species::Butterfly,
        Species::Idol,
        Species::Parrot,
        Species::Puffer,
        Species::Angler,
    ];

    pub fn spec(self) -> &'static SpeciesSpec {
        &SPECS[self as usize]
    }
}

impl SpeciesSpec {
    /// Nose to tail tip, mm.
    pub fn len(&self) -> f64 {
        (self.body + self.tail) * ART_MM
    }
    pub fn min_speed(&self) -> f64 {
        self.speed * MIN_SPEED
    }
    pub fn max_speed(&self) -> f64 {
        self.speed * MAX_SPEED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_indexed_by_the_enum() {
        for (i, s) in Species::ALL.iter().enumerate() {
            assert_eq!(*s as usize, i);
        }
    }

    #[test]
    fn lengths_and_speeds_follow_the_mockup() {
        assert_eq!(Species::Tetra.spec().len(), 22.5);
        assert_eq!(Species::Silver.spec().len(), 16.5);
        assert_eq!(Species::Parrot.spec().len(), 52.5);
        assert_eq!(Species::Tetra.spec().speed, 34.5);
        assert_eq!(Species::Angler.spec().speed, 9.0);
        let t = Species::Clown.spec();
        assert!((t.min_speed() - 0.65 * 13.5).abs() < 1e-9 && (t.max_speed() - 1.35 * 13.5).abs() < 1e-9);
    }
}
