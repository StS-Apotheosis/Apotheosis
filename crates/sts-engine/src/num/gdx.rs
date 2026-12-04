//! Java: com/badlogic/gdx/math/MathUtils.java (libGDX; the copy inside the game jar).
//!
//! Bytecode per helper, from `tools/javap.sh MathUtils <method>`; the constants are the class's
//! `BIG_ENOUGH_FLOOR = 16384.0d`, `BIG_ENOUGH_ROUND = 16384.5d` and `CEIL = 0.9999999d`
//! (`BIG_ENOUGH_CEIL = 16384.999999999996d` exists but no method in this version reads it):
//!
//! | method | bytecode |
//! |---|---|
//! | `floor(float)` | `f2d; ldc2_w 16384.0d; dadd; d2i; sipush 16384; isub` |
//! | `round(float)` | `f2d; ldc2_w 16384.5d; dadd; d2i; sipush 16384; isub` |
//! | `ceil(float)` | `sipush 16384; ldc2_w 16384.0d; fload; f2d; dsub; d2i; isub` |
//! | `floorPositive(float)` | `f2i` |
//! | `roundPositive(float)` | `ldc 0.5f; fadd; f2i` (a **float** add) |
//! | `ceilPositive(float)` | `f2d; ldc2_w 0.9999999d; dadd; d2i` (a **double** constant) |
//! | `lerp(float, float, float)` | `from + (to - from) * progress`: `fsub; fmul; fadd` |
//!
//! The final `isub` wraps in Java, so the helpers use `wrapping_sub`: for very negative input
//! `d2i` saturates to `i32::MIN` and `jfloor` returns `i32::MIN - 16384`, wrapped.

/// `MathUtils.floor(float)`: `(int)((double)v + 16384.0) - 16384`.
///
/// This is the true floor only for `v >= -16384`. Below that, `d2i` truncates a negative value
/// toward zero, so a non-integer gives floor + 1 (`jfloor(-16385.5) == -16385`). NaN gives
/// -16384.
#[inline]
pub fn jfloor(v: f32) -> i32 {
    ((f64::from(v) + 16384.0) as i32).wrapping_sub(16384)
}

/// `MathUtils.round(float)`: `(int)((double)v + 16384.5) - 16384`, i.e. halves round up.
///
/// Like [`jfloor`], only right for `v >= -16384.5`. NaN gives -16384.
#[inline]
pub fn jround(v: f32) -> i32 {
    ((f64::from(v) + 16384.5) as i32).wrapping_sub(16384)
}

/// `MathUtils.ceil(float)`: `16384 - (int)(16384.0 - (double)v)`.
///
/// Only right for `v <= 16384`. NaN gives 16384.
#[inline]
pub fn jceil(v: f32) -> i32 {
    16384i32.wrapping_sub((16384.0 - f64::from(v)) as i32)
}

/// `MathUtils.floorPositive(float)`: `(int)v`, truncation toward zero.
#[inline]
pub fn jfloor_positive(v: f32) -> i32 {
    v as i32
}

/// `MathUtils.roundPositive(float)`: `(int)(v + 0.5f)`, with the add done in `float`.
#[inline]
pub fn jround_positive(v: f32) -> i32 {
    (v + 0.5f32) as i32
}

/// `MathUtils.ceilPositive(float)`: `(int)((double)v + 0.9999999)`, with a `double` constant.
#[inline]
pub fn jceil_positive(v: f32) -> i32 {
    (f64::from(v) + 0.9999999f64) as i32
}

/// `MathUtils.lerp(float fromValue, float toValue, float progress)`:
/// `from + (to - from) * progress`, all in `float`, never fused.
#[inline]
pub fn gdx_lerp(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn documented_edges() {
        assert_eq!(jfloor(2.7), 2);
        assert_eq!(jfloor(-2.5), -3);
        assert_eq!(jfloor(-16385.5), -16385); // the BIG_ENOUGH quirk
        assert_eq!(jfloor(f32::NAN), -16384);
        assert_eq!(jfloor(f32::NEG_INFINITY), i32::MIN.wrapping_sub(16384));
        assert_eq!(jround(2.5), 3);
        assert_eq!(jround(-2.5), -2);
        assert_eq!(jceil(2.1), 3);
        assert_eq!(jceil(-2.9), -2);
        assert_eq!(jceil(f32::INFINITY), 16384i32.wrapping_sub(i32::MIN));
        assert_eq!(jround_positive(0.49999997), 1); // 0.49999997f + 0.5f rounds to 1.0f
        assert_eq!(jceil_positive(3.0), 3);
        assert_eq!(jceil_positive(3.0000002), 4);
    }

    #[test]
    fn slow_four_on_forty_five() {
        // SlowPower.atDamageReceive: damage * (1.0f + amount * 0.1f), then MathUtils.floor.
        let dmg = 45.0f32 * (1.0f32 + 4.0f32 * 0.1f32);
        assert_eq!(dmg, 63.0);
        assert_eq!(jfloor(dmg), 63);
    }
}
