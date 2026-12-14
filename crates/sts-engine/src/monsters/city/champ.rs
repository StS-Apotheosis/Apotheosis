//! Java: com/megacrit/cardcrawl/monsters/city/Champ.java (M5, a City boss).
//!
//! The A4/A9/A19 values, the A9 HP and A19's Defensive Stance threshold are ported literally and
//! verified by lockstep at A0 and A20 (the spec's `ascension`). Below half HP the first roll is
//! Anger (`thresholdReached`: debuffs removed, Shackled removed, triple Strength), and from then on
//! Execute whenever neither of the last two moves was Execute. The taunts, the limit-break shout
//! and the death quote pick their text with the unseeded `MathUtils` (display); their Talk and
//! Shout placeholders still occupy queue slots.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::actions::unique::remove_debuffs_action::RemoveDebuffsAction;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::characters::abstract_player::has_relic;
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{EnemyType, Intent};
use crate::generated::ids::{MonsterId, PowerId, RelicId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{frail_power, metallicize_power, strength_power, vulnerable_power, weak_power};

/// `Champ`.
pub struct Champ;

/// The generated id the class registers under (`MonsterId::Champ`).
pub const ID: MonsterId = MonsterId::Champ;

crate::java_fields! {
    /// J:monsters/city/Champ.java:59-80
    pub struct Fields {
        slash_dmg: i32 = "slashDmg",
        execute_dmg: i32 = "executeDmg",
        slap_dmg: i32 = "slapDmg",
        block_amt: i32 = "blockAmt",
        str_amt: i32 = "strAmt",
        forge_amt: i32 = "forgeAmt",
        num_turns: i32 = "numTurns",
        forge_times: i32 = "forgeTimes",
        forge_threshold: i32 = "forgeThreshold",
        threshold_reached: bool = "thresholdReached",
        first_turn: bool = "firstTurn",
    }
}

/// `HEAVY_SLASH` (:44).
pub const HEAVY_SLASH: i8 = 1;
/// `DEFENSIVE_STANCE` (:45).
pub const DEFENSIVE_STANCE: i8 = 2;
/// `EXECUTE` (:46).
pub const EXECUTE: i8 = 3;
/// `FACE_SLAP` (:47).
pub const FACE_SLAP: i8 = 4;
/// `GLOAT` (:48).
pub const GLOAT: i8 = 5;
/// `TAUNT` (:49).
pub const TAUNT: i8 = 6;
/// `ANGER` (:50).
pub const ANGER: i8 = 7;

const LEAF_THRESHOLD_ANGER: usize = 0;
const LEAF_EXECUTE: usize = 1;
const LEAF_FOURTH_TURN_TAUNT: usize = 2;
const LEAF_LE15_DEFENSIVE_STANCE: usize = 3;
const LEAF_LE30_GLOAT: usize = 4;
const LEAF_LE55_FACE_SLAP: usize = 5;
const LEAF_HEAVY_SLASH: usize = 6;
const LEAF_FACE_SLAP_AFTER_SLASH: usize = 7;

/// `new Champ()` (:82-130); the monster joins the current group. `super(…, 420, …, offsetX
/// -90.0F, offsetY 0.0F)`; one `monsterHpRng` draw (`setHp(hp)` = `setHp(hp, hp)`).
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:76-80) run after `super(...)`; the six move values have none.
    let ai = MonsterAi::Champ(Fields {
        slash_dmg: 0,
        execute_dmg: 0,
        slap_dmg: 0,
        block_amt: 0,
        str_amt: 0,
        forge_amt: 0,
        num_turns: 0,
        forge_times: 0,
        forge_threshold: 2,
        threshold_reached: false,
        first_turn: true,
    });
    g.mons.push_new(r, ID, 420, -90.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: text position; loadAnimation, the Idle track's MathUtils.random() time and its
    // time scale: cosmetic
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 440, 440);
    } else {
        abstract_monster::set_hp(g, r, 420, 420);
    }
    // (slash, execute, slap, str, forge, block)
    let v = if g.ascension_level >= 19 {
        (18, 10, 14, 4, 7, 20)
    } else if g.ascension_level >= 9 {
        (18, 10, 14, 3, 6, 18)
    } else if g.ascension_level >= 4 {
        (18, 10, 14, 3, 5, 15)
    } else {
        (16, 10, 12, 2, 5, 15)
    };
    let f = Champ::f_mut(g, r);
    (
        f.slash_dmg,
        f.execute_dmg,
        f.slap_dmg,
        f.str_amt,
        f.forge_amt,
        f.block_amt,
    ) = v;
    let me = Some(Creature::Monster(r));
    let mo = g.mons.get_mut(r);
    mo.damage.push(DamageInfo::normal(me, v.0));
    mo.damage.push(DamageInfo::normal(me, v.1));
    mo.damage.push(DamageInfo::normal(me, v.2));
    r
}

