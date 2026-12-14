//! Java: (none) — **not Java state**: what a monster's move does, in typed effect keys (the
//! INTENT tokens' typed numbers,
//! docs/research/2026-12-11-runic-dome-intent-tokens-handoff.md; the keys the user approved on
//! 2026-12-11). Read by the env's observation, never by game logic: nothing here changes a game.
//!
//! [`move_effects`] answers, for a monster and any move byte of its class's vocabulary
//! (`generated::monsters::MOVES`), what that move would do **if the monster executed it now**,
//! read from the class's own amounts (its AI fields, set at construction by ascension) and, where
//! an amount depends on the fight, from the state as it stands (each such place says so). It reads
//! only what a player can know: no RNG state, no draw-pile order, no rolled amount the player has
//! not seen (damage is not in this table: the script's own `EnemyMoveInfo` carries it).
//!
//! The keys ([`MoveEffects::NUMBER_KEYS`], [`MoveEffects::FLAG_KEYS`]; 0 when the move has none):
//! - `block`: block the monster itself gains by this move.
//! - `block_allies`: block the move gives another monster, the amount one receiver gets (a random
//!   ally, a named ally, or every other monster); 0 when no such ally would receive it now. A move
//!   that blocks every monster, itself included, carries the amount in both.
//! - `str`: the change of the monster's own Strength by this move: Strength it applies to itself,
//!   plus the negative Strength the move cancels (the Heart's buff computes that into its amount;
//!   Champ's Anger and the Time Eater's Haste remove it with their debuff cleanse). Not Ritual,
//!   Anger/Enrage or another power; not Strength given to allies.
//! - `weak`, `vuln`, `frail`: stacks applied to the player, as the move applies them.
//! - `summon`: monsters the move adds to the fight (a split's two children included) or revives
//!   (its own revival included: the Awakened One's Rebirth, a Darkling's Reincarnate).
//! - `slimed`, `burn`, `wound`, `dazed`, `void` (the fields `*_cards`): status cards the move adds
//!   to the player's piles, by kind (Burn+ counts as Burn). Painful Stabs' Wounds (one per hit
//!   that deals unblocked damage) are an upper bound: one per hit.
//! - Flags: `split` (a slime's split); `dies` (the monster dies after this move by its own doing,
//!   so no damage need be spent on it: the splits, Dagger's Explode, the Exploder's third turn,
//!   the Transient's last attack; **not an escape**, which the intent icon carries and for which
//!   the flag would say the opposite of what matters: a thief killed before it leaves returns the
//!   gold); `noop` (the move does nothing to anyone this turn: no damage, block, buff, debuff or
//!   card); `to_draw` (at least one of its status cards goes into the draw pile).
//!
//! The leaf-reference lint (`cargo xtask impact`; docs/PORTING.md) keeps core code from naming a
//! class module, so this table reaches a class's fields through its [`MonsterAi`] variant (an
//! exhaustive match: a new class does not build without its arm) and takes the move bytes from the
//! vocabulary by name at compile time ([`vocab`]); the status fields carry a `_cards` suffix
//! because the status cards' module names are leaf names too.
//!
//! No allocation, no mutation, no RNG draw. Every (class, byte) of the vocabulary has an explicit
//! arm, the unreachable ones included; a byte outside its class's vocabulary is all-zero (and a
//! `debug_assert`).

use crate::creature::{Creature, get_power};
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::{MonsterId, PowerId};
use crate::generated::monsters::MOVES;
use crate::monsters::{MonRef, MonsterAi};

/// The typed effects of one monster move (the module docs define each key).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MoveEffects {
    pub block: i32,
    pub block_allies: i32,
    pub str: i32,
    pub weak: i32,
    pub vuln: i32,
    pub frail: i32,
    pub summon: i32,
    /// Key `slimed`.
    pub slimed_cards: i32,
    /// Key `burn` (Burn+ included).
    pub burn_cards: i32,
    /// Key `wound`.
    pub wound_cards: i32,
    /// Key `dazed`.
    pub dazed_cards: i32,
    /// Key `void`.
    pub void_cards: i32,
    /// [`MoveEffects::SPLIT`] | [`MoveEffects::DIES`] | [`MoveEffects::NOOP`] |
    /// [`MoveEffects::TO_DRAW`].
    pub flags: u8,
}

impl MoveEffects {
    /// No effect under any key (a move whose effects rest on its identity alone).
    pub const NONE: MoveEffects = MoveEffects {
        block: 0,
        block_allies: 0,
        str: 0,
        weak: 0,
        vuln: 0,
        frail: 0,
        summon: 0,
        slimed_cards: 0,
        burn_cards: 0,
        wound_cards: 0,
        dazed_cards: 0,
        void_cards: 0,
        flags: 0,
    };
    pub const SPLIT: u8 = 1;
    pub const DIES: u8 = 2;
    pub const NOOP: u8 = 4;
    pub const TO_DRAW: u8 = 8;

    /// The number keys, in [`MoveEffects::numbers`]'s order.
    pub const NUMBER_KEYS: [&'static str; 12] = [
        "block",
        "block_allies",
        "str",
        "weak",
        "vuln",
        "frail",
        "summon",
        "slimed",
        "burn",
        "wound",
        "dazed",
        "void",
    ];
    /// The flag keys, in [`MoveEffects::flag_bits`]'s order.
    pub const FLAG_KEYS: [&'static str; 4] = ["split", "dies", "noop", "to_draw"];

    /// The numbers, in [`MoveEffects::NUMBER_KEYS`]' order.
    pub fn numbers(&self) -> [i32; 12] {
        [
            self.block,
            self.block_allies,
            self.str,
            self.weak,
            self.vuln,
            self.frail,
            self.summon,
            self.slimed_cards,
            self.burn_cards,
            self.wound_cards,
            self.dazed_cards,
            self.void_cards,
        ]
    }

    /// The flags, in [`MoveEffects::FLAG_KEYS`]' order.
    pub fn flag_bits(&self) -> [bool; 4] {
        [self.split(), self.dies(), self.noop(), self.to_draw()]
    }

    pub fn split(&self) -> bool {
        self.flags & Self::SPLIT != 0
    }

    pub fn dies(&self) -> bool {
        self.flags & Self::DIES != 0
    }

    pub fn noop(&self) -> bool {
        self.flags & Self::NOOP != 0
    }

    pub fn to_draw(&self) -> bool {
        self.flags & Self::TO_DRAW != 0
    }

    /// Whether every number and flag is 0.
    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }
}

