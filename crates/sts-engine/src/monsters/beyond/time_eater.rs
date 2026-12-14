//! Java: com/megacrit/cardcrawl/monsters/beyond/TimeEater.java (M5, track MBE).
//!
//! The A4 damage, the A9 HP and the A19 Frail, Slimed and Haste block are ported literally; A0
//! and A20 are verified by lockstep (the spec's `ascension`). Time Warp (its card count is the
//! power's amount, public) ends the player's turn at twelve cards through the action manager's
//! `call_end_turn_early_sequence` (core). Haste, once, below half HP: debuffs removed and a heal
//! to half.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::heal_action::HealAction;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::remove_debuffs_action::RemoveDebuffsAction;
use crate::cards::abstract_card;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, EnemyType, Intent};
use crate::generated::ids::{CardId, MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{
    draw_reduction_power, frail_power, time_warp_power, vulnerable_power, weak_power,
};
use crate::{rng, site};

/// `TimeEater`.
pub struct TimeEater;

/// The generated id the class registers under (`MonsterId::TimeEater`).
pub const ID: MonsterId = MonsterId::TimeEater;

crate::java_fields! {
    /// J:monsters/beyond/TimeEater.java:53-58
    pub struct Fields {
        reverb_dmg: i32 = "reverbDmg",
        head_slam_dmg: i32 = "headSlamDmg",
        used_haste: bool = "usedHaste",
        first_turn: bool = "firstTurn",
    }
}

/// `REVERBERATE` (:43).
pub const REVERBERATE: i8 = 2;
/// `RIPPLE` (:44).
pub const RIPPLE: i8 = 3;
/// `HEAD_SLAM` (:45).
pub const HEAD_SLAM: i8 = 4;
/// `HASTE` (:46).
pub const HASTE: i8 = 5;

const LEAF_HASTE: usize = 0;
const LEAF_LT45_REVERBERATE: usize = 1;
const LEAF_LT45_REROLL_AFTER_REVERBERATES: usize = 2;
const LEAF_LT80_HEAD_SLAM: usize = 3;
const LEAF_LT80_BOOL_REVERBERATE_AFTER_SLAM: usize = 4;
const LEAF_LT80_RIPPLE_AFTER_SLAM: usize = 5;
const LEAF_GE80_RIPPLE: usize = 6;
const LEAF_GE80_REROLL_AFTER_RIPPLE: usize = 7;

/// `new TimeEater()` (:60-86); the monster joins the current group. `super(…, 456, …, offsetX
/// -50.0F, offsetY 30.0F)`, then one `monsterHpRng` draw (`setHp(480)` from A9, else
/// `setHp(456)`: `setHp(hp, hp)`, a draw either way); BOSS; `reverbDmg` 8 and `headSlamDmg` 32
/// from A4 (else 7 and 26); the two NORMAL DamageInfos.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:57-58) run after `super(...)`, before the body:
    // `usedHaste = false`, `firstTurn = true`.
    let ai = MonsterAi::TimeEater(Fields {
        reverb_dmg: 0,
        head_slam_dmg: 0,
        used_haste: false,
        first_turn: true,
    });
    g.mons.push_new(r, ID, 456, -50.0, ai);
    if g.ascension_level >= 9 {
        abstract_monster::set_hp(g, r, 480, 480);
    } else {
        abstract_monster::set_hp(g, r, 456, 456);
    }
    // loadAnimation, the idle track's MathUtils.random() time, the mix and time scale: cosmetic
    g.mons.get_mut(r).ty = EnemyType::Boss;
    // dialogX/Y: text position
    let (reverb, slam) = if g.ascension_level >= 4 {
        (8, 32)
    } else {
        (7, 26)
    };
    let f = TimeEater::f_mut(g, r);
    f.reverb_dmg = reverb;
    f.head_slam_dmg = slam;
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::new(Some(me), reverb, DamageType::Normal));
    mo.damage
        .push(DamageInfo::new(Some(me), slam, DamageType::Normal));
    r
}

/// `setMove(2, ATTACK, damage.get(0).base, 3, true)`.
fn set_reverberate(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[0].base;
    abstract_monster::set_move(g, m, REVERBERATE, Intent::Attack, dmg, 3, true);
}

/// `setMove(3, DEFEND_DEBUFF)`.
fn set_ripple(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, RIPPLE, Intent::DefendDebuff);
}

