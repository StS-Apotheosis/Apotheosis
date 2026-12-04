//! Java: (none; module index) — Java and libGDX numerics, bit-exact (DESIGN.md §5 "Numerics").
//!
//! Porting rules for game arithmetic, which these helpers exist to support:
//!
//! - Java `float` is `f32` and `double` is `f64`, with the same operation order and the same
//!   promotions. Check every numerics-critical method's bytecode with `tools/javap.sh Class
//!   method` (`fmul` vs `dmul`, `ldc` vs `ldc2_w`): the decompiled text can print a double
//!   constant as a float literal.
//! - Java's `(int)`/`(long)` casts (`f2i`, `d2i`, `f2l`, `d2l`) saturate and map NaN to 0, and so
//!   does Rust's `as`. Java's `i2f`/`l2f`/`l2d` round to nearest-even, and so does `as`.
//! - Java integer arithmetic wraps. Use `wrapping_*` exactly where Java can actually wrap (the
//!   helpers below do). Elsewhere an unexpected wrap panics only in a build with
//!   `overflow-checks` on: `cargo test` (the `test` profile) has them, but `cargo test
//!   --release` does not, so optimised test runs must turn them back on (a profile that
//!   inherits `release` with `overflow-checks = true`, or `--config
//!   profile.release.overflow-checks=true`).
//! - No FMA, no libm: the crate's `clippy.toml` bans `mul_add`, `powf`/`powi`, `sqrt`, the
//!   transcendental functions and Rust's own rounding functions. This module holds the only
//!   allowed `floor` call.
//! - Comparisons are written as Java writes them. `clippy.toml` also bans `f32::max`/`min`/
//!   `clamp`/`maximum`/`minimum`, `signum` and `total_cmp`: `max` and `min` ignore a NaN operand
//!   where Java's `if (tmp < 0.0F) tmp = 0.0F;` keeps it, `signum(0.0)` is 1 where Java's is 0,
//!   and `Float.compare` is [`java_float_compare`]. The game's `Math.min`/`Math.max` calls are
//!   all on `int`s, where `Ord::min`/`max` are exact.
//! - A NaN's bits are not reproducible (see [`canon_f32_bits`]): dumps and hashes of floats use
//!   `canon_f32_bits`, Java's `Float.floatToIntBits`, never raw bits.
//!
//! All helpers are checked bit-exactly against the jar by `tests/it/num_golden.rs` (goldens from
//! `cargo xtask golden-num`, generator `java/goldens/NumGolden.java`).
//!
//! What game logic uses from libGDX's `MathUtils` (grep of the logic packages) and where it lives:
//!
//! | `MathUtils` | here |
//! |---|---|
//! | `floor`, `round`, `ceil` | [`jfloor`], [`jround`], [`jceil`] |
//! | `floorPositive`, `roundPositive`, `ceilPositive` | [`jfloor_positive`], [`jround_positive`], [`jceil_positive`] (no call sites in the game; kept for completeness) |
//! | `lerp` | [`gdx_lerp`] (relic fly-ins, shop rug and hand; cosmetic or canonicalised) |
//! | `random(..)`, `randomBoolean(..)` on the global unseeded `RandomXS128` | the same formulas as the game's `Random` wrapper, so [`crate::rng::StsRandom`] reproduces them (golden-checked) |
//! | `cos`, `cosDeg` | not ported: every logic-package call site is render code driven by `System.currentTimeMillis` |
//!
//! From `java.lang.Math` the logic packages use `Math.round(float)` ([`java_math_round_f32`]; the
//! 8 logic sites in `AbstractDungeon.generateRoomTypes` and `AbstractChest.open` call the `float`
//! overload, javap-checked; 2 more are card text layout), `Math.min`/`Math.max` on `int`s only,
//! and `Math.abs(float)` in relic fly-ins and UI layout (`f32::abs` agrees except for a NaN's
//! sign bit, so it may be used). From `java.lang.Float` they use `Float.compare`
//! ([`java_float_compare`], in `MonsterInfo.compareTo`); [`canon_f32_bits`] is
//! `Float.floatToIntBits`.

mod gdx;
mod java;

pub use gdx::{gdx_lerp, jceil, jceil_positive, jfloor, jfloor_positive, jround, jround_positive};
pub use java::{canon_f32_bits, java_float_compare, java_math_round_f32};