// Private helpers with no logic to port: getTaunt() (:233-240), getLimitBreak() (:242-247) and
// getDeathQuote() (:249-254) pick a line of text with the unseeded `MathUtils.random`.

/// The two `setMove(SLAP_NAME, 4, ATTACK_DEBUFF, damage.get(2).base)` leaves.
fn set_face_slap(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[2].base;
    abstract_monster::set_move(g, m, FACE_SLAP, Intent::AttackDebuff, base, 0, false);
}

/// `setMove(STANCE_NAME, 2, DEFEND_BUFF)` with `forgeTimes++` before it (:270-278).
fn set_defensive_stance(g: &mut Game, m: MonRef) {
    Champ::f_mut(g, m).forge_times += 1;
    abstract_monster::set_move_named(g, m, DEFENSIVE_STANCE, Intent::DefendBuff);
}

impl MonsterClass for Champ {
    /// Everything the class creates (MetallicizePower, StrengthPower, FrailPower,
    /// VulnerablePower, WeakPower, RemoveDebuffsAction, RemoveSpecificPowerAction,
    /// ChangeStateAction, DamageAction, GainBlockAction, ApplyPowerAction, SFXAction,
    /// RollMoveAction, the animation, Wait, VFX, Talk and Shout placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("HEAVY_SLASH", HEAVY_SLASH),
        ("DEFENSIVE_STANCE", DEFENSIVE_STANCE),
        ("EXECUTE", EXECUTE),
        ("FACE_SLAP", FACE_SLAP),
        ("GLOAT", GLOAT),
        ("TAUNT", TAUNT),
        ("ANGER", ANGER),
    ];

    /// The A0 `getMove` leaves, in source order (:257-293; A19's Defensive Stance branch at
    /// :269-274 is not an A0 leaf).
    const AI_LEAVES: &'static [&'static str] = &[
        "threshold_anger",
        "execute",
        "fourth_turn_taunt",
        "le15_defensive_stance",
        "le30_gloat",
        "le55_face_slap",
        "heavy_slash",
        "face_slap_after_slash",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move. It draws nothing inside; it reads its own HP against half its maximum (integer
    /// division), the history (`lastMove`, `lastMoveBefore`) and `numTurns`, `forgeTimes`,
    /// `thresholdReached`, and writes those three **by path**: `numTurns` counts every roll and
    /// goes back to 0 with TAUNT, ANGER sets `thresholdReached`, DEFENSIVE_STANCE counts
    /// `forgeTimes` up. Its Talk before EXECUTE is queued outside a probe only. `takeTurn`
    /// writes `firstTurn`, which the script never reads, and always queues the roll: the
    /// default `script_after`.
    ///
    /// **`move_dist::as_if` is enough as it is.** The outcomes of one roll differ in fields only
    /// where the roll is a draw (DEFENSIVE_STANCE's `forgeTimes` against GLOAT, FACE_SLAP and
    /// HEAVY_SLASH; ANGER, EXECUTE and TAUNT are certain rolls), and nothing writes the class's
    /// fields between a roll and the turn that executes it (`takeTurn`'s `firstTurn` comes with
    /// the execution; `damage`, `changeState` and `die` write none), so swapping the fields
    /// whole puts back exactly what that roll would have left. The move after the current one
    /// is a forecast in one respect: the HP is read as it stands, and the player can push it
    /// below half (ANGER, then EXECUTE) before the roll.
    const MOVE_DIST_AUDITED: bool = true;

    /// `takeTurn()` (:141-213). On the first turn, the Champion Belt's taunt (a Talk) when the
    /// player has the relic. HEAVY_SLASH: the "ATTACK" state, a Wait, the slash (VFX), the
    /// DamageAction with `damage.get(0)`. DEFENSIVE_STANCE: `blockAmt` Block, then Metallicize
    /// `forgeAmt`. EXECUTE: the jump, a Wait, then twice the slash (VFX) and a DamageAction with
    /// `damage.get(1)`. FACE_SLAP: a SFXAction, the fast attack, the DamageAction with
    /// `damage.get(2)`, then Frail 2 and Vulnerable 2 on the player. GLOAT: Strength `strAmt`.
    /// TAUNT: a SFXAction, the taunt (Talk), Weak 2 and Vulnerable 2 on the player. ANGER: a
    /// SFXAction, the shout, three flame VFX, RemoveDebuffsAction, RemoveSpecificPowerAction of
    /// "Shackled", Strength `strAmt * 3`. Then the RollMoveAction. (`vfxSpeed` is display.)
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let player = Creature::Player;
        if Self::f(g, m).first_turn {
            Self::f_mut(g, m).first_turn = false;
            if has_relic(g, RelicId::ChampionBelt) {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
            }
        }
        match g.mons.get(m).next_move {
            HEAVY_SLASH => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a =
                    DamageAction::new(g, Some(player), DamageInfoRef::MonsterMove { m, idx: 0 });
                add_to_bottom(g, Action::Damage(a));
            }
            DEFENSIVE_STANCE => {
                let (block_amt, forge_amt) = {
                    let f = Self::f(g, m);
                    (f.block_amt, f.forge_amt)
                };
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), block_amt)),
                );
                let p = metallicize_power::new(me, forge_amt);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, forge_amt);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            EXECUTE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateJump));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                for _ in 0..2 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                    let a = DamageAction::new(
                        g,
                        Some(player),
                        DamageInfoRef::MonsterMove { m, idx: 1 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            FACE_SLAP => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateFastAttack));
                let a =
                    DamageAction::new(g, Some(player), DamageInfoRef::MonsterMove { m, idx: 2 });
                add_to_bottom(g, Action::Damage(a));
                let p = frail_power::new(player, 2, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = vulnerable_power::new(g, player, 2, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            GLOAT => {
                let str_amt = Self::f(g, m).str_amt;
                let p = strength_power::new(me, str_amt);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, str_amt);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            TAUNT => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                let p = weak_power::new(player, 2, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = vulnerable_power::new(g, player, 2, true);
                let a = ApplyPowerAction::new(g, Some(player), Some(me), p, 2);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            ANGER => {
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                for _ in 0..3 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                }
                add_to_bottom(g, Action::RemoveDebuffs(RemoveDebuffsAction::new(me)));
                let a = RemoveSpecificPowerAction::by_id(Some(me), Some(me), PowerId::Shackled);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
                let amt = Self::f(g, m).str_amt * 3;
                let p = strength_power::new(me, amt);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amt);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(key)` (:216-222): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:225-231): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:257-293). `numTurns` counts every roll. Below half max HP (int division)
    /// the first time: ANGER. Once it has been, EXECUTE whenever neither of the last two moves
    /// was EXECUTE (the death quote, a Talk, goes to the top of the queue at once). Else on the
    /// fourth roll without the threshold: TAUNT, `numTurns` back to 0. Else DEFENSIVE_STANCE
    /// (twice at most, `forgeThreshold`; not twice running; `num` ≤ 15, ≤ 30 from A19); else
    /// GLOAT (`num` ≤ 30, not after GLOAT or DEFENSIVE_STANCE); else FACE_SLAP (`num` ≤ 55, not
    /// twice running); else HEAVY_SLASH, or FACE_SLAP after it.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        Self::f_mut(g, m).num_turns += 1;
        let (hp, max_hp) = {
            let c = &g.mons.get(m).c;
            (c.hp, c.max_hp)
        };
        let (threshold_reached, num_turns, forge_open) = {
            let f = Self::f(g, m);
            (
                f.threshold_reached,
                f.num_turns,
                f.forge_times < f.forge_threshold,
            )
        };
        if hp < max_hp / 2 && !threshold_reached {
            cov_leaf!(g, ID, LEAF_THRESHOLD_ANGER);
            Self::f_mut(g, m).threshold_reached = true;
            abstract_monster::set_move_named(g, m, ANGER, Intent::Buff);
        } else if !abstract_monster::last_move(g, m, EXECUTE)
            && !abstract_monster::last_move_before(g, m, EXECUTE)
            && threshold_reached
        {
            cov_leaf!(g, ID, LEAF_EXECUTE);
            // Not Java: `if`, a hypothetical run queues nothing (`crate::move_dist`).
            if !g.probe.on {
                add_to_top(g, Action::cosmetic(CosmeticClass::Talk));
            }
            let base = g.mons.get(m).damage[1].base;
            abstract_monster::set_move(g, m, EXECUTE, Intent::Attack, base, 2, true);
        } else if num_turns == 4 && !threshold_reached {
            cov_leaf!(g, ID, LEAF_FOURTH_TURN_TAUNT);
            abstract_monster::set_move_named(g, m, TAUNT, Intent::Debuff);
            Self::f_mut(g, m).num_turns = 0;
        } else {
            if g.ascension_level >= 19 {
                if !abstract_monster::last_move(g, m, DEFENSIVE_STANCE) && forge_open && num <= 30 {
                    set_defensive_stance(g, m);
                    return;
                }
            } else if !abstract_monster::last_move(g, m, DEFENSIVE_STANCE)
                && forge_open
                && num <= 15
            {
                cov_leaf!(g, ID, LEAF_LE15_DEFENSIVE_STANCE);
                set_defensive_stance(g, m);
                return;
            }
            if !abstract_monster::last_move(g, m, GLOAT)
                && !abstract_monster::last_move(g, m, DEFENSIVE_STANCE)
                && num <= 30
            {
                cov_leaf!(g, ID, LEAF_LE30_GLOAT);
                abstract_monster::set_move_named(g, m, GLOAT, Intent::Buff);
            } else if !abstract_monster::last_move(g, m, FACE_SLAP) && num <= 55 {
                cov_leaf!(g, ID, LEAF_LE55_FACE_SLAP);
                set_face_slap(g, m);
            } else if !abstract_monster::last_move(g, m, HEAVY_SLASH) {
                cov_leaf!(g, ID, LEAF_HEAVY_SLASH);
                let base = g.mons.get(m).damage[0].base;
                abstract_monster::set_move_dmg(g, m, HEAVY_SLASH, Intent::Attack, base);
            } else {
                cov_leaf!(g, ID, LEAF_FACE_SLAP_AFTER_SLASH);
                set_face_slap(g, m);
            }
        }
    }

    /// `die()` (:296-310): `super.die()`, then `onBossVictoryLogic()`. The shake, the rumble, the
    /// death sound (`MathUtils.randomBoolean()`, unseeded), the ambiance and the unlocks are
    /// cosmetic, audio and profile.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        abstract_monster::on_boss_victory_logic(g, m);
    }

    // Overrides with no logic to port:
    //   usePreBattleAction (:133-138): the music, the ambiance and the boss-seen flag (audio and
    //     profile)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:monsters/city/Champ.java; MonsterHelper.java:434-435).

    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, SpecRoom, start_combat};
    use crate::trace::TraceOpts;

    /// A Champ fight at its first decision.
    fn champ(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(21, EncounterId::Champ);
        spec.act = 2;
        spec.floor = 33;
        spec.room = SpecRoom::Boss;
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    fn next(g: &Game, m: MonRef) -> i8 {
        g.mons.get(m).move_.unwrap().next_move
    }

    /// :82-130: BOSS, the A4/A9/A19 values and HP, the three DamageInfos.
    #[test]
    fn constructor() {
        for (asc, hp, vals) in [
            (0, 420, (16, 10, 12, 2, 5, 15)),
            (4, 420, (18, 10, 14, 3, 5, 15)),
            (9, 440, (18, 10, 14, 3, 6, 18)),
            (19, 440, (18, 10, 14, 4, 7, 20)),
        ] {
            let (g, r) = champ(asc);
            let mo = g.mons.get(r);
            assert_eq!((mo.id, mo.ty, mo.c.max_hp), (ID, EnemyType::Boss, hp));
            let f = Champ::f(&g, r);
            assert_eq!(
                (
                    f.slash_dmg,
                    f.execute_dmg,
                    f.slap_dmg,
                    f.str_amt,
                    f.forge_amt,
                    f.block_amt
                ),
                vals,
                "A{asc}"
            );
            assert_eq!((f.forge_threshold, f.num_turns), (2, 1));
            let dmg: Vec<i32> = mo.damage.iter().map(|d| d.base).collect();
            assert_eq!(dmg, vec![vals.0, vals.1, vals.2]);
        }
    }

    /// :257-293 above half HP at A0, from a clean history (`numTurns` 1, as after `init()`'s
    /// roll): Defensive Stance at most twice (`forgeThreshold`) and never twice running (`num`
    /// ≤ 15); Gloat (≤ 30) never after itself or the stance; Face Slap (≤ 55) never twice
    /// running; else Heavy Slash, Face Slap after it; every fourth roll is Taunt and resets the
    /// count.
    #[test]
    fn get_move_above_half() {
        let (mut g, m) = champ(0);
        g.mons.get_mut(m).move_history.clear();
        Champ::f_mut(&mut g, m).num_turns = 1;
        let mut seen = Vec::new();
        for num in [10, 10, 99, 10, 20, 10, 10, 10, 10, 99, 99, 99, 99] {
            Champ::get_move(&mut g, m, num);
            seen.push(next(&g, m));
        }
        assert_eq!(
            seen,
            [
                DEFENSIVE_STANCE,
                FACE_SLAP,
                TAUNT,
                DEFENSIVE_STANCE,
                FACE_SLAP,
                GLOAT,
                TAUNT,
                GLOAT,
                FACE_SLAP,
                HEAVY_SLASH,
                TAUNT,
                HEAVY_SLASH,
                FACE_SLAP,
            ]
        );
        assert_eq!(Champ::f(&g, m).forge_times, 2);
    }

    /// :259-264: below half max HP the next roll is Anger, once; then Execute unless one of the
    /// last two moves was Execute, its Talk at the top of the queue.
    #[test]
    fn get_move_below_half() {
        let (mut g, m) = champ(0);
        g.mons.get_mut(m).move_history.clear();
        g.mons.get_mut(m).c.hp = 209; // 420 / 2 = 210
        Champ::get_move(&mut g, m, 50);
        assert_eq!(next(&g, m), ANGER);
        assert!(Champ::f(&g, m).threshold_reached);
        g.am.actions.clear();
        Champ::get_move(&mut g, m, 50);
        assert_eq!(next(&g, m), EXECUTE);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (mv.base_damage, mv.multiplier, mv.is_multi_damage),
            (10, 2, true)
        );
        assert!(matches!(g.am.actions.front(), Some(Action::Cosmetic(_))));
        Champ::get_move(&mut g, m, 50);
        assert_ne!(next(&g, m), EXECUTE);
        Champ::get_move(&mut g, m, 50);
        assert_ne!(next(&g, m), EXECUTE, "Execute was the move before last");
        Champ::get_move(&mut g, m, 50);
        assert_eq!(next(&g, m), EXECUTE);
    }
}
