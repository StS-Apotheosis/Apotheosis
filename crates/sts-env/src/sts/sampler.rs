//! Episode samplers of the real game (DESIGN §7.8 "named samplers"; M1 plan TE-3): how an
//! episode seed becomes a `CombatSpec`.
//!
//! - [`Sampler::Uniform`]: M0's behaviour. The encounter is uniform over `StsConfig::encounters`
//!   (`splitmix64(seed ^ ENCOUNTER_SALT) % n`), with `StsConfig::hp`/`max_hp`.
//! - [`Sampler::Act1StarterWeak`] and [`Sampler::Act1StarterStrong`]: the Ironclad starter
//!   loadout (starter deck, Burning Blood, Act 1 floor 1, max HP 80) against an encounter drawn
//!   with Exordium's own weights: the raw `MonsterInfo` weights of `generateWeakEnemies`
//!   (`ACTS[0].monster_list_calls[0]`) or of `generateStrongEnemies`' first roll
//!   (`monster_list_calls[1]`), restricted to the implemented encounters
//!   (`monster_helper::is_implemented`) and renormalised. HP is the run's starting HP, or
//!   uniform in `[hp_min, start]` ([`starter_hp`]: 80 of 80 at A0-A5, 72 of 80 at A6-A13, 68 of
//!   75 from A14).
//!
//! The draws come from a stream of the env's own, `SplitMix(splitmix64(seed ^ SAMPLER_SALT))`,
//! never from a game stream: first the encounter (integer weights, raw × 2, so the draw is exact
//! and platform-independent), then the HP. Both samplers' specs are terminal combats (the
//! episode ends with the combat).
//!
//! **Ascension** (`StsConfig::ascension`): one level, or a level drawn per episode from a stream
//! of its own ([`ascension_for`], `ASCENSION_SALT`), so the encounter and HP draws keep their
//! place. The act-1 samplers then apply the run-start effects the game applies at that level on
//! Exordium's floor 1 (`StsGame`'s spec; J:dungeons/AbstractDungeon.java:2714-2725,
//! characters/AbstractPlayer.java:188-190): A6 the 90% start and A14 the max HP ([`starter_hp`]),
//! A10 Ascender's Bane, A11 one potion slot fewer. The Uniform sampler takes the level as given,
//! with none of these effects (its HP, max HP and deck are the config's).
//!
//! [`Sampler::File`]: one row of a scenario file (`StsConfig::scenarios`, [`super::scenario`])
//! per episode, played as written: its spec with the episode seed as the seed, nothing added
//! (no ascension effects, no relic dealing, the file's room). The row is [`scenario_row`]:
//! - [`ScenarioPick::Random`] (the default): `SplitMix(splitmix64(seed ^ SCENARIO_SALT))
//!   .below(n)`, a stream of its own like the samplers' above;
//! - [`ScenarioPick::Seed`]: `(seed & !(1 << 63)) % n`, so seeds `0..n` (or `i | 1 << 63`, the
//!   evaluation set's form) visit every row of an `n`-row file exactly once, in file order.

use crate::seed::{EVAL_BIT, SplitMix, splitmix64};
use sts_engine::generated::enums::PlayerClass;
use sts_engine::generated::ids::EncounterId;
use sts_engine::generated::lists::ACTS;
use sts_engine::helpers::monster_helper;

/// Salt of the samplers' stream (separate from every game stream and from Uniform's).
pub const SAMPLER_SALT: u64 = 0x7361_6d70_6c65_725f; // "sampler_"

/// Salt of the Uniform sampler's encounter pick (M0's; kept so Uniform episodes are unchanged).
pub const ENCOUNTER_SALT: u64 = 0x656e_636f_756e_7465; // "encounte"

/// Salt of the per-episode ascension draw (separate from every game stream and the samplers').
pub const ASCENSION_SALT: u64 = 0x6173_6365_6e73_696f; // "ascensio"

/// Salt of [`ScenarioPick::Random`]'s row draw (separate from every game stream and the other
/// samplers').
pub const SCENARIO_SALT: u64 = 0x7363_656e_6172_696f; // "scenario"

