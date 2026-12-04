//! Java: java/util/Random.java and java/util/Collections.java (JDK) — `java.util.Random` (the 48-bit LCG) and `java.util.Collections.shuffle`, as used by the
//! game for pile shuffles (`new java.util.Random(shuffleRng.randomLong())`) and relic pools.
//! Algorithms follow the JDK specification, which fixes them exactly.

const MULTIPLIER: i64 = 0x5_DEEC_E66D;
const ADDEND: i64 = 0xB;
const MASK: i64 = (1 << 48) - 1;

/// `java.util.Random`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JavaUtilRandom {
    seed: i64,
}

impl JavaUtilRandom {
    /// `new Random(seed)`: scrambles the seed with the multiplier.
    pub fn new(seed: i64) -> Self {
        Self {
            seed: (seed ^ MULTIPLIER) & MASK,
        }
    }

    /// `next(bits)`: the top `bits` bits of the next LCG state, as a sign-extended int.
    fn next(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND) & MASK;
        (self.seed >> (48 - bits)) as i32
    }

    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }

    /// `nextInt(bound)`, including the power-of-two fast path. Panics if `bound <= 0`.
    pub fn next_int_bounded(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let mut r = self.next(31);
        let m = bound - 1;
        if bound & m == 0 {
            return ((bound as i64 * r as i64) >> 31) as i32;
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(m) >= 0 {
                return r;
            }
            u = self.next(31);
        }
    }

    /// `nextLong()`: `((long) next(32) << 32) + next(32)`.
    pub fn next_long(&mut self) -> i64 {
        let hi = (self.next(32) as i64) << 32;
        hi.wrapping_add(self.next(32) as i64)
    }

    pub fn next_boolean(&mut self) -> bool {
        self.next(1) != 0
    }
}

/// `Collections.shuffle(list, rnd)`: for `i` from `size` down to 2, swap `i-1` with `nextInt(i)`.
pub fn java_shuffle<T>(list: &mut [T], rnd: &mut JavaUtilRandom) {
    for i in (2..=list.len()).rev() {
        let j = rnd.next_int_bounded(i as i32) as usize;
        list.swap(i - 1, j);
    }
}
