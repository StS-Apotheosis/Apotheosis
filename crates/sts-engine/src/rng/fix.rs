//! Java: (none: not the game's code) — the seeding of the **RNG Fix** mod (Steam Workshop 2181005326, `rngFix.jar` 1.0 by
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
//! run new.) The mod's source: github.com/nferris165/RngFix (MIT; NOTICE.md). The engine's side came as the public
//! repository's pull request #2 (by DarthCalculus).
//!
//! **Play only: never on in training, and the training code bit for bit** (the project's rule, 2026-12-05). The
//! mode is behind the Cargo feature `rng-fix`. Without the feature (every build of the development repository:
//! what trains, what its CI and oracle gate) [`enabled`] is a constant `false`, [`set`] does not exist and the
//! branches at the call sites compile away: the engine is the game's own, and nothing at run time can change
//! that. With it (the released engine package alone: the release's `engine/pyproject.toml`) the mode is off
//! until [`set`] turns it on for the process; the engine reads no environment, and only the bridge makes the
//! call (`sts_bridge.rngfix`; the released wheel's smoke test flips it on and off once). The seeds below are
//! plain functions in every build, so the default suite checks them against the game's own `Random`.

use super::{Stream, StsRandom, Xs128};

/// Whether this build has the mode at all (the Cargo feature `rng-fix`).
pub const COMPILED: bool = cfg!(feature = "rng-fix");

#[cfg(feature = "rng-fix")]
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether runs are seeded as the RNG Fix mod seeds them: [`set`]'s last word, off at the process's start.
#[cfg(feature = "rng-fix")]
#[inline]
pub fn enabled() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether runs are seeded as the RNG Fix mod seeds them: never, in a build without the feature `rng-fix`.
#[cfg(not(feature = "rng-fix"))]
#[inline(always)]
pub const fn enabled() -> bool {
    false
}

/// Turns the mod's seeding on or off for every game made from now on in this process (a build with the feature
/// `rng-fix` only).
#[cfg(feature = "rng-fix")]
pub fn set(on: bool) {
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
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
        Stream::MonsterHpRng
            | Stream::AiRng
            | Stream::ShuffleRng
            | Stream::CardRandomRng
            | Stream::MiscRng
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

/// What the `?` room's roll duplicate is seeded with (`nextRoomTransition`, :1885).
pub fn event_roll_base(seed: i64) -> i64 {
    if enabled() {
        event_roll_seed(seed)
    } else {
        seed
    }
}

/// What `EventRoom.onPlayerEntry`'s duplicate is seeded with (J:rooms/EventRoom.java:20).
pub fn event_pick_base(seed: i64) -> i64 {
    if enabled() {
        event_pick_seed(seed)
    } else {
        seed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mod's seeds by the game's own class: `com.megacrit.cardcrawl.random.Random` of the pinned jar running
    /// the mod's expressions (`gen = new Random(seed)` and twelve `gen.random.nextLong()`; `new Random(seed,
    /// 1)`, `(seed, 14)` and `(seed, 13)` then `.random.nextLong()`), 2026-12-05. (run seed, the twelve streams'
    /// seeds in the mod's order, the `?` roll's, the event pick's, Neow's.)
    #[allow(clippy::type_complexity)]
    const GAME: [(i64, [i64; 12], i64, i64, i64); 4] = [
        (
            1,
            [
                3787875997830008111,
                7110081793310507210,
                -2833066636294175240,
                6427185811373906065,
                -857044592549396973,
                -3200417760416941377,
                -7392127685171910489,
                4775766905037017768,
                2263543422828414761,
                4961636499666507816,
                -4225648566501127036,
                8242634486574294640,
            ],
            7110081793310507210,
            -7872591797522791567,
            -2023414454167958007,
        ),
        (
            -7,
            [
                -6099666240494907412,
                6258828896178789535,
                -7262792230091128676,
                3505643303192111989,
                1843443875684097278,
                -2069166549030936011,
                -2178375307070245665,
                -381647411914374859,
                9150696365906294561,
                -6156052586133625164,
                4032250872530756109,
                8673280340527430730,
            ],
            6258828896178789535,
            -3429152302881513590,
            -1357627210175998271,
        ),
        (
            0,
            [
                2940871956904845945,
                -1645442809927433695,
                -890117169686220111,
                -4163609976294081632,
                7191125066339934462,
                -993471160785920480,
                -7532253847723562732,
                5123418205284723448,
                3122652178875862358,
                -1263653797888862754,
                -3045380438366451168,
                -4695148942621039833,
            ],
            -1645442809927433695,
            7361903098778655311,
            3897791457941150753,
        ),
        (
            4253216546879872405,
            [
                3904788088299441657,
                3257214942360793569,
                -1361044140351022577,
                -7376192489410540732,
                -6349783666610811054,
                918579005183826262,
                -5660336696120740545,
                -3222749298844785658,
                9219769199201171754,
                6980518413110423641,
                -9192374566361837790,
                -2512505783671047592,
            ],
            3257214942360793569,
            -2736377569481317735,
            -6723665179311015894,
        ),
    ];

    #[test]
    fn the_seeds_are_the_games_own_random_running_the_mods_expressions() {
        for (seed, streams, roll, pick, neow) in GAME {
            assert_eq!(stream_seeds(seed), streams, "seed {seed}");
            assert_eq!(event_roll_seed(seed), roll, "seed {seed}");
            assert_eq!(event_pick_seed(seed), pick, "seed {seed}");
            assert_eq!(neow_seed(seed), neow, "seed {seed}");
        }
    }

    /// Without the feature the mode is off for good: the seeds every stream is built from are the game's.
    #[cfg(not(feature = "rng-fix"))]
    #[test]
    fn without_the_feature_every_base_is_the_games() {
        const _: () = assert!(!COMPILED && !enabled());
        for st in Stream::ALL {
            let per_floor = matches!(
                st,
                Stream::MonsterHpRng
                    | Stream::AiRng
                    | Stream::ShuffleRng
                    | Stream::CardRandomRng
                    | Stream::MiscRng
            );
            assert_eq!(base(41, st, 9), if per_floor { 50 } else { 41 }, "{st:?}");
        }
        assert_eq!(neow_base(41), 41);
        assert_eq!(event_roll_base(41), 41);
        assert_eq!(event_pick_base(41), 41);
    }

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