/// The max HP of the act-1 samplers' Ironclad (J:characters/Ironclad.java: `STARTING_HP` 80),
/// and the top of `hp_min`'s range for every class (the others start lower: 70, 75, 72).
pub const STARTER_MAX_HP: i32 = 80;

/// The Ironclad's `getAscensionMaxHPLoss()` (J:characters/Ironclad.java:165-167).
pub const IRONCLAD_ASCENSION_MAX_HP_LOSS: i32 = 5;

/// The HP and max HP the act-1 samplers' Ironclad starts a run with at `ascension`
/// ([`starter_hp_of`] of the Ironclad).
pub fn starter_hp(ascension: i32) -> (i32, i32) {
    starter_hp_of(PlayerClass::Ironclad, ascension)
}

/// The HP and max HP a run of `class` starts with at `ascension`: what `dungeonTransitionSetup`
/// leaves on Exordium's floor 1 after the full heal (J:dungeons/AbstractDungeon.java:2714-2722),
/// from the generated character table (`PlayerClass::def()`: `CharSelectInfo` HP, and
/// `getAscensionMaxHPLoss()`: the Ironclad 5, J:characters/Ironclad.java:165-167; the Silent,
/// the Defect and the Watcher 4, TheSilent.java:168-170, Defect.java:165-167,
/// Watcher.java:204-206). From A14 `decreaseMaxHealth(loss)` (the Ironclad 80 → 75; the HP
/// follows, J:core/AbstractCreature.java:228-240); from A6 `currentHealth =
/// MathUtils.round(maxHealth * 0.9F)` (`i2f`, `fmul`, javap-checked): the Ironclad 72 of 80, 68
/// of 75 from A14.
pub fn starter_hp_of(class: PlayerClass, ascension: i32) -> (i32, i32) {
    let def = class.def();
    let mut max_hp = def.max_hp;
    let mut hp = max_hp;
    if ascension >= 14 {
        max_hp = (max_hp - def.ascension_max_hp_loss).max(1);
        hp = hp.min(max_hp);
    }
    if ascension >= 6 {
        hp = sts_engine::num::jround(max_hp as f32 * 0.9f32);
    }
    (hp, max_hp)
}

/// The episode's ascension level: the one entry of `levels`, or one drawn uniformly from them
/// (a repeated level weighs more) on a stream of its own, so the sampler's draws keep their place.
pub fn ascension_for(levels: &[i32], seed: u64) -> i32 {
    if levels.len() == 1 {
        return levels[0];
    }
    let mut r = SplitMix(splitmix64(seed ^ ASCENSION_SALT));
    levels[r.below(levels.len() as u64) as usize]
}

/// How an episode seed becomes a combat (module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampler {
    Uniform,
    /// Exordium's weak pool (Cultist, Jaw Worm, 2 Louse, Small Slimes) at its weights.
    Act1StarterWeak {
        hp_min: i32,
    },
    /// Exordium's strong pool at the weights of its first roll.
    Act1StarterStrong {
        hp_min: i32,
    },
    /// A row of the config's scenario file (`StsConfig::scenarios`) per episode, as written.
    File {
        pick: ScenarioPick,
    },
}

/// How [`Sampler::File`] picks an episode's row (module docs, [`scenario_row`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScenarioPick {
    /// Uniform over the rows, on a stream of its own (training).
    #[default]
    Random,
    /// The seed (bit 63 cleared) modulo the row count (evaluation: seeds `0..n` visit each row
    /// once).
    Seed,
}

impl ScenarioPick {
    /// The config name (`sts.scenario_pick`).
    pub const fn name(self) -> &'static str {
        match self {
            ScenarioPick::Random => "random",
            ScenarioPick::Seed => "seed",
        }
    }

    pub fn parse(name: &str) -> Result<ScenarioPick, String> {
        match name {
            "random" => Ok(ScenarioPick::Random),
            "seed" => Ok(ScenarioPick::Seed),
            other => Err(format!(
                "unknown scenario_pick {other:?} (have: random, seed)"
            )),
        }
    }
}

/// The row of an `n`-row scenario file that `seed` plays (`n > 0`; module docs).
pub fn scenario_row(pick: ScenarioPick, seed: u64, n: usize) -> usize {
    assert!(n > 0, "a scenario table has rows");
    match pick {
        ScenarioPick::Random => SplitMix(splitmix64(seed ^ SCENARIO_SALT)).below(n as u64) as usize,
        ScenarioPick::Seed => ((seed & !EVAL_BIT) % n as u64) as usize,
    }
}

