//! Java: (none; module index) — randomness, bit-exact with the game: libGDX `RandomXS128`, the game's counting `Random`
//! wrapper, and `java.util.Random` + `Collections.shuffle`. Checked against goldens recorded
//! from the jar (`tests/it/rng_golden.rs`). [`RngBundle`] holds a run's streams; game code draws
//! through [`crate::draw`] (the `rng!` macro), which records the call under the `trace` feature.

mod bundle;
pub mod fix;
mod java_util;
mod sts_random;
mod xs128;

pub use bundle::{RngBundle, Stream};
pub use java_util::{JavaUtilRandom, java_shuffle};
pub use sts_random::StsRandom;
pub use xs128::Xs128;
