//! The birthday heart (spec 3.4): at the start of a scheduled window the sim picks a schooling species, a centre and up
//! to 30 fish and gives each fish a point on a heart curve; the fish gather there, hold, then scatter. The run lives in
//! `State::heart` (hashed) until its hold ends. Pure: decided from the fish positions, no RNG.
use super::STEP_HZ;

/// The gather (6 s) and the hold (5 s): a window is their sum.
pub const HEART_GATHER_STEPS: u64 = 6 * STEP_HZ;
pub const HEART_HOLD_STEPS: u64 = 5 * STEP_HZ;