impl Sampler {
    /// The config name (`sts.sampler`).
    pub const fn name(self) -> &'static str {
        match self {
            Sampler::Uniform => "uniform",
            Sampler::Act1StarterWeak { .. } => "act1_starter_weak",
            Sampler::Act1StarterStrong { .. } => "act1_starter_strong",
            Sampler::File { .. } => "file",
        }
    }

    /// The `ep_stats.sampler_id` code (`schema::E_SAMPLER`).
    pub const fn code(self) -> i32 {
        match self {
            Sampler::Uniform => 1,
            Sampler::Act1StarterWeak { .. } => 2,
            Sampler::Act1StarterStrong { .. } => 3,
            Sampler::File { .. } => 4,
        }
    }

    /// Parses `sts.sampler` (with `sts.hp_min`, which only the act-1 samplers take; default
    /// 80: the run's starting HP, [`starter_hp`]). `"file"` picks its rows at random
    /// ([`ScenarioPick::Random`]; `sts.scenario_pick` sets the pick).
    pub fn parse(name: &str, hp_min: Option<i32>) -> Result<Sampler, String> {
        let hp_min_or_full = hp_min.unwrap_or(STARTER_MAX_HP);
        let s = match name {
            "uniform" => {
                if hp_min.is_some() {
                    return Err(
                        "hp_min applies to the act1_* samplers only (uniform takes hp)".to_string(),
                    );
                }
                Sampler::Uniform
            }
            "act1_starter_weak" => Sampler::Act1StarterWeak {
                hp_min: hp_min_or_full,
            },
            "act1_starter_strong" => Sampler::Act1StarterStrong {
                hp_min: hp_min_or_full,
            },
            "file" => {
                if hp_min.is_some() {
                    return Err(
                        "hp_min applies to the act1_* samplers only (the file sampler \
                                plays each scenario's HP as written)"
                            .to_string(),
                    );
                }
                Sampler::File {
                    pick: ScenarioPick::Random,
                }
            }
            other => {
                return Err(format!(
                    "unknown sampler {other:?} (have: uniform, act1_starter_weak, \
                     act1_starter_strong, file)"
                ));
            }
        };
        Ok(s)
    }

    /// The act-1 monster-list call this sampler draws from, if any.
    fn list_call(self) -> Option<usize> {
        match self {
            Sampler::Uniform | Sampler::File { .. } => None,
            Sampler::Act1StarterWeak { .. } => Some(0),
            Sampler::Act1StarterStrong { .. } => Some(1),
        }
    }

    fn hp_min(self) -> Option<i32> {
        match self {
            Sampler::Uniform | Sampler::File { .. } => None,
            Sampler::Act1StarterWeak { hp_min } | Sampler::Act1StarterStrong { hp_min } => {
                Some(hp_min)
            }
        }
    }
}

/// The implemented encounters of an act-1 sampler with their integer weights (raw × 2), in the
/// generator's insertion order. Empty for Uniform.
pub fn weighted_pool(s: Sampler) -> Vec<(EncounterId, u32)> {
    let Some(call) = s.list_call() else {
        return Vec::new();
    };
    ACTS[0].monster_list_calls[call]
        .raw
        .iter()
        .filter(|w| monster_helper::is_implemented(w.encounter))
        .map(|w| {
            let x = w.weight * 2.0;
            assert!(
                (1.0..1e6).contains(&x) && x == (x as u32) as f32,
                "{:?}: weight {} × 2 is not a positive integer",
                w.encounter,
                w.weight
            );
            (w.encounter, x as u32)
        })
        .collect()
}

/// One sampler's precomputed state (built once per env; drawing allocates nothing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SamplerState {
    pub sampler: Sampler,
    /// The class whose starting HP the act-1 samplers draw ([`starter_hp_of`]).
    pub class: PlayerClass,
    pool: Vec<(EncounterId, u32)>,
    total: u64,
}

/// What a sampler drew for one episode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub encounter: EncounterId,
    pub hp: i32,
    pub max_hp: i32,
}