const Z: MoveEffects = MoveEffects::NONE;
const NOOP: MoveEffects = MoveEffects {
    flags: MoveEffects::NOOP,
    ..Z
};
/// A move after which the monster is dead by its own doing (an explosion, a fade).
const GONE: MoveEffects = MoveEffects {
    flags: MoveEffects::DIES,
    ..Z
};
/// A slime's split: two children spawned with its HP, then it dies by `SuicideAction`
/// (`acid_slime_l::split`: two `SpawnMonsterAction`s, J:monsters/exordium/AcidSlime_L.java:113-125,
/// SpikeSlime_L.java:99-111, SlimeBoss.java:123-131).
const SPLITS: MoveEffects = MoveEffects {
    summon: 2,
    flags: MoveEffects::SPLIT | MoveEffects::DIES,
    ..Z
};

/// What monster `m` would do by executing move `mv` now (the module docs). A byte outside the
/// vocabulary of `m`'s class is all-zero (and fails a `debug_assert`).
pub fn move_effects(g: &Game, m: MonRef, mv: i8) -> MoveEffects {
    match try_move_effects(g, m, mv) {
        Some(e) => e,
        None => {
            debug_assert!(
                false,
                "move {mv} is not in {:?}'s move vocabulary",
                g.mons.get(m).id
            );
            Z
        }
    }
}

/// `const NAME: i8` for each named move of class `$id`, its byte in the vocabulary.
macro_rules! moves {
    ($id:ident: $($name:ident),+ $(,)?) => {
        $( const $name: i8 = vocab(MonsterId::$id, stringify!($name)); )+
    };
}

