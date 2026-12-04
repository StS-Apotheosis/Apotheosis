//! Java: java/lang/Math.java and java/lang/Float.java (JDK).

use std::cmp::Ordering;

/// `Math.round(float)`: the closest `int`, ties toward positive infinity. NaN gives 0, and values
/// outside the `int` range saturate.
///
/// Since JDK 8 (JDK-8010430) the JDK computes the exact `floor(v + 1/2)` with integer operations
/// on the float's bits. Earlier JDKs computed `floor(v + 0.5f)` with a float add, which is wrong
/// for odd integers above 2^23 (`8388609f` gave 8388610) and, before a JDK 7 special case, for
/// `0.49999997f` (gave 1). The jar's classes are version 52, so the game runs on Java 8 or later,
/// and the goldens come from JDK 25: all use the exact definition, which this function computes:
///
/// `v as f64 + 0.5` is exact for every finite `f32` below 2^52 in magnitude (the operands'
/// significant bits span at most 53 bits), except that for `|v| < 2^-30` it can round, which
/// still leaves the sum strictly between 0 and 1. So `floor` of it is the exact
/// `floor(v + 1/2)`. Above 2^52 the float is an integer far outside the `int` range, and the
/// saturating `as i32` gives the same answer as Java; NaN and the infinities fall through
/// `floor` unchanged and `as i32` maps them like Java's `f2i`.
///
/// Rust's `f32::round` is not a substitute: it rounds ties away from zero (`-2.5 → -3`).
#[inline]
pub fn java_math_round_f32(v: f32) -> i32 {
    // The only floor call in the engine (clippy.toml bans it elsewhere). floor is exact.
    #[allow(clippy::disallowed_methods)]
    let r = (f64::from(v) + 0.5).floor();
    r as i32
}

/// `Float.floatToIntBits(v)`: the raw bits, except that every NaN becomes the canonical
/// `0x7fc00000`.
///
/// Use it wherever float bits leave the engine or are compared across machines: canonical
/// dumps, state hashes, goldens. A NaN's sign and payload are not reproducible. x86 produces the
/// negative default NaN `0xffc00000` where arm64 produces `0x7fc00000`, and a HotSpot JVM on
/// x86 even gives different NaN bits for the same `float` expression depending on which JIT
/// tier ran it (measured on sts, JDK 25, with `MathUtils.lerp`'s `from + (to - from) * t`).
/// Only the NaN-ness is part of Java's semantics, and this keeps exactly that.
#[inline]
pub fn canon_f32_bits(v: f32) -> u32 {
    if v.is_nan() { 0x7fc0_0000 } else { v.to_bits() }
}

/// `Float.compare(a, b)`, the order behind `MonsterInfo.compareTo` (encounter weights sorted by
/// `Collections.sort` in `MonsterInfo.normalizeWeights`).
///
/// Numerical order, except that `-0.0 < 0.0`, and NaN equals itself and is greater than
/// everything else, `+inf` included. The JDK's code, ported literally: `<`, then `>`, then a
/// signed comparison of `floatToIntBits`. `partial_cmp` differs on zeros and NaN, and
/// `f32::total_cmp` orders a negative NaN below `-inf` and distinguishes NaN payloads.
#[inline]
pub fn java_float_compare(a: f32, b: f32) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else {
        (canon_f32_bits(a) as i32).cmp(&(canon_f32_bits(b) as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_bits_and_compare() {
        assert_eq!(canon_f32_bits(f32::from_bits(0xffc0_0000)), 0x7fc0_0000);
        assert_eq!(canon_f32_bits(f32::from_bits(0x7f80_0001)), 0x7fc0_0000);
        assert_eq!(canon_f32_bits(-0.0), 0x8000_0000);
        assert_eq!(canon_f32_bits(1.5), 1.5f32.to_bits());
        assert_eq!(java_float_compare(-0.0, 0.0), Ordering::Less);
        assert_eq!(java_float_compare(0.0, -0.0), Ordering::Greater);
        assert_eq!(
            java_float_compare(f32::NAN, f32::INFINITY),
            Ordering::Greater
        );
        assert_eq!(
            java_float_compare(f32::NEG_INFINITY, -f32::NAN),
            Ordering::Less
        );
        assert_eq!(java_float_compare(-f32::NAN, f32::NAN), Ordering::Equal);
        assert_eq!(java_float_compare(1.0, 2.0), Ordering::Less);
    }

    #[test]
    fn known_cases() {
        assert_eq!(java_math_round_f32(0.49999997), 0);
        assert_eq!(java_math_round_f32(0.5), 1);
        assert_eq!(java_math_round_f32(2.5), 3);
        assert_eq!(java_math_round_f32(-2.5), -2);
        assert_eq!(java_math_round_f32(-0.5), 0);
        assert_eq!(java_math_round_f32(-0.50000006), -1);
        assert_eq!(java_math_round_f32(8_388_609.0), 8_388_609);
        assert_eq!(java_math_round_f32(-8_388_609.0), -8_388_609);
        assert_eq!(java_math_round_f32(f32::NAN), 0);
        assert_eq!(java_math_round_f32(f32::INFINITY), i32::MAX);
        assert_eq!(java_math_round_f32(f32::NEG_INFINITY), i32::MIN);
        assert_eq!(java_math_round_f32(3.0e9), i32::MAX);
        assert_eq!(java_math_round_f32(-3.0e9), i32::MIN);
        assert_eq!(java_math_round_f32(f32::from_bits(1)), 0); // smallest subnormal
        assert_eq!(java_math_round_f32(-f32::from_bits(1)), 0);
    }
}