impl SamplerState {
    /// Fails if an act-1 sampler has no implemented encounter or `hp_min` is out of range. The
    /// Ironclad's ([`SamplerState::for_class`]).
    pub fn new(sampler: Sampler) -> Result<SamplerState, String> {
        Self::for_class(sampler, PlayerClass::Ironclad)
    }

    /// [`SamplerState::new`] for a run of `class`: the act-1 samplers' HP is its starting HP at
    /// the level ([`starter_hp_of`]); the encounter draw does not depend on the class.
    pub fn for_class(sampler: Sampler, class: PlayerClass) -> Result<SamplerState, String> {
        let pool = weighted_pool(sampler);
        if let Some(hp_min) = sampler.hp_min() {
            if !(1..=STARTER_MAX_HP).contains(&hp_min) {
                return Err(format!(
                    "hp_min must be in 1..={STARTER_MAX_HP} (got {hp_min})"
                ));
            }
            if pool.is_empty() {
                return Err(format!(
                    "sampler {}: none of its encounters is implemented yet",
                    sampler.name()
                ));
            }
        }
        let total = pool.iter().map(|&(_, w)| w as u64).sum();
        Ok(SamplerState {
            sampler,
            class,
            pool,
            total,
        })
    }

    /// The pool with integer weights (empty for Uniform).
    pub fn pool(&self) -> &[(EncounterId, u32)] {
        &self.pool
    }

    /// The act-1 samplers' draw for `seed` at `ascension` (module docs): the HP is uniform in
    /// `[min(hp_min, start), start]`, `start` the run's starting HP at that level
    /// ([`starter_hp`]; at A0-A5 exactly the draw before ascension existed). `None` for Uniform.
    pub fn draw(&self, seed: u64, ascension: i32) -> Option<Draw> {
        let hp_min = self.sampler.hp_min()?;
        let mut r = SplitMix(splitmix64(seed ^ SAMPLER_SALT));
        let mut k = r.below(self.total);
        let mut encounter = self.pool[self.pool.len() - 1].0;
        for &(e, w) in &self.pool {
            if k < w as u64 {
                encounter = e;
                break;
            }
            k -= w as u64;
        }
        let (start, max_hp) = starter_hp_of(self.class, ascension);
        let lo = hp_min.min(start);
        let hp = lo + r.below((start - lo + 1) as u64) as i32;
        Some(Draw {
            encounter,
            hp,
            max_hp,
        })
    }
}