/// [`move_effects`], or `None` for a byte outside the vocabulary of `m`'s class (each class's
/// arms are its `generated::monsters::MOVES` entries, every one explicit). Java paths below are
/// `J:monsters/<act>/<Class>.java` unless they say otherwise.
pub fn try_move_effects(g: &Game, m: MonRef, mv: i8) -> Option<MoveEffects> {
    let mo = g.mons.get(m);
    let a = g.ascension_level;
    Some(match &mo.ai {
        // -----------------------------------------------------------------------------------
        // Act 1 (exordium).
        MonsterAi::AcidSlimeL(_) => {
            moves!(AcidSlimeL: SLIME_TACKLE, NORMAL_TACKLE, SPLIT, WEAK_LICK);
            match mv {
                // J:AcidSlime_L.java:101: two Slimed into the discard pile.
                SLIME_TACKLE => MoveEffects {
                    slimed_cards: 2,
                    ..Z
                },
                NORMAL_TACKLE => Z,
                SPLIT => SPLITS,
                // :130
                WEAK_LICK => MoveEffects { weak: 2, ..Z },
                _ => return None,
            }
        }
        MonsterAi::AcidSlimeM(_) => {
            moves!(AcidSlimeM: WOUND_TACKLE, NORMAL_TACKLE, WEAK_LICK);
            match mv {
                // J:AcidSlime_M.java:81: one Slimed into the discard pile (the name says Wound).
                WOUND_TACKLE => MoveEffects {
                    slimed_cards: 1,
                    ..Z
                },
                NORMAL_TACKLE => Z,
                // :94
                WEAK_LICK => MoveEffects { weak: 1, ..Z },
                _ => return None,
            }
        }
        MonsterAi::AcidSlimeS(_) => {
            moves!(AcidSlimeS: TACKLE, DEBUFF);
            match mv {
                TACKLE => Z,
                // J:AcidSlime_S.java:69
                DEBUFF => MoveEffects { weak: 1, ..Z },
                _ => return None,
            }
        }
        // Unreachable: ApologySlime is a Java-only stub (not ported), built only for an unknown
        // encounter key. Its arms follow the Java.
        MonsterAi::ApologySlime(_) => {
            moves!(ApologySlime: TACKLE, DEBUFF);
            match mv {
                TACKLE => Z,
                // J:ApologySlime.java:56
                DEBUFF => MoveEffects { weak: 1, ..Z },
                _ => return None,
            }
        }
        MonsterAi::Cultist(_) => {
            moves!(Cultist: DARK_STRIKE, INCANTATION);
            match mv {
                DARK_STRIKE => Z,
                // Ritual on itself: not a key.
                INCANTATION => Z,
                _ => return None,
            }
        }
        MonsterAi::FungiBeast(f) => {
            moves!(FungiBeast: BITE, GROW);
            match mv {
                BITE => Z,
                // J:FungiBeast.java:81-85: `strAmt + 1` from A17, else `strAmt`.
                GROW => MoveEffects {
                    str: if a >= 17 { f.str_amt + 1 } else { f.str_amt },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::FuzzyLouseDefensive(_) => {
            moves!(FuzzyLouseDefensive: BITE, WEAKEN);
            match mv {
                BITE => Z,
                // J:LouseDefensive.java:102
                WEAKEN => MoveEffects { weak: 2, ..Z },
                _ => return None,
            }
        }
        MonsterAi::FuzzyLouseNormal(_) => {
            moves!(FuzzyLouseNormal: BITE, STRENGTHEN);
            match mv {
                BITE => Z,
                // J:LouseNormal.java:93-96: 4 from A17, else 3.
                STRENGTHEN => MoveEffects {
                    str: if a >= 17 { 4 } else { 3 },
                    ..Z
                },
                _ => return None,
            }
        }
        // The five gremlins' ESCAPE (`AbstractMonster.ESCAPE`, 99) is unreachable: `escapeNext()`
        // has no caller, and `deathReact` (which sets it) is called only by BanditBear.die. Its
        // `takeTurn` would escape: no key (an escape is not `dies`; the intent icon carries it).
        MonsterAi::GremlinFat(_) => {
            moves!(GremlinFat: BLUNT, ESCAPE);
            match mv {
                // J:GremlinFat.java:65-69: Weak 1, and Frail 1 from A17.
                BLUNT => MoveEffects {
                    weak: 1,
                    frail: if a >= 17 { 1 } else { 0 },
                    ..Z
                },
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::GremlinNob(f) => {
            moves!(GremlinNob: BULL_RUSH, SKULL_BASH, BELLOW);
            match mv {
                BULL_RUSH => Z,
                // J:GremlinNob.java:89-92: Vulnerable 2 while `canVuln` (always true in the game).
                SKULL_BASH => MoveEffects {
                    vuln: if f.can_vuln { 2 } else { 0 },
                    ..Z
                },
                // Anger on itself: not a key.
                BELLOW => Z,
                _ => return None,
            }
        }
        MonsterAi::GremlinThief(_) => {
            moves!(GremlinThief: PUNCTURE, ESCAPE);
            match mv {
                PUNCTURE => Z,
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::GremlinTsundere(f) => {
            moves!(GremlinTsundere: PROTECT, BASH, ESCAPE);
            match mv {
                // J:GremlinTsundere.java:69: `GainBlockRandomMonsterAction(this, blockAmt)`,
                // against the monsters present now.
                PROTECT => random_ally_block(g, m, f.block_amt),
                BASH => Z,
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::GremlinWarrior(_) => {
            moves!(GremlinWarrior: SCRATCH, ESCAPE);
            match mv {
                SCRATCH => Z,
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::GremlinWizard(_) => {
            moves!(GremlinWizard: DOPE_MAGIC, CHARGE, ESCAPE);
            match mv {
                DOPE_MAGIC => Z,
                // A charge-up: `currentCharge++` only.
                CHARGE => NOOP,
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::Hexaghost(f) => {
            moves!(Hexaghost: DIVIDER, TACKLE, INFLAME, SEAR, ACTIVATE, INFERNO);
            match mv {
                DIVIDER | TACKLE => Z,
                INFLAME => MoveEffects {
                    block: f.strengthen_block_amt,
                    str: f.str_amount,
                    ..Z
                },
                // `searBurnCount` Burns (Burn+ once an INFERNO has executed) into the discard
                // pile.
                SEAR => MoveEffects {
                    burn_cards: f.sear_burn_count,
                    ..Z
                },
                // Sets DIVIDER's damage and lights the orbs: nothing to anyone.
                ACTIVATE => NOOP,
                // BurnIncreaseAction's three Burn+ into the discard pile
                // (J:actions/unique/BurnIncreaseAction.java:36-44); it also upgrades the Burns in
                // the draw and discard piles (not a key).
                INFERNO => MoveEffects { burn_cards: 3, ..Z },
                _ => return None,
            }
        }
        MonsterAi::JawWorm(f) => {
            moves!(JawWorm: CHOMP, BELLOW, THRASH);
            match mv {
                CHOMP => Z,
                BELLOW => MoveEffects {
                    block: f.bellow_block,
                    str: f.bellow_str,
                    ..Z
                },
                THRASH => MoveEffects {
                    block: f.thrash_block,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Lagavulin(f) => {
            moves!(Lagavulin: DEBUFF, STRONG_ATK, OPEN, IDLE, OPEN_NATURAL);
            match mv {
                // Strength and Dexterity taken from the player: not keys.
                DEBUFF | STRONG_ATK => Z,
                // Stunned after an HP loss woke it: nothing.
                OPEN => NOOP,
                // Asleep. The third IDLE (`idleCount` 2 before it, the count of IDLE turns
                // executed) wakes it and removes its Metallicize (J:Lagavulin.java:140-146,
                // `changeState("OPEN")` :180-184): not a no-op then.
                IDLE => {
                    if f.idle_count < 2 {
                        NOOP
                    } else {
                        Z
                    }
                }
                // Unreachable (no site sets it): it would wake it (Metallicize removed).
                OPEN_NATURAL => Z,
                _ => return None,
            }
        }
        MonsterAi::Looter(f) => {
            moves!(Looter: MUG, SMOKE_BOMB, ESCAPE, LUNGE);
            match mv {
                // Gold stolen: not a key.
                MUG | LUNGE => Z,
                SMOKE_BOMB => MoveEffects {
                    block: f.escape_def,
                    ..Z
                },
                // It leaves with the gold: not `dies` (killed before it leaves, it returns the
                // gold); the intent icon carries the escape.
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::Sentry(f) => {
            moves!(Sentry: BOLT, BEAM);
            match mv {
                // `dazedAmt` Dazed into the discard pile.
                BOLT => MoveEffects {
                    dazed_cards: f.dazed_amt,
                    ..Z
                },
                BEAM => Z,
                _ => return None,
            }
        }
        MonsterAi::SlaverBlue(f) => {
            moves!(SlaverBlue: STAB, RAKE);
            match mv {
                STAB => Z,
                // J:SlaverBlue.java:74-82: `weakAmt + 1` from A17.
                RAKE => MoveEffects {
                    weak: if a >= 17 { f.weak_amt + 1 } else { f.weak_amt },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SlaverRed(f) => {
            moves!(SlaverRed: STAB, ENTANGLE, SCRAPE);
            match mv {
                STAB => Z,
                // Entangled: not a key.
                ENTANGLE => Z,
                // J:SlaverRed.java:103-112: `VULN_AMT + 1` from A17.
                SCRAPE => MoveEffects {
                    vuln: if a >= 17 { f.vuln_amt + 1 } else { f.vuln_amt },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SlimeBoss(_) => {
            moves!(SlimeBoss: SLAM, PREP_SLAM, SPLIT, STICKY);
            match mv {
                SLAM => Z,
                // The charge-up before SLAM.
                PREP_SLAM => NOOP,
                SPLIT => SPLITS,
                // J:SlimeBoss.java:137-141: 5 Slimed from A19, else 3, into the discard pile.
                STICKY => MoveEffects {
                    slimed_cards: if a >= 19 { 5 } else { 3 },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SpikeSlimeL(_) => {
            moves!(SpikeSlimeL: FLAME_TACKLE, SPLIT, FRAIL_LICK);
            match mv {
                // J:SpikeSlime_L.java:92
                FLAME_TACKLE => MoveEffects {
                    slimed_cards: 2,
                    ..Z
                },
                SPLIT => SPLITS,
                // :116-122: 3 from A17, else 2.
                FRAIL_LICK => MoveEffects {
                    frail: if a >= 17 { 3 } else { 2 },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SpikeSlimeM(_) => {
            moves!(SpikeSlimeM: FLAME_TACKLE, FRAIL_LICK);
            match mv {
                // J:SpikeSlime_M.java:73
                FLAME_TACKLE => MoveEffects {
                    slimed_cards: 1,
                    ..Z
                },
                // :77
                FRAIL_LICK => MoveEffects { frail: 1, ..Z },
                _ => return None,
            }
        }
        MonsterAi::SpikeSlimeS(_) => {
            moves!(SpikeSlimeS: TACKLE);
            match mv {
                TACKLE => Z,
                _ => return None,
            }
        }
        MonsterAi::TheGuardian(f) => {
            moves!(
                TheGuardian: CLOSE_UP,
                FIERCE_BASH,
                ROLL_ATTACK,
                TWIN_SLAM,
                WHIRLWIND,
                CHARGE_UP,
                VENT_STEAM,
            );
            match mv {
                // Sharp Hide on itself (the Defensive Mode block comes with the mode switch, not
                // this move): not a key.
                CLOSE_UP => Z,
                // TWIN_SLAM's Offensive Mode removes all its block: a loss, not a key.
                FIERCE_BASH | ROLL_ATTACK | TWIN_SLAM | WHIRLWIND => Z,
                CHARGE_UP => MoveEffects {
                    block: f.block_amount,
                    ..Z
                },
                VENT_STEAM => MoveEffects {
                    weak: f.vent_debuff,
                    vuln: f.vent_debuff,
                    ..Z
                },
                _ => return None,
            }
        }

        // -----------------------------------------------------------------------------------
        // Act 2 (city).
        MonsterAi::BanditBear(_) => {
            moves!(BanditBear: MAUL, BEAR_HUG, LUNGE);
            match mv {
                MAUL => Z,
                // Dexterity taken from the player: not a key.
                BEAR_HUG => Z,
                // J:BanditBear.java:97: `GainBlockAction(this, this, 9)`.
                LUNGE => MoveEffects { block: 9, ..Z },
                _ => return None,
            }
        }
        MonsterAi::BanditChild(_) => {
            moves!(BanditChild: POINTY_SPECIAL);
            match mv {
                POINTY_SPECIAL => Z,
                _ => return None,
            }
        }
        MonsterAi::BanditLeader(f) => {
            moves!(BanditLeader: CROSS_SLASH, MOCK, AGONIZING_SLASH);
            match mv {
                CROSS_SLASH => Z,
                // A Talk only.
                MOCK => NOOP,
                AGONIZING_SLASH => MoveEffects {
                    weak: f.weak_amount,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::BookOfStabbing(f) => {
            moves!(BookOfStabbing: STAB, BIG_STAB);
            let hits = match mv {
                // `stabCount` hits, as the roll that sets a STAB leaves it: `getMove` raises it
                // when it sets a STAB, and from A18 when it sets a BIG_STAB too
                // (J:BookOfStabbing.java:119-139). So it already counts this turn's roll from
                // A18 or when the move set now is a STAB; below A18 with a BIG_STAB set, a STAB
                // would have raised it once more. The result does not depend on which move is
                // set (hidden under Runic Dome): one plus the raising rolls of the earlier turns
                // (executed, so public), plus one.
                // The move set now is the roll's own `move` (`setMove`'s record), not the
                // `nextMove` `createIntent` copied from it.
                STAB => {
                    if a >= 18 || mo.move_.is_some_and(|i| i.next_move == STAB) {
                        f.stab_count
                    } else {
                        f.stab_count + 1
                    }
                }
                BIG_STAB => 1,
                _ => return None,
            };
            painful_stabs(g, m, hits)
        }
        MonsterAi::BronzeAutomaton(f) => {
            moves!(BronzeAutomaton: FLAIL, HYPER_BEAM, STUNNED, SPAWN_ORBS, BOOST);
            match mv {
                FLAIL | HYPER_BEAM => Z,
                STUNNED => NOOP,
                // J:BronzeAutomaton.java:117-128: two Bronze Orbs.
                SPAWN_ORBS => MoveEffects { summon: 2, ..Z },
                BOOST => MoveEffects {
                    block: f.block_amt,
                    str: f.str_amt,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::BronzeOrb(_) => {
            moves!(BronzeOrb: BEAM, SUPPORT_BEAM, STASIS);
            match mv {
                BEAM => Z,
                // J:BronzeOrb.java:72: 12 block to `getMonster("BronzeAutomaton")`; none while it
                // is dying or dead (GainBlockAction skips it).
                SUPPORT_BEAM => {
                    let alive = g
                        .mons
                        .list
                        .iter()
                        .find(|o| o.id == MonsterId::BronzeAutomaton)
                        .is_some_and(|o| !o.c.is_dying && !o.c.is_dead);
                    MoveEffects {
                        block_allies: if alive { 12 } else { 0 },
                        ..Z
                    }
                }
                // Stasis (a card held): not a key.
                STASIS => Z,
                _ => return None,
            }
        }
        MonsterAi::Byrd(_) => {
            moves!(Byrd: PECK, GO_AIRBORNE, SWOOP, STUNNED, HEADBUTT, CAW);
            match mv {
                PECK | SWOOP | HEADBUTT => Z,
                // Flight on itself: not a key.
                GO_AIRBORNE => Z,
                STUNNED => NOOP,
                // J:Byrd.java:137
                CAW => MoveEffects { str: 1, ..Z },
                _ => return None,
            }
        }
        MonsterAi::Centurion(f) => {
            moves!(Centurion: SLASH, PROTECT, FURY);
            match mv {
                SLASH | FURY => Z,
                // J:Centurion.java:89: `GainBlockRandomMonsterAction(this, blockAmount)`, against
                // the monsters present now.
                PROTECT => random_ally_block(g, m, f.block_amount),
                _ => return None,
            }
        }
        MonsterAi::Champ(f) => {
            moves!(
                Champ: HEAVY_SLASH,
                DEFENSIVE_STANCE,
                EXECUTE,
                FACE_SLAP,
                GLOAT,
                TAUNT,
                ANGER,
            );
            match mv {
                HEAVY_SLASH | EXECUTE => Z,
                // Metallicize: not a key.
                DEFENSIVE_STANCE => MoveEffects {
                    block: f.block_amt,
                    ..Z
                },
                // J:Champ.java:187-189
                FACE_SLAP => MoveEffects {
                    frail: 2,
                    vuln: 2,
                    ..Z
                },
                GLOAT => MoveEffects {
                    str: f.str_amt,
                    ..Z
                },
                // :197-199
                TAUNT => MoveEffects {
                    weak: 2,
                    vuln: 2,
                    ..Z
                },
                // :205-209: the debuff cleanse (negative Strength removed), then `strAmt * 3`.
                ANGER => MoveEffects {
                    str: f.str_amt * 3 + negative_strength(g, m),
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Chosen(_) => {
            moves!(Chosen: ZAP, DRAIN, DEBILITATE, HEX, POKE);
            match mv {
                ZAP | POKE => Z,
                // J:Chosen.java:104-105
                DRAIN => MoveEffects {
                    weak: 3,
                    str: 3,
                    ..Z
                },
                // :112
                DEBILITATE => MoveEffects { vuln: 2, ..Z },
                // Hex: not a key.
                HEX => Z,
                _ => return None,
            }
        }
        MonsterAi::GremlinLeader(f) => {
            moves!(GremlinLeader: RALLY, ENCOURAGE, STAB);
            match mv {
                // J:GremlinLeader.java:99-100: two SummonGremlinActions, each into the first slot
                // of `gremlins` that is empty or holds a dying gremlin (`identifySlot`), none if
                // no slot is: as many as the free slots now, at most 2.
                RALLY => {
                    let free = f
                        .gremlins
                        .iter()
                        .filter(|s| match s {
                            None => true,
                            Some(r) => g.mons.get(*r).c.is_dying,
                        })
                        .count() as i32;
                    MoveEffects {
                        summon: free.min(2),
                        ..Z
                    }
                }
                // :103-112: Strength to itself and to every other monster not dying (allies'
                // Strength is not a key), and `blockAmt` block to each of those others.
                ENCOURAGE => {
                    let ally = g.mons.list.iter().any(|o| o.r != m && !o.c.is_dying);
                    MoveEffects {
                        str: f.str_amt,
                        block_allies: if ally { f.block_amt } else { 0 },
                        ..Z
                    }
                }
                STAB => Z,
                _ => return None,
            }
        }
        MonsterAi::Healer(f) => {
            moves!(Healer: ATTACK, HEAL, BUFF);
            match mv {
                // J:Healer.java:84
                ATTACK => MoveEffects { frail: 2, ..Z },
                // Heals every monster: not a key.
                HEAL => Z,
                // :100-106: Strength to every monster not dying or escaping, itself included.
                BUFF => MoveEffects {
                    str: f.str_amt,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Mugger(f) => {
            moves!(Mugger: MUG, SMOKE_BOMB, ESCAPE, BIGSWIPE);
            match mv {
                // Gold stolen: not a key.
                MUG | BIGSWIPE => Z,
                // J:Mugger.java:113-118: `escapeDef + 6` from A17.
                SMOKE_BOMB => MoveEffects {
                    block: if a >= 17 {
                        f.escape_def + 6
                    } else {
                        f.escape_def
                    },
                    ..Z
                },
                // As the Looter's ESCAPE: not `dies`.
                ESCAPE => Z,
                _ => return None,
            }
        }
        MonsterAi::ShelledParasite(_) => {
            moves!(ShelledParasite: FELL, DOUBLE_STRIKE, LIFE_SUCK, STUNNED);
            match mv {
                // J:ShelledParasite.java:108
                FELL => MoveEffects { frail: 2, ..Z },
                // LIFE_SUCK's heal: not a key.
                DOUBLE_STRIKE | LIFE_SUCK => Z,
                STUNNED => NOOP,
                _ => return None,
            }
        }
        MonsterAi::SlaverBoss(f) => {
            moves!(SlaverBoss: SCOURING_WHIP);
            match mv {
                // J:Taskmaster.java:69-72: `woundCount` Wounds into the discard pile; Strength 1
                // from A18.
                SCOURING_WHIP => MoveEffects {
                    wound_cards: f.wound_count,
                    str: if a >= 18 { 1 } else { 0 },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SnakePlant(_) => {
            moves!(SnakePlant: CHOMPY_CHOMPS, SPORES);
            match mv {
                CHOMPY_CHOMPS => Z,
                // J:SnakePlant.java:112-113
                SPORES => MoveEffects {
                    frail: 2,
                    weak: 2,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Snecko(_) => {
            moves!(Snecko: GLARE, BITE, TAIL);
            match mv {
                // Confused: not a key.
                GLARE => Z,
                BITE => Z,
                // J:Snecko.java:108-115: Weak 2 from A17, Vulnerable 2.
                TAIL => MoveEffects {
                    weak: if a >= 17 { 2 } else { 0 },
                    vuln: 2,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SphericGuardian(_) => {
            moves!(
                SphericGuardian: BIG_ATTACK,
                INITIAL_BLOCK_GAIN,
                BLOCK_ATTACK,
                FRAIL_ATTACK,
            );
            match mv {
                BIG_ATTACK => Z,
                // J:SphericGuardian.java:91-95: 35 from A17, else 25.
                INITIAL_BLOCK_GAIN => MoveEffects {
                    block: if a >= 17 { 35 } else { 25 },
                    ..Z
                },
                // :105
                BLOCK_ATTACK => MoveEffects { block: 15, ..Z },
                // :114
                FRAIL_ATTACK => MoveEffects { frail: 5, ..Z },
                _ => return None,
            }
        }
        MonsterAi::TheCollector(f) => {
            moves!(TheCollector: SPAWN, FIREBALL, BUFF, MEGA_DEBUFF, REVIVE);
            match mv {
                // J:TheCollector.java:113-120: a Torch Head into each of slots 1 and 2.
                SPAWN => MoveEffects { summon: 2, ..Z },
                FIREBALL => Z,
                // :128-138: `blockAmt + 5` from A19; Strength to every monster not dead, dying or
                // escaping, itself included (allies' Strength is not a key).
                BUFF => MoveEffects {
                    block: if a >= 19 {
                        f.block_amt + 5
                    } else {
                        f.block_amt
                    },
                    str: f.str_amt,
                    ..Z
                },
                MEGA_DEBUFF => MoveEffects {
                    weak: f.mega_debuff_amt,
                    vuln: f.mega_debuff_amt,
                    frail: f.mega_debuff_amt,
                    ..Z
                },
                // :158-168: a new Torch Head for each slot of `enemySlots` whose Torch Head is
                // dying (or dead) now.
                REVIVE => {
                    let n = f
                        .enemy_slots
                        .iter()
                        .filter(|&(_, t)| g.mons.get(t).c.is_dying)
                        .count() as i32;
                    MoveEffects { summon: n, ..Z }
                }
                _ => return None,
            }
        }
        MonsterAi::TorchHead(_) => {
            moves!(TorchHead: TACKLE);
            match mv {
                TACKLE => Z,
                _ => return None,
            }
        }

        // -----------------------------------------------------------------------------------
        // Act 3 (beyond).
        MonsterAi::AwakenedOne(_) => {
            moves!(
                AwakenedOne: SLASH,
                SOUL_STRIKE,
                REBIRTH,
                DARK_ECHO,
                SLUDGE,
                TACKLE,
            );
            match mv {
                SLASH | SOUL_STRIKE | DARK_ECHO | TACKLE => Z,
                // The half-dead turn: it revives itself (`changeState("REBIRTH")`: half-dead
                // cleared, max HP reset, healed to it).
                REBIRTH => MoveEffects { summon: 1, ..Z },
                // J:AwakenedOne.java:193: one Void shuffled into the draw pile.
                SLUDGE => MoveEffects {
                    void_cards: 1,
                    flags: MoveEffects::TO_DRAW,
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Darkling(_) => {
            moves!(Darkling: CHOMP, HARDEN, NIP, COUNT, REINCARNATE);
            match mv {
                CHOMP | NIP => Z,
                // J:Darkling.java:101-104: 12 block; Strength 2 from A17.
                HARDEN => MoveEffects {
                    block: 12,
                    str: if a >= 17 { 2 } else { 0 },
                    ..Z
                },
                // The half-dead turn: nothing.
                COUNT => NOOP,
                // It revives itself (healed to half its max HP, `changeState("REVIVE")`).
                REINCARNATE => MoveEffects { summon: 1, ..Z },
                _ => return None,
            }
        }
        MonsterAi::Dagger(_) => {
            moves!(Dagger: WOUND, EXPLODE);
            match mv {
                // J:SnakeDagger.java:55
                WOUND => MoveEffects {
                    wound_cards: 1,
                    ..Z
                },
                // :62: `LoseHPAction(this, this, currentHealth)` after the hit.
                EXPLODE => GONE,
                _ => return None,
            }
        }
        MonsterAi::Deca(_) => {
            moves!(Deca: BEAM, SQUARE_OF_PROTECTION);
            match mv {
                // J:Deca.java:113: two Dazed into the discard pile.
                BEAM => MoveEffects {
                    dazed_cards: 2,
                    ..Z
                },
                // :116-123: 16 block to every monster, itself included (and Plated Armor from
                // A19: not a key).
                SQUARE_OF_PROTECTION => MoveEffects {
                    block: 16,
                    block_allies: if has_living_ally(g, m) { 16 } else { 0 },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Donu(_) => {
            moves!(Donu: BEAM, CIRCLE_OF_PROTECTION);
            match mv {
                BEAM => Z,
                // J:Donu.java:110: Strength 3 to every monster, itself included.
                CIRCLE_OF_PROTECTION => MoveEffects { str: 3, ..Z },
                _ => return None,
            }
        }
        MonsterAi::Exploder(_) => {
            moves!(Exploder: ATTACK, BLOCK);
            // Its Explosive power (3 at the start, J:Exploder.java:62, one less each turn) at 1
            // when its turn is taken explodes it: 30 damage to the player, then SuicideAction
            // (J:powers/ExplosivePower.java:42-52, `duringTurn` after `takeTurn`).
            match mv {
                // Dies only with Explosive at 1, read from the power as it stands (a state the
                // script never pairs with ATTACK).
                ATTACK => {
                    if power_amount(g, m, PowerId::Explosive) == Some(1) {
                        GONE
                    } else {
                        Z
                    }
                }
                // BLOCK itself queues nothing (despite its name, no block). **The one arm that
                // answers for the move as the script uses it, not "as executed now":** the
                // script sets BLOCK only for its third turn (`turnCount >= 2`, J:Exploder.java:
                // 79-85), the turn it explodes, so BLOCK always `dies`. The table is read for
                // the NEXT turn's tokens too, and on its second turn the coming BLOCK must say
                // it goes although Explosive still stands at 2.
                BLOCK => GONE,
                _ => return None,
            }
        }
        MonsterAi::GiantHead(_) => {
            moves!(GiantHead: GLARE, IT_IS_TIME, COUNT);
            match mv {
                // J:GiantHead.java:89
                GLARE => MoveEffects { weak: 1, ..Z },
                IT_IS_TIME | COUNT => Z,
                _ => return None,
            }
        }
        MonsterAi::Maw(f) => {
            moves!(Maw: ROAR, SLAM, DROOL, NOMNOMNOM);
            match mv {
                ROAR => MoveEffects {
                    weak: f.terrify_dur,
                    frail: f.terrify_dur,
                    ..Z
                },
                SLAM | NOMNOMNOM => Z,
                DROOL => MoveEffects { str: f.str_up, ..Z },
                _ => return None,
            }
        }
        // Every Nemesis turn ends with Intangible 1 on itself if it has none: not a key.
        MonsterAi::Nemesis(_) => {
            moves!(Nemesis: TRI_ATTACK, SCYTHE, TRI_BURN);
            match mv {
                TRI_ATTACK | SCYTHE => Z,
                // J:Nemesis.java:101-105: 5 Burns from A18, else 3, into the discard pile.
                TRI_BURN => MoveEffects {
                    burn_cards: if a >= 18 { 5 } else { 3 },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::OrbWalker(_) => {
            moves!(OrbWalker: LASER, CLAW);
            match mv {
                // J:OrbWalker.java:80: `MakeTempCardInDiscardAndDeckAction(new Burn())`: one Burn
                // shuffled into the draw pile and one into the discard pile.
                LASER => MoveEffects {
                    burn_cards: 2,
                    flags: MoveEffects::TO_DRAW,
                    ..Z
                },
                CLAW => Z,
                _ => return None,
            }
        }
        MonsterAi::Reptomancer(f) => {
            moves!(Reptomancer: SNAKE_STRIKE, SPAWN_DAGGER, BIG_BITE);
            match mv {
                // J:Reptomancer.java:130
                SNAKE_STRIKE => MoveEffects { weak: 1, ..Z },
                // :133-145: up to `daggersPerSpawn` Daggers, one into each slot of `daggers` that
                // is empty or holds a dead or escaped Dagger, in slot order: as many as the free
                // slots now.
                SPAWN_DAGGER => {
                    let free = f
                        .daggers
                        .iter()
                        .filter(|s| match s {
                            None => true,
                            Some(d) => g.mons.get(*d).is_dead_or_escaped(),
                        })
                        .count() as i32;
                    MoveEffects {
                        summon: free.min(f.daggers_per_spawn),
                        ..Z
                    }
                }
                BIG_BITE => Z,
                _ => return None,
            }
        }
        MonsterAi::Repulsor(f) => {
            moves!(Repulsor: DAZE, ATTACK);
            match mv {
                // `dazeAmt` Dazed shuffled into the draw pile.
                DAZE => MoveEffects {
                    dazed_cards: f.daze_amt,
                    flags: MoveEffects::TO_DRAW,
                    ..Z
                },
                ATTACK => Z,
                _ => return None,
            }
        }
        MonsterAi::Serpent(_) => {
            moves!(Serpent: QUICK_TACKLE, CONSTRICT, SMASH);
            match mv {
                QUICK_TACKLE | SMASH => Z,
                // Constricted: not a key.
                CONSTRICT => Z,
                _ => return None,
            }
        }
        MonsterAi::Spiker(_) => {
            moves!(Spiker: ATTACK, BUFF_THORNS);
            match mv {
                ATTACK => Z,
                // Thorns on itself: not a key.
                BUFF_THORNS => Z,
                _ => return None,
            }
        }
        MonsterAi::TimeEater(f) => {
            moves!(TimeEater: REVERBERATE, RIPPLE, HEAD_SLAM, HASTE);
            match mv {
                REVERBERATE => Z,
                // J:TimeEater.java:120-127: 20 block; Vulnerable 1, Weak 1; Frail 1 from A19.
                RIPPLE => MoveEffects {
                    block: 20,
                    vuln: 1,
                    weak: 1,
                    frail: if a >= 19 { 1 } else { 0 },
                    ..Z
                },
                // :133-136: Draw Reduction (not a key); two Slimed into the discard pile from
                // A19.
                HEAD_SLAM => MoveEffects {
                    slimed_cards: if a >= 19 { 2 } else { 0 },
                    ..Z
                },
                // :139-145: the debuff cleanse (negative Strength removed), the heal (not a key),
                // and `headSlamDmg` block from A19.
                HASTE => MoveEffects {
                    block: if a >= 19 { f.head_slam_dmg } else { 0 },
                    str: negative_strength(g, m),
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::Transient(_) => {
            moves!(Transient: ATTACK);
            match mv {
                // Its Fading power at 1 when its turn is taken kills it after the attack
                // (SuicideAction, J:powers/FadingPower.java:37-45, `duringTurn` after
                // `takeTurn`). Read from the power as it stands.
                ATTACK => {
                    if power_amount(g, m, PowerId::Fading) == Some(1) {
                        GONE
                    } else {
                        Z
                    }
                }
                _ => return None,
            }
        }
        MonsterAi::WrithingMass(f) => {
            moves!(
                WrithingMass: BIG_HIT,
                MULTI_HIT,
                ATTACK_BLOCK,
                ATTACK_DEBUFF,
                MEGA_DEBUFF,
            );
            match mv {
                BIG_HIT | MULTI_HIT => Z,
                // J:WrithingMass.java:97: block = the move's own base damage
                // (`damage.get(2).base`).
                ATTACK_BLOCK => MoveEffects {
                    block: mo.damage[2].base,
                    ..Z
                },
                ATTACK_DEBUFF => MoveEffects {
                    weak: f.normal_debuff_amt,
                    vuln: f.normal_debuff_amt,
                    ..Z
                },
                // A Parasite into the master deck (not the combat piles): not a key.
                MEGA_DEBUFF => Z,
                _ => return None,
            }
        }

        // -----------------------------------------------------------------------------------
        // Act 4 (ending).
        MonsterAi::CorruptHeart(f) => {
            moves!(
                CorruptHeart: BLOOD_SHOTS,
                ECHO_ATTACK,
                DEBILITATE,
                GAIN_ONE_STRENGTH,
            );
            match mv {
                // Painful Stabs from its third buff on: Wounds as the Book of Stabbing's.
                BLOOD_SHOTS => painful_stabs(g, m, f.blood_hit_count),
                ECHO_ATTACK => painful_stabs(g, m, 1),
                // J:CorruptHeart.java:130-142: Vulnerable, Weak and Frail 2; one each of Dazed,
                // Slimed, Wound, Burn and Void shuffled into the draw pile.
                DEBILITATE => MoveEffects {
                    vuln: 2,
                    weak: 2,
                    frail: 2,
                    dazed_cards: 1,
                    slimed_cards: 1,
                    wound_cards: 1,
                    burn_cards: 1,
                    void_cards: 1,
                    flags: MoveEffects::TO_DRAW,
                    ..Z
                },
                // :145-168: `additionalAmount + 2` (the negative Strength it cancels, plus 2),
                // then by `buffCount` as it stands: Strength 10 at the fourth buff, 50 from the
                // fifth (the first three give Artifact, Beat of Death and Painful Stabs: not
                // keys).
                GAIN_ONE_STRENGTH => {
                    let ladder = match f.buff_count {
                        0..=2 => 0,
                        3 => 10,
                        _ => 50,
                    };
                    MoveEffects {
                        str: negative_strength(g, m) + 2 + ladder,
                        ..Z
                    }
                }
                _ => return None,
            }
        }
        MonsterAi::SpireShield(_) => {
            moves!(SpireShield: BASH, FORTIFY, SMASH);
            match mv {
                // The player's Strength (or Focus) -1: not a key.
                BASH => Z,
                // J:SpireShield.java:82-85: 30 block to every monster, itself included.
                FORTIFY => MoveEffects {
                    block: 30,
                    block_allies: if has_living_ally(g, m) { 30 } else { 0 },
                    ..Z
                },
                // :91-96: 99 from A18; below, the move's damage output as last computed
                // (`damage.get(1).output`).
                SMASH => MoveEffects {
                    block: if a >= 18 { 99 } else { mo.damage[1].output },
                    ..Z
                },
                _ => return None,
            }
        }
        MonsterAi::SpireSpear(_) => {
            moves!(SpireSpear: BURN_STRIKE, PIERCER, SKEWER);
            match mv {
                // J:SpireSpear.java:79-84: two Burns on top of the draw pile from A18, else into
                // the discard pile.
                BURN_STRIKE => MoveEffects {
                    burn_cards: 2,
                    flags: if a >= 18 { MoveEffects::TO_DRAW } else { 0 },
                    ..Z
                },
                // :86-90: Strength 2 to every monster, itself included.
                PIERCER => MoveEffects { str: 2, ..Z },
                SKEWER => Z,
                _ => return None,
            }
        }
    })
}

// ---------------------------------------------------------------------------------------------
// State readers (public state only).

/// The amount of `m`'s power `id`, if it has one.
fn power_amount(g: &Game, m: MonRef, id: PowerId) -> Option<i32> {
    get_power(g, Creature::Monster(m), id).map(|p| g.powers[p].amount)
}

/// The negative Strength a cleanse of `m`'s debuffs removes (`RemoveDebuffsAction`: Strength is
/// a debuff while negative, `strength_power`'s type), as a positive number; 0 if none.
fn negative_strength(g: &Game, m: MonRef) -> i32 {
    match power_amount(g, m, PowerId::Strength) {
        Some(n) if n < 0 => -n,
        _ => 0,
    }
}

/// Painful Stabs (the Book of Stabbing's pre-battle power, the Heart's third buff): a Wound into
/// the discard pile per hit that deals unblocked damage (J:powers/PainfulStabsPower.java:31-34):
/// an upper bound, one per hit; none without the power.
fn painful_stabs(g: &Game, m: MonRef, hits: i32) -> MoveEffects {
    let stabs = power_amount(g, m, PowerId::PainfulStabs).is_some();
    MoveEffects {
        wound_cards: if stabs { hits } else { 0 },
        ..Z
    }
}

/// Whether `m` has a living (not dying, not dead) other monster: the receivers of a block to
/// "every monster" (`GainBlockAction` skips a dying or dead target,
/// J:actions/common/GainBlockAction.java:44).
fn has_living_ally(g: &Game, m: MonRef) -> bool {
    g.mons
        .list
        .iter()
        .any(|o| o.r != m && !o.c.is_dying && !o.c.is_dead)
}

/// `GainBlockRandomMonsterAction(source, amount)` (J:actions/unique/GainBlockRandomMonsterAction.java
/// :19-40) as it would resolve now: to a random other monster whose intent is not ESCAPE and that
/// is not dying (`block_allies`), else to the source itself (`block`).
fn random_ally_block(g: &Game, m: MonRef, amount: i32) -> MoveEffects {
    let any = g
        .mons
        .list
        .iter()
        .any(|o| o.r != m && o.intent != Intent::Escape && !o.c.is_dying);
    if any {
        MoveEffects {
            block_allies: amount,
            ..Z
        }
    } else {
        MoveEffects { block: amount, ..Z }
    }
}

/// The byte of `monster`'s move `name` in the vocabulary, at compile time.
const fn vocab(monster: MonsterId, name: &str) -> i8 {
    let mut i = 0;
    while i < MOVES.len() {
        let d = &MOVES[i];
        if d.monster as u16 == monster as u16 && str_eq(d.name, name) {
            return d.byte;
        }
        i += 1;
    }
    panic!("not a move of the vocabulary")
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