/// `setMove(4, ATTACK_DEBUFF, damage.get(1).base)`.
fn set_head_slam(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[1].base;
    abstract_monster::set_move_dmg(g, m, HEAD_SLAM, Intent::AttackDebuff, dmg);
}

impl MonsterClass for TimeEater {
    /// Everything the class creates (TimeWarpPower, DrawReductionPower, Vulnerable, Weak, Frail,
    /// Slimed through MakeTempCardInDiscardAction, RemoveDebuffsAction,
    /// RemoveSpecificPowerAction, HealAction, GainBlockAction, ApplyPowerAction,
    /// ChangeStateAction, DamageAction, RollMoveAction and the Talk, Shout, Wait and VFX
    /// placeholders) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("REVERBERATE", REVERBERATE),
        ("RIPPLE", RIPPLE),
        ("HEAD_SLAM", HEAD_SLAM),
        ("HASTE", HASTE),
    ];

    /// The A0 `getMove` leaves, in source order (:170-193): Haste (once, below half HP); below 45
    /// Reverberate unless the last two were Reverberates (then a reroll on `aiRng.random(50,
    /// 99)`); below 80 Head Slam unless it was the last move, then `randomBoolean(0.66F)` picks
    /// Reverberate or Ripple; 80 and up Ripple unless it was the last move (then a reroll on
    /// `aiRng.random(74)`).
    const AI_LEAVES: &'static [&'static str] = &[
        "haste",
        "lt45_reverberate",
        "lt45_reroll_after_reverberates",
        "lt80_head_slam",
        "lt80_bool_reverberate_after_slam",
        "lt80_ripple_after_slam",
        "ge80_ripple",
        "ge80_reroll_after_ripple",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move; it draws (`randomBoolean(0.66F)`), rerolls (the helpers) and reads `usedHaste`, its
    /// own HP against half its max HP (both on screen) and `lastMove`/`lastTwoMoves`; the HASTE
    /// roll sets `usedHaste` itself (every value of that roll the same). `takeTurn` changes no
    /// field the script reads (`firstTurn` is the talk's) and always queues the roll; HASTE's
    /// heal to half does not matter to the roll behind it, `usedHaste` being set: the default
    /// `script_after`. `P(next)` reads the HP as it stands: a hit that takes it below half
    /// makes the next roll HASTE from then on.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:89-95): the music, the ambiance and the boss-seen mark are
    /// display and profile; `ApplyPowerAction(this, this, new TimeWarpPower(this))` (the
    /// three-argument form: stack amount = the power's amount, 0).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = time_warp_power::new(me);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:98-149). The first turn opens with a TalkAction (the Watcher line is the
    /// other class's) and clears `firstTurn`. REVERBERATE: three times a shock wave (VFX) and
    /// `damage.get(0)`. RIPPLE: 20 Block, Vulnerable 1 and Weak 1 on the player (stack 1), and
    /// Frail 1 from A19. HEAD_SLAM: the "ATTACK" state, a Wait, `damage.get(1)`,
    /// `ApplyPowerAction(player, this, new DrawReductionPower(player, 1))` (stack = the amount,
    /// 1), and two Slimed in the discard pile from A19. HASTE: the shout, `RemoveDebuffsAction`,
    /// `RemoveSpecificPowerAction(this, this, "Shackled")`, a heal of `maxHealth / 2 -
    /// currentHealth` (read when the turn is taken), and from A19 `headSlamDmg` Block. Then the
    /// RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        if Self::f(g, m).first_turn {
            // chosenClass == WATCHER: the Ironclad's line, DIALOG[0]
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
            Self::f_mut(g, m).first_turn = false;
        }
        match g.mons.get(m).next_move {
            REVERBERATE => {
                for _ in 0..3 {
                    add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                    let a = DamageAction::new(
                        g,
                        Some(Creature::Player),
                        DamageInfoRef::MonsterMove { m, idx: 0 },
                    );
                    add_to_bottom(g, Action::Damage(a));
                }
            }
            RIPPLE => {
                let a = GainBlockAction::new(Some(me), Some(me), 20);
                add_to_bottom(g, Action::GainBlock(a));
                let p = vulnerable_power::new(g, Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = weak_power::new(Creature::Player, 1, true);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                add_to_bottom(g, Action::ApplyPower(a));
                if g.ascension_level >= 19 {
                    let p = frail_power::new(Creature::Player, 1, true);
                    let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, 1);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
            }
            HEAD_SLAM => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.4F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let p = draw_reduction_power::new(Creature::Player, 1);
                let stack = p.amount;
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, stack);
                add_to_bottom(g, Action::ApplyPower(a));
                if g.ascension_level >= 19 {
                    let tmpl = abstract_card::make_copy(CardId::Slimed, &mut g.ids);
                    let c = g.cards.push(tmpl);
                    add_to_bottom(
                        g,
                        Action::MakeTempCardInDiscard(MakeTempCardInDiscardAction::new(c, 2)),
                    );
                }
            }
            HASTE => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Shout));
                add_to_bottom(g, Action::RemoveDebuffs(RemoveDebuffsAction::new(me)));
                let a = RemoveSpecificPowerAction::by_id(Some(me), Some(me), PowerId::Shackled);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
                let (max_hp, hp) = {
                    let c = &g.mons.get(m).c;
                    (c.max_hp, c.hp)
                };
                let a = HealAction::new(Some(me), Some(me), max_hp / 2 - hp);
                add_to_bottom(g, Action::Heal(a));
                if g.ascension_level >= 19 {
                    let block = Self::f(g, m).head_slam_dmg;
                    let a = GainBlockAction::new(Some(me), Some(me), block);
                    add_to_bottom(g, Action::GainBlock(a));
                }
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `changeState(stateName)` (:152-158): "ATTACK" plays an animation only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:161-167): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `getMove(num)` (:170-193). Haste first, once, when `currentHealth < maxHealth / 2`. The
    /// rerolls (`getMove(aiRng.random(50, 99))` after two Reverberates below 45,
    /// `getMove(aiRng.random(74))` after a Ripple at 80 and up) recurse.
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let (hp, max_hp) = {
            let c = &g.mons.get(m).c;
            (c.hp, c.max_hp)
        };
        if hp < max_hp / 2 && !Self::f(g, m).used_haste {
            Self::f_mut(g, m).used_haste = true;
            cov_leaf!(g, ID, LEAF_HASTE);
            abstract_monster::set_move_named(g, m, HASTE, Intent::Buff);
        } else if num < 45 {
            if !abstract_monster::last_two_moves(g, m, REVERBERATE) {
                cov_leaf!(g, ID, LEAF_LT45_REVERBERATE);
                set_reverberate(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT45_REROLL_AFTER_REVERBERATES);
                abstract_monster::get_move_random_range(g, m, 50, 99, site!("TimeEater#getMove"));
            }
        } else if num < 80 {
            if !abstract_monster::last_move(g, m, HEAD_SLAM) {
                cov_leaf!(g, ID, LEAF_LT80_HEAD_SLAM);
                set_head_slam(g, m);
            } else if rng!(
                g,
                AiRng.random_boolean_chance(0.66),
                site!("TimeEater#getMove")
            ) {
                cov_leaf!(g, ID, LEAF_LT80_BOOL_REVERBERATE_AFTER_SLAM);
                set_reverberate(g, m);
            } else {
                cov_leaf!(g, ID, LEAF_LT80_RIPPLE_AFTER_SLAM);
                set_ripple(g, m);
            }
        } else if !abstract_monster::last_move(g, m, RIPPLE) {
            cov_leaf!(g, ID, LEAF_GE80_RIPPLE);
            set_ripple(g, m);
        } else {
            cov_leaf!(g, ID, LEAF_GE80_REROLL_AFTER_RIPPLE);
            abstract_monster::get_move_random(g, m, 74, site!("TimeEater#getMove"));
        }
    }

    /// `die()` (:196-206): only while the room can be lost: the shake and rumble (display),
    /// `super.die()`, `onBossVictoryLogic()`; the unlocks and `onFinalBossVictoryLogic()` (the
    /// clock and achievements, J:monsters/AbstractMonster.java:1262-1278) are profile and display.
    fn die(g: &mut Game, m: MonRef) {
        if !g.room.cannot_lose {
            abstract_monster::die(g, m, true);
            abstract_monster::on_boss_victory_logic(g, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// A Time Eater combat at its first decision (the pre-battle actions have run).
    fn time_eater(ascension: i32) -> (Game, MonRef) {
        let mut spec = CombatSpec::ironclad_starter(17, EncounterId::TimeEater);
        spec.ascension = ascension;
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        (g, r)
    }

    /// Java-cited (J:monsters/beyond/TimeEater.java:60-95): BOSS, the A4/A9 values, the two
    /// DamageInfos, Time Warp at 0 after the pre-battle action.
    #[test]
    fn constructor_and_pre_battle() {
        for (asc, hp, dmg) in [(0, 456, (7, 26)), (4, 456, (8, 32)), (9, 480, (8, 32))] {
            let (g, r) = time_eater(asc);
            let mo = g.mons.get(r);
            assert_eq!(
                (mo.id, mo.ty, mo.c.max_hp),
                (ID, EnemyType::Boss, hp),
                "A{asc}"
            );
            assert_eq!((mo.damage[0].base, mo.damage[1].base), dmg);
            let f = TimeEater::f(&g, r);
            assert_eq!((f.reverb_dmg, f.head_slam_dmg), dmg);
            assert!(!f.used_haste && f.first_turn);
            let me = Creature::Monster(r);
            assert!(crate::creature::has_power(&g, me, PowerId::TimeWarp));
            let p = g.core(me).powers[0];
            assert_eq!(g.powers[p].amount, 0);
        }
    }

    /// :170-193: Haste once below half HP; the bands' last-move rules and the two rerolls.
    #[test]
    fn get_move_leaves() {
        let (mut g, m) = time_eater(0);
        g.mons.get_mut(m).move_history.clear();
        TimeEater::get_move(&mut g, m, 10);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!(
            (
                mv.next_move,
                mv.base_damage,
                mv.multiplier,
                mv.is_multi_damage
            ),
            (REVERBERATE, 7, 3, true)
        );
        TimeEater::get_move(&mut g, m, 10);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, REVERBERATE);
        // Two Reverberates last, below 45: one `aiRng.random(50, 99)` draw, then Head Slam or
        // Ripple.
        let counter = g.rng.ai.counter;
        TimeEater::get_move(&mut g, m, 10);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == HEAD_SLAM || mv == RIPPLE, "{mv}");
        g.mons.get_mut(m).move_history.clear();
        TimeEater::get_move(&mut g, m, 60);
        let mv = g.mons.get(m).move_.unwrap();
        assert_eq!((mv.next_move, mv.base_damage), (HEAD_SLAM, 26));
        // Head Slam last, below 80: `randomBoolean(0.66F)` once, Reverberate or Ripple.
        let counter = g.rng.ai.counter;
        TimeEater::get_move(&mut g, m, 60);
        assert_eq!(g.rng.ai.counter, counter + 1);
        let mv = g.mons.get(m).move_.unwrap().next_move;
        assert!(mv == REVERBERATE || mv == RIPPLE, "{mv}");
        g.mons.get_mut(m).move_history.clear();
        TimeEater::get_move(&mut g, m, 90);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, RIPPLE);
        let counter = g.rng.ai.counter;
        TimeEater::get_move(&mut g, m, 90);
        assert_eq!(g.rng.ai.counter, counter + 1);
        assert_ne!(g.mons.get(m).move_.unwrap().next_move, RIPPLE);
        // Below half HP: Haste, once.
        g.mons.get_mut(m).c.hp = 227;
        TimeEater::get_move(&mut g, m, 90);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, HASTE);
        assert!(TimeEater::f(&g, m).used_haste);
        g.mons.get_mut(m).move_history.clear();
        TimeEater::get_move(&mut g, m, 60);
        assert_eq!(g.mons.get(m).move_.unwrap().next_move, HEAD_SLAM);
    }

    /// :138-146 at A0: Haste queues the shout, RemoveDebuffs, the Shackled removal and a heal of
    /// `maxHealth / 2 - currentHealth` (here 228 - 100), then the RollMoveAction; the first
    /// turn's Talk comes first.
    #[test]
    fn haste_heals_to_half() {
        let (mut g, m) = time_eater(0);
        g.mons.get_mut(m).c.hp = 100;
        g.mons.get_mut(m).next_move = HASTE;
        let n = g.am.actions.len();
        TimeEater::take_turn(&mut g, m);
        let classes: Vec<&str> = g.am.actions.iter().skip(n).map(|a| a.class()).collect();
        assert_eq!(
            classes,
            [
                "actions.animations.TalkAction",
                "actions.animations.ShoutAction",
                "actions.unique.RemoveDebuffsAction",
                "actions.common.RemoveSpecificPowerAction",
                "actions.common.HealAction",
                "actions.common.RollMoveAction",
            ]
        );
        let heal = g.am.actions.iter().skip(n).nth(4).unwrap();
        assert_eq!(heal.base().unwrap().amount, 128);
        assert!(!TimeEater::f(&g, m).first_turn);
    }
}