/// The Uniform sampler's encounter for `seed` (M0's pick).
pub fn uniform_encounter(encounters: &[EncounterId], seed: u64) -> EncounterId {
    let n = encounters.len() as u64;
    encounters[(splitmix64(seed ^ ENCOUNTER_SALT) % n) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pools_are_exordiums_raw_weights() {
        // The weak pool's raw weights are all 2.0 (J:dungeons/Exordium.java:113-121).
        let calls = ACTS[0].monster_list_calls;
        assert!(!calls[0].first_strong && calls[0].count == 3);
        assert!(calls[1].first_strong);
        let weak: Vec<EncounterId> = calls[0].raw.iter().map(|w| w.encounter).collect();
        assert_eq!(weak, sts_engine::presets::ACT1_WEAK);
        let p = weighted_pool(Sampler::Act1StarterWeak { hp_min: 80 });
        assert!(p.iter().all(|&(_, w)| w == 4));
        assert!(p.iter().all(|&(e, _)| monster_helper::is_implemented(e)));
        assert!(weighted_pool(Sampler::Uniform).is_empty());
        // Strong: the implemented subset of the first strong roll, in insertion order.
        let s = weighted_pool(Sampler::Act1StarterStrong { hp_min: 80 });
        let want: Vec<(EncounterId, u32)> = calls[1]
            .raw
            .iter()
            .filter(|w| monster_helper::is_implemented(w.encounter))
            .map(|w| (w.encounter, (w.weight * 2.0) as u32))
            .collect();
        assert_eq!(s, want);
    }

    #[test]
    fn draws_follow_the_weights_and_the_hp_range() {
        let st = SamplerState::new(Sampler::Act1StarterWeak { hp_min: 40 }).unwrap();
        let n = 40_000u64;
        let mut counts = vec![0u64; st.pool().len()];
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for seed in 0..n {
            let d = st.draw(seed, 0).unwrap();
            let k = st
                .pool()
                .iter()
                .position(|&(e, _)| e == d.encounter)
                .unwrap();
            counts[k] += 1;
            lo = lo.min(d.hp);
            hi = hi.max(d.hp);
            assert_eq!(d.max_hp, 80);
        }
        assert_eq!((lo, hi), (40, 80));
        let total: u64 = st.pool().iter().map(|&(_, w)| w as u64).sum();
        for (k, &(e, w)) in st.pool().iter().enumerate() {
            let want = n as f64 * w as f64 / total as f64;
            let dev = (counts[k] as f64 - want).abs() / want;
            assert!(dev < 0.05, "{e:?}: {} vs {want}", counts[k]);
        }
        // Full HP by default; the same seed always draws the same.
        let full = SamplerState::new(Sampler::Act1StarterWeak { hp_min: 80 }).unwrap();
        assert!((0..100).all(|s| full.draw(s, 0).unwrap().hp == 80));
        assert_eq!(st.draw(123, 0), st.draw(123, 0));
        assert_eq!(
            SamplerState::new(Sampler::Uniform).unwrap().draw(1, 0),
            None
        );
    }

    #[test]
    fn draws_are_pinned_per_seed() {
        // The seed -> (encounter, HP) mapping, over a fixed pool (the whole weak pool at raw x 2,
        // so the pin does not move when TL/TB implement more of it). The eval seed sets
        // (sts_train/eval.py) stay comparable across versions only while the stream
        // (SAMPLER_SALT), the draw order (encounter, then HP) and the weight walk hold; which
        // encounter a seed gets still moves when the implemented pool grows. Re-pin only on
        // purpose.
        let pool: Vec<(EncounterId, u32)> = sts_engine::presets::ACT1_WEAK
            .iter()
            .map(|&e| (e, 4))
            .collect();
        let st = SamplerState {
            sampler: Sampler::Act1StarterWeak { hp_min: 40 },
            class: PlayerClass::Ironclad,
            total: 16,
            pool,
        };
        let seeds = [0u64, 1, 2, 3, 4, 5, 0x7661_6c5f_7365_6564, u64::MAX];
        let got: Vec<(EncounterId, i32)> = seeds
            .iter()
            .map(|&s| {
                let d = st.draw(s, 0).unwrap();
                (d.encounter, d.hp)
            })
            .collect();
        use EncounterId::*;
        assert_eq!(
            got,
            vec![
                (Louse2, 69),
                (SmallSlimes, 67),
                (JawWorm, 48),
                (Louse2, 60),
                (SmallSlimes, 43),
                (SmallSlimes, 68),
                (Cultist, 42),
                (SmallSlimes, 52),
            ]
        );
    }

    #[test]
    fn the_starting_hp_follows_the_ascension_level() {
        // J:dungeons/AbstractDungeon.java:2714-2722: A6 starts at round(0.9 x max HP), A14 takes
        // 5 max HP (Ironclad.getAscensionMaxHPLoss) first.
        for (a, want) in [
            (0, (80, 80)),
            (5, (80, 80)),
            (6, (72, 80)),
            (13, (72, 80)),
            (14, (68, 75)),
            (20, (68, 75)),
        ] {
            assert_eq!(starter_hp(a), want, "A{a}");
        }
        // Full HP is the run's starting HP; an hp_min below it draws down to hp_min.
        let full = SamplerState::new(Sampler::Act1StarterWeak { hp_min: 80 }).unwrap();
        for s in 0..100 {
            let d = full.draw(s, 20).unwrap();
            assert_eq!((d.hp, d.max_hp), (68, 75));
            assert_eq!(full.draw(s, 6).unwrap().hp, 72);
        }
        let st = SamplerState::new(Sampler::Act1StarterWeak { hp_min: 40 }).unwrap();
        let (mut lo, mut hi) = (i32::MAX, i32::MIN);
        for s in 0..4000 {
            let d = st.draw(s, 14).unwrap();
            assert_eq!(d.max_hp, 75);
            lo = lo.min(d.hp);
            hi = hi.max(d.hp);
            // The encounter does not depend on the level.
            assert_eq!(d.encounter, st.draw(s, 0).unwrap().encounter);
        }
        assert_eq!((lo, hi), (40, 68));
    }

    #[test]
    fn ascension_levels_are_drawn_uniformly_on_their_own_stream() {
        assert!((0..50).all(|s| ascension_for(&[20], s) == 20));
        let levels = [0, 10, 20, 20];
        let mut n = [0u32; 21];
        for s in 0..4000 {
            n[ascension_for(&levels, s) as usize] += 1;
        }
        assert!(
            (850..1150).contains(&n[0]) && (850..1150).contains(&n[10]),
            "{n:?}"
        );
        assert!((1800..2200).contains(&n[20]), "{n:?}");
        assert_eq!(n.iter().sum::<u32>(), 4000);
    }

    #[test]
    fn parse_and_validate() {
        assert_eq!(Sampler::parse("uniform", None), Ok(Sampler::Uniform));
        assert_eq!(
            Sampler::parse("act1_starter_weak", None),
            Ok(Sampler::Act1StarterWeak { hp_min: 80 })
        );
        assert_eq!(
            Sampler::parse("act1_starter_strong", Some(30)),
            Ok(Sampler::Act1StarterStrong { hp_min: 30 })
        );
        assert!(Sampler::parse("uniform", Some(30)).is_err());
        assert!(Sampler::parse("act2", None).is_err());
        assert_eq!(
            Sampler::parse("file", None),
            Ok(Sampler::File {
                pick: ScenarioPick::Random
            })
        );
        assert!(Sampler::parse("file", Some(30)).is_err());
        assert!(SamplerState::new(Sampler::Act1StarterWeak { hp_min: 0 }).is_err());
        assert!(SamplerState::new(Sampler::Act1StarterWeak { hp_min: 81 }).is_err());
        for s in [
            Sampler::Uniform,
            Sampler::Act1StarterWeak { hp_min: 1 },
            Sampler::Act1StarterStrong { hp_min: 1 },
            Sampler::File {
                pick: ScenarioPick::Seed,
            },
        ] {
            let name = crate::schema::E_SAMPLER.values[s.code() as usize];
            assert_eq!(name.to_ascii_lowercase(), s.name());
        }
        assert_eq!(crate::schema::E_SAMPLER.values.len(), 5);
        for p in [ScenarioPick::Random, ScenarioPick::Seed] {
            assert_eq!(ScenarioPick::parse(p.name()), Ok(p));
        }
        assert!(ScenarioPick::parse("first").is_err());
        let file = SamplerState::new(Sampler::File {
            pick: ScenarioPick::Random,
        })
        .unwrap();
        assert!(file.pool().is_empty() && file.draw(1, 0).is_none());
    }

    #[test]
    fn scenario_rows_follow_the_pick() {
        // Seed: training seeds 0..n and evaluation seeds i | 1 << 63 visit every row once, in
        // order.
        let n = 37;
        for s in 0..3 * n as u64 {
            assert_eq!(scenario_row(ScenarioPick::Seed, s, n), s as usize % n);
            assert_eq!(
                scenario_row(ScenarioPick::Seed, s | EVAL_BIT, n),
                s as usize % n
            );
        }
        // Random: its own stream (SCENARIO_SALT), uniform over the rows, pinned per seed.
        let mut hits = vec![0u32; n];
        for s in 0..37_000u64 {
            hits[scenario_row(ScenarioPick::Random, s, n)] += 1;
        }
        assert!(hits.iter().all(|&h| (850..1150).contains(&h)), "{hits:?}");
        let want: Vec<usize> = [0u64, 1, 2, u64::MAX]
            .iter()
            .map(|&s| SplitMix(splitmix64(s ^ SCENARIO_SALT)).below(1000) as usize)
            .collect();
        let got: Vec<usize> = [0u64, 1, 2, u64::MAX]
            .iter()
            .map(|&s| scenario_row(ScenarioPick::Random, s, 1000))
            .collect();
        assert_eq!(got, want);
        assert_eq!(scenario_row(ScenarioPick::Random, 5, 1), 0);
        assert_eq!(SCENARIO_SALT.to_be_bytes(), *b"scenario");
    }
}
