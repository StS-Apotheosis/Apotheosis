//! Java: com/badlogic/gdx/math/RandomXS128.java (libGDX xorshift128+).
//!
//! Constants checked with `javap -c`: `nextDouble` multiplies by the double 2^-53 and
//! `nextFloat` by the double 2^-24 before `d2f`. The decompiled source prints both as float
//! literals, which is wrong.

/// libGDX `RandomXS128`: two 64-bit words of xorshift128+ state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Xs128 {
    s0: u64,
    s1: u64,
}

const NORM_DOUBLE: f64 = 1.0 / (1u64 << 53) as f64;
const NORM_FLOAT: f64 = 1.0 / (1u64 << 24) as f64;

/// `RandomXS128.murmurHash3`: the MurmurHash3 64-bit finalizer.
fn murmur_hash3(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd); // -49064778989728563L
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53); // -4265267296055464877L
    x ^ (x >> 33)
}

impl Xs128 {
    /// `new RandomXS128(seed)` → `setSeed(seed)`. A zero seed is replaced by `Long.MIN_VALUE`.
    pub fn new(seed: i64) -> Self {
        let seed = if seed == 0 { i64::MIN } else { seed };
        let s0 = murmur_hash3(seed as u64);
        Self {
            s0,
            s1: murmur_hash3(s0),
        }
    }

    /// `new RandomXS128(seed0, seed1)` / `setState`.
    pub fn from_state(s0: i64, s1: i64) -> Self {
        Self {
            s0: s0 as u64,
            s1: s1 as u64,
        }
    }

    /// `getState(0)`, `getState(1)`.
    pub fn state(&self) -> (i64, i64) {
        (self.s0 as i64, self.s1 as i64)
    }

    pub fn next_long(&mut self) -> i64 {
        let mut s1 = self.s0;
        let s0 = self.s1;
        self.s0 = s0;
        s1 ^= s1 << 23;
        self.s1 = s1 ^ s0 ^ (s1 >> 17) ^ (s0 >> 26);
        self.s1.wrapping_add(s0) as i64
    }

    /// `nextLong(long n)`: rejection sampling on `nextLong() >>> 1`. Panics if `n <= 0`
    /// (Java throws `IllegalArgumentException`).
    pub fn next_long_bounded(&mut self, n: i64) -> i64 {
        assert!(n > 0, "n must be positive");
        loop {
            let bits = ((self.next_long() as u64) >> 1) as i64;
            let value = bits % n;
            if bits.wrapping_sub(value).wrapping_add(n - 1) >= 0 {
                return value;
            }
        }
    }

    /// `nextInt(int n)` = `(int) nextLong(n)`.
    pub fn next_int_bounded(&mut self, n: i32) -> i32 {
        self.next_long_bounded(n as i64) as i32
    }

    pub fn next_double(&mut self) -> f64 {
        ((self.next_long() as u64) >> 11) as f64 * NORM_DOUBLE
    }

    pub fn next_float(&mut self) -> f32 {
        (((self.next_long() as u64) >> 40) as f64 * NORM_FLOAT) as f32
    }

    pub fn next_boolean(&mut self) -> bool {
        self.next_long() & 1 != 0
    }
}
