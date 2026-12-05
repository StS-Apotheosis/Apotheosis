//! Not Java of the game: the seeding of the **RNG Fix** mod (Steam Workshop 2181005326, `rngFix.jar` 1.0 by
//! Nichilas; read from its classes `rngFix.patches.seedFixPatch`, `eventRngPatch` and `neowPatch`), for a run of
//! the real game played with that mod beside the bridge. The game seeds every stream with `Settings.seed` (or
//! `seed + floorNum`), so the streams' draws are correlated; the mod gives each stream a seed of its own, drawn
//! from `gen = new Random(Settings.seed)` with `gen.random.nextLong()`:
//!
//! - `generateSeeds` (postfix): `monsterRng`, `eventRng`, `merchantRng`, `cardRng`, `treasureRng`, `relicRng`,
//!   `potionRng`, `monsterHpRng`, `aiRng`, `shuffleRng`, `cardRandomRng`, `miscRng` = `new Random(nextLong())`,
//!   the 1st to the 12th, in this order (the mod's, not `generateSeeds`' own). `mapRng` is not touched.
//! - `nextRoomTransition`, right after the game's per-floor reseed (the insert sits at the first read of
//!   `saveFile.post_combat`): `monsterHpRng`, `aiRng`, `shuffleRng`, `cardRandomRng`, `miscRng` = `new
//!   Random(nextLong() + floorNum)`, the 8th to the 12th (seven are drawn and thrown away first).
//! - `nextRoomTransition`, the `?` room's roll: `eventRngDuplicate = new Random(new Random(Settings.seed,
//!   1).random.nextLong(), eventRng.counter)`: the 2nd, `eventRng`'s own seed, so still its duplicate.
//! - `EventRoom.onPlayerEntry`: `eventRngDuplicate = new Random(new Random(Settings.seed, 14).random.nextLong(),
//!   eventRng.counter)`: the 15th, a stream of its own for which event it is.
//! - `NeowEvent.blessing` (and `dailyBlessing`): `rng = new Random(new Random(Settings.seed, 13).random
//!   .nextLong())`: the 14th.
//!
//! (`loadSeeds`' postfix, a continued save, is the first seven with the save's counters: the bridge starts every
//! run new.) On when the process's environment has `SELF_STS_RNG_FIX=1`, or after [`set`]; off, the engine is the
//! game's own, bit for bit as before.

use super::{Stream, StsRandom, Xs128};
use std::sync::atomic::{AtomicU8, Ordering};

/// 0: not read yet; 1: off; 2: on.
static MODE: AtomicU8 = AtomicU8::new(0);

/// Whether runs are seeded as the RNG Fix mod seeds them.
pub fn enabled() -> bool {
    match MODE.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => {
            let on = std::env::var("SELF_STS_RNG_FIX").is_ok_and(|v| v == "1");
            MODE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
    }
}

/// Turns the mod's seeding on or off for every game made from now on in this process.
pub fn set(on: bool) {
    MODE.store(if on { 2 } else { 1 }, Ordering::Relaxed);
}

/// The first twelve `nextLong()` of `new Random(seed)`'s generator: the seeds of `monsterRng`, `eventRng`,
/// `merchantRng`, `cardRng`, `treasureRng`, `relicRng`, `potionRng`, `monsterHpRng`, `aiRng`, `shuffleRng`,
/// `cardRandomRng`, `miscRng`, in this order.
pub fn stream_seeds(seed: i64) -> [i64; 12] {
    let mut xs = Xs128::new(seed);
    let mut out = [0i64; 12];
    for s in &mut out {
        *s = xs.next_long();
    }
    out
}

/// `new Random(seed, counter).random.nextLong()`.
fn after(seed: i64, counter: i32) -> i64 {
    StsRandom::with_counter(seed, counter).raw().next_long()
}

/// The seed of the `?` room's roll duplicate (`eventRng`'s own).
pub fn event_roll_seed(seed: i64) -> i64 {
    after(seed, 1)
}

/// The seed of `EventRoom.onPlayerEntry`'s duplicate.
pub fn event_pick_seed(seed: i64) -> i64 {
    after(seed, 14)
}

/// The seed of `NeowEvent.rng`.
pub fn neow_seed(seed: i64) -> i64 {
    after(seed, 13)
}

/// What stream `st` is seeded with on floor `floor_num` of a run of `seed`: the mod's when it is on, else the
/// game's (`seed`, or `seed + floorNum` for the five per-floor streams). Not for `mapRng` (the act's own seed)
/// nor `neowRng` ([`neow_base`]).
pub fn base(seed: i64, st: Stream, floor_num: i32) -> i64 {
    let per_floor = matches!(
        st,
        Stream::MonsterHpRng | Stream::AiRng | Stream::ShuffleRng | Stream::CardRandomRng | Stream::MiscRng
    );
    if !enabled() {
        return if per_floor {
            seed.wrapping_add(floor_num as i64)
        } else {
            seed
        };
    }
    let k = stream_seeds(seed);
    let i = match st {
        Stream::MonsterRng => 0,
        Stream::EventRng => 1,
        Stream::MerchantRng => 2,
        Stream::CardRng => 3,
        Stream::TreasureRng => 4,
        Stream::RelicRng => 5,
        Stream::PotionRng => 6,
        Stream::MonsterHpRng => 7,
        Stream::AiRng => 8,
        Stream::ShuffleRng => 9,
        Stream::CardRandomRng => 10,
        Stream::MiscRng => 11,
        Stream::MapRng | Stream::NeowRng => return seed,
    };
    if per_floor {
        k[i].wrapping_add(floor_num as i64)
    } else {
        k[i]
    }
}

/// What `NeowEvent.rng` is seeded with.
pub fn neow_base(seed: i64) -> i64 {
    if enabled() { neow_seed(seed) } else { seed }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The counted constructor's `random(999)` draws one `nextLong()` each (but for a rejection, once in 10^16):
    /// the three seeds are the 2nd, 14th and 15th of the generator.
    #[test]
    fn the_counted_seeds_are_the_generators_draws() {
        for seed in [1i64, -7, 0x1A2B3C, i64::MAX] {
            let mut xs = Xs128::new(seed);
            let draws: Vec<i64> = (0..15).map(|_| xs.next_long()).collect();
            assert_eq!(event_roll_seed(seed), draws[1]);
            assert_eq!(neow_seed(seed), draws[13]);
            assert_eq!(event_pick_seed(seed), draws[14]);
            assert_eq!(stream_seeds(seed)[..], draws[..12]);
        }
    }
}
