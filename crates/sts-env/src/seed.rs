//! Episode seeds (DESIGN §8 "Seeding").
//!
//! - Training: `seed_{i,k} = splitmix64(master ^ splitmix64(i) ^ k)` with bit 63 cleared, for
//!   env `i`'s `k`-th training episode. It depends only on (master, i, k), never on threads.
//! - Evaluation and test sets have bit 63 set, so they are disjoint from training by
//!   construction; `env.set_seed_queue(i, seeds)` fixes their order per env.

/// Bit 63: set on evaluation/test seeds, clear on training seeds.
pub const EVAL_BIT: u64 = 1 << 63;

/// Salt separating the eval generator from the training one.
const EVAL_SALT: u64 = 0x6576_616c_5f73_6565; // "eval_see"

/// SplitMix64 (Steele, Lea, Flood 2014), the standard finaliser.
pub const fn splitmix64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Env `env`'s `k`-th training seed.
pub const fn train_seed(master: u64, env: u64, k: u64) -> u64 {
    splitmix64(master ^ splitmix64(env) ^ k) & !EVAL_BIT
}

/// The `j`-th seed of the evaluation set derived from `master`.
pub const fn eval_seed(master: u64, j: u64) -> u64 {
    splitmix64(splitmix64(master ^ EVAL_SALT) ^ j) | EVAL_BIT
}

pub const fn is_eval(seed: u64) -> bool {
    seed & EVAL_BIT != 0
}

/// A tiny splitmix64 stream (the env's auto-policy RNG; never a game stream).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SplitMix(pub u64);

impl SplitMix {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (`n > 0`), by 128-bit multiply (Lemire, without the rejection step:
    /// bias ≤ n / 2^64, irrelevant here).
    pub fn below(&mut self, n: u64) -> u64 {
        ((self.next_u64() as u128 * n as u128) >> 64) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix_reference_values() {
        // Reference: the first outputs of the SplitMix64 stream seeded with 0
        // (Vigna's splitmix64.c: x += golden; finalise).
        let mut s = SplitMix(0);
        assert_eq!(s.next_u64(), 0xe220_a839_7b1d_cdaf);
        assert_eq!(s.next_u64(), 0x6e78_9e6a_a1b9_65f4);
        assert_eq!(splitmix64(0), 0xe220_a839_7b1d_cdaf);
    }

    #[test]
    fn train_and_eval_are_disjoint() {
        for env in 0..64 {
            for k in 0..64 {
                assert!(!is_eval(train_seed(42, env, k)));
            }
        }
        for j in 0..4096 {
            assert!(is_eval(eval_seed(42, j)));
        }
    }

    #[test]
    fn train_seeds_distinct_over_a_grid() {
        let mut v: Vec<u64> = (0..256)
            .flat_map(|i| (0..256).map(move |k| train_seed(7, i, k)))
            .collect();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), 256 * 256);
    }
}
