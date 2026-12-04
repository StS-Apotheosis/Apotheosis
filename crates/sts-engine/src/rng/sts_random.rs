//! Java: com/megacrit/cardcrawl/random/Random.java.
//!
//! Every public draw increments `counter` by exactly one and consumes exactly one draw from
//! the underlying generator (plus rejection-loop retries for bounded ints). Method names follow
//! the Java overloads. `counter` is a Java `int`, so `counter++` wraps (JLS §15.18.2): a spec's
//! RNG counters may be any non-negative `int`.

use super::xs128::Xs128;

/// The game's `Random`: a `RandomXS128` plus a call counter (persisted in saves).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StsRandom {
    xs: Xs128,
    pub counter: i32,
}

impl StsRandom {
    /// `new Random(Long seed)`.
    pub fn new(seed: i64) -> Self {
        Self {
            xs: Xs128::new(seed),
            counter: 0,
        }
    }

    /// `new Random(Long seed, int counter)`: replays `random(999)` `counter` times.
    pub fn with_counter(seed: i64, counter: i32) -> Self {
        let mut r = Self::new(seed);
        for _ in 0..counter {
            r.random(999);
        }
        r
    }

    /// A stream at a given generator state and counter: `copy()`'s
    /// `new RandomXS128(getState(0), getState(1))` plus the counter. The golden test's bridge
    /// sets a stream to the real game's after a frame-time hazard (python/sts_bridge).
    pub fn from_state(s0: i64, s1: i64, counter: i32) -> Self {
        Self {
            xs: Xs128::from_state(s0, s1),
            counter,
        }
    }

    /// `copy()`: same generator state and counter.
    pub fn copy(&self) -> Self {
        *self
    }

    /// `setCounter(target)` (:36-46): when `counter < target`, `target - counter` (a wrapping
    /// Java `int`) calls of `randomBoolean()`; otherwise nothing (Java logs an error).
    pub fn set_counter(&mut self, target: i32) {
        if self.counter < target {
            let count = target.wrapping_sub(self.counter);
            for _ in 0..count {
                self.random_boolean();
            }
        }
    }

    /// The raw generator, for the few call sites that use it directly (`RoomTypeAssigner`).
    pub fn raw(&mut self) -> &mut Xs128 {
        &mut self.xs
    }

    /// Generator state, for the canonical dump.
    pub fn state(&self) -> (i64, i64) {
        self.xs.state()
    }

    /// `random(int range)`: uniform in `[0, range]`.
    pub fn random(&mut self, range: i32) -> i32 {
        self.counter = self.counter.wrapping_add(1);
        self.xs.next_int_bounded(range.wrapping_add(1))
    }

    /// `random(int start, int end)`: uniform in `[start, end]`.
    pub fn random_range(&mut self, start: i32, end: i32) -> i32 {
        self.counter = self.counter.wrapping_add(1);
        start.wrapping_add(
            self.xs
                .next_int_bounded(end.wrapping_sub(start).wrapping_add(1)),
        )
    }

    /// `random(long range)`: `(long)(nextDouble() * range)`.
    pub fn random_long_range(&mut self, range: i64) -> i64 {
        self.counter = self.counter.wrapping_add(1);
        (self.xs.next_double() * range as f64) as i64
    }

    /// `random(long start, long end)`: `start + (long)(nextDouble() * (end - start))`.
    pub fn random_long_between(&mut self, start: i64, end: i64) -> i64 {
        self.counter = self.counter.wrapping_add(1);
        start.wrapping_add((self.xs.next_double() * end.wrapping_sub(start) as f64) as i64)
    }

    /// `randomLong()`.
    pub fn random_long(&mut self) -> i64 {
        self.counter = self.counter.wrapping_add(1);
        self.xs.next_long()
    }

    /// `randomBoolean()`.
    pub fn random_boolean(&mut self) -> bool {
        self.counter = self.counter.wrapping_add(1);
        self.xs.next_boolean()
    }

    /// `randomBoolean(float chance)`: `nextFloat() < chance`.
    pub fn random_boolean_chance(&mut self, chance: f32) -> bool {
        self.counter = self.counter.wrapping_add(1);
        self.xs.next_float() < chance
    }

    /// `random()`: float in `[0, 1)`.
    pub fn random_f(&mut self) -> f32 {
        self.counter = self.counter.wrapping_add(1);
        self.xs.next_float()
    }

    /// `random(float range)`: `nextFloat() * range` in f32.
    pub fn random_f_range(&mut self, range: f32) -> f32 {
        self.counter = self.counter.wrapping_add(1);
        self.xs.next_float() * range
    }

    /// `random(float start, float end)`: `start + nextFloat() * (end - start)` in f32.
    pub fn random_f_between(&mut self, start: f32, end: f32) -> f32 {
        self.counter = self.counter.wrapping_add(1);
        start + self.xs.next_float() * (end - start)
    }
}
