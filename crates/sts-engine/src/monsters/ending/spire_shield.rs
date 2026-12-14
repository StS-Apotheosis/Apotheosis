//! Java: com/megacrit/cardcrawl/monsters/ending/SpireShield.java (A4-M).
//!
//! The left half of Act 4's elite, Shield and Spear. The A3 damage, the A8 HP and the A18
//! Artifact and Smash block are ported literally; A0 and A20 are verified by lockstep (the spec's
//! `ascension`). Its pre-battle Surrounded on the player turns on core's facing mechanic (Back
//! Attack, `monsters::abstract_monster::apply_back_attack`); its death turns the player to the
//! survivor and ends it. Bash's Focus branch (:76-77) needs orb slots: a player without them (every
//! class but the Defect: `player.orbs` is empty) fails the first test, so the `aiRng` draw
//! behind it is never made and the stream is the one it was.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{DamageType, EnemyType, Intent};
use crate::generated::ids::{MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{artifact_power, focus_power, strength_power, surrounded_power};
use crate::{rng, site};

/// `SpireShield`.
pub struct SpireShield;

/// The generated id the class registers under (`MonsterId::SpireShield`).
pub const ID: MonsterId = MonsterId::SpireShield;

crate::java_fields! {
    /// J:monsters/ending/SpireShield.java:29
    pub struct Fields {
        move_count: i32 = "moveCount",
    }
}

/// `BASH` (:30).
pub const BASH: i8 = 1;
/// `FORTIFY` (:31).
pub const FORTIFY: i8 = 2;
/// `SMASH` (:32).
pub const SMASH: i8 = 3;

/// `FORTIFY_BLOCK` (:34): the Block Fortify gives every monster of the room.
const FORTIFY_BLOCK: i32 = 30;

const LEAF_C0_BOOL_FORTIFY: usize = 0;
const LEAF_C0_BASH: usize = 1;
const LEAF_C1_BASH: usize = 2;
const LEAF_C1_FORTIFY_AFTER_BASH: usize = 3;
const LEAF_C2_SMASH: usize = 4;

/// `new SpireShield()` (:36-56); the monster joins the current group. `super(…, 110, …, offsetX
/// -1000.0F, offsetY 15.0F)`; ELITE; the idle track's `MathUtils.random()` time and the mix are
/// cosmetic; one `monsterHpRng` draw (`setHp(125)` from A8, else `setHp(110)`: `setHp(hp, hp)`,
/// a draw either way); the two NORMAL DamageInfos, 14 and 38 from A3, else 12 and 34.
pub fn new(g: &mut Game) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialiser (:29) runs after `super(...)`: `moveCount = 0`.
    let ai = MonsterAi::SpireShield(Fields { move_count: 0 });
    g.mons.push_new(r, ID, 110, -1000.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // loadAnimation, setAnimation, e.setTime(e.getEndTime() * MathUtils.random()), setMix:
    // cosmetic
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 125, 125);
    } else {
        abstract_monster::set_hp(g, r, 110, 110);
    }
    let (bash, smash) = if g.ascension_level >= 3 {
        (14, 38)
    } else {
        (12, 34)
    };
    let me = Creature::Monster(r);
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::new(Some(me), bash, DamageType::Normal));
    mo.damage
        .push(DamageInfo::new(Some(me), smash, DamageType::Normal));
    r
}

/// `setMove(2, DEFEND)`.
fn set_fortify(g: &mut Game, m: MonRef) {
    abstract_monster::set_move_named(g, m, FORTIFY, Intent::Defend);
}

/// `setMove(1, ATTACK_DEBUFF, damage.get(0).base)`.
fn set_bash(g: &mut Game, m: MonRef) {
    let dmg = g.mons.get(m).damage[0].base;
    abstract_monster::set_move_dmg(g, m, BASH, Intent::AttackDebuff, dmg);
}

impl MonsterClass for SpireShield {
    /// Everything the class creates (SurroundedPower, ArtifactPower, StrengthPower, the
    /// ApplyPowerAction, ChangeStateAction, DamageAction, GainBlockAction,
    /// RemoveSpecificPowerAction, RollMoveAction and the Wait placeholders) is ported, and so is
    /// FocusPower, which only a player with orb slots can get (`take_turn`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] =
        &[("BASH", BASH), ("FORTIFY", FORTIFY), ("SMASH", SMASH)];

    /// The A0 `getMove` leaves, in source order (:103-124), by `moveCount % 3`: 0 is
    /// `aiRng.randomBoolean()`, Fortify or Bash; 1 is Bash unless Bash was the last move, then
    /// Fortify; 2 is Smash.
    const AI_LEAVES: &'static [&'static str] = &[
        "c0_bool_fortify",
        "c0_bash",
        "c1_bash",
        "c1_fortify_after_bash",
        "c2_smash",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (one `randomBoolean()` at `moveCount % 3 == 0`, `lastMove`); it raises `moveCount`
    /// on every path. `takeTurn` changes no field it reads and always queues the roll; BASH's
    /// own `aiRng.randomBoolean()` (a player with orb slots) picks the debuff, not a move: the
    /// default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:59-66): `ApplyPowerAction(player, this, new
    /// SurroundedPower(player))` and `ApplyPowerAction(this, this, new ArtifactPower(this, n))`
    /// with n = 2 from A18, else 1 (the three-argument form: stack amount = the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = surrounded_power::new(Creature::Player);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
        let n = if g.ascension_level >= 18 { 2 } else { 1 };
        let p = artifact_power::new(me, n);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:69-100). BASH: the "ATTACK" state, a Wait, `damage.get(0)`, then, for a
    /// player with orb slots (`!player.orbs.isEmpty()`, the list and not `hasOrb()`) and on
    /// `aiRng.randomBoolean()`, Focus -1 on the player, else Strength -1 (stack -1 either way;
    /// without slots the first test is false and the boolean is never drawn). FORTIFY: 30 Block on every monster of the
    /// room, in list order (dead ones too: the action skips them). SMASH: the "OLD_ATTACK" state,
    /// a Wait, `damage.get(1)`, then Block on itself: 99 from A18, else `damage.get(1).output`
    /// read now. Then the RollMoveAction.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BASH => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                // WaitAction(0.35F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                // :76-80
                if !g.player.orbs.is_empty()
                    && rng!(g, AiRng.random_boolean(), site!("SpireShield#takeTurn"))
                {
                    let p = focus_power::new(Creature::Player, -1);
                    let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, -1);
                    add_to_bottom(g, Action::ApplyPower(a));
                } else {
                    let p = strength_power::new(Creature::Player, -1);
                    let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, -1);
                    add_to_bottom(g, Action::ApplyPower(a));
                }
            }
            FORTIFY => {
                let mut i = 0;
                while let Some(o) = g.mons.ref_at(i) {
                    let cme_len = g.mons.list.len();
                    i += 1;
                    let a =
                        GainBlockAction::new(Some(Creature::Monster(o)), Some(me), FORTIFY_BLOCK);
                    add_to_bottom(g, Action::GainBlock(a));
                    crate::cme_guard!(cme_len, g.mons.list.len(), i);
                }
            }
            SMASH => {
                add_to_bottom(
                    g,
                    Action::ChangeState(ChangeStateAction::new(m, "OLD_ATTACK")),
                );
                // WaitAction(0.5F): FAST_MODE clamps it
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let block = if g.ascension_level >= 18 {
                    99
                } else {
                    g.mons.get(m).damage[1].output
                };
                add_to_bottom(
                    g,
                    Action::GainBlock(GainBlockAction::new(Some(me), Some(me), block)),
                );
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:103-124): by `moveCount % 3` (module docs), then `moveCount++`.
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        match Self::f(g, m).move_count % 3 {
            0 => {
                if rng!(g, AiRng.random_boolean(), site!("SpireShield#getMove")) {
                    cov_leaf!(g, ID, LEAF_C0_BOOL_FORTIFY);
                    set_fortify(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_C0_BASH);
                    set_bash(g, m);
                }
            }
            1 => {
                if !abstract_monster::last_move(g, m, BASH) {
                    cov_leaf!(g, ID, LEAF_C1_BASH);
                    set_bash(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_C1_FORTIFY_AFTER_BASH);
                    set_fortify(g, m);
                }
            }
            _ => {
                cov_leaf!(g, ID, LEAF_C2_SMASH);
                let dmg = g.mons.get(m).damage[1].base;
                abstract_monster::set_move_dmg(g, m, SMASH, Intent::AttackDefend, dmg);
            }
        }
        Self::f_mut(g, m).move_count += 1;
    }

    /// `changeState(key)` (:127-137): "OLD_ATTACK" and "ATTACK" play animations only.
    fn change_state(_g: &mut Game, _m: MonRef, _state_name: &'static str) {}

    /// `damage(info)` (:140-146): `super.damage(info)`, then the "Hit" animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
    }

    /// `die()` (:149-164): `super.die()`, then for every monster of the room neither dead nor
    /// dying (the Spear), in list order: a Surrounded player turns to face it
    /// (`flipHorizontal = m.drawX < player.drawX`) and loses Surrounded
    /// (`RemoveSpecificPowerAction(player, player, "Surrounded")` at the bottom), and its Back
    /// Attack comes off (`RemoveSpecificPowerAction(m, m, "BackAttack")`).
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
        survivor_faces_the_player(g);
    }
}

/// The tail of `die()` (:152-163; Spire Spear's is the same loop, in its own file): an
/// enhanced-for over the room's monsters whose body only queues and sets the player's facing.
fn survivor_faces_the_player(g: &mut Game) {
    let mut i = 0;
    while let Some(o) = g.mons.ref_at(i) {
        let cme_len = g.mons.list.len();
        i += 1;
        let (dead, dying, draw_x) = {
            let c = &g.mons.get(o).c;
            (c.is_dead, c.is_dying, c.draw_x)
        };
        if !dead && !dying {
            if has_power(g, Creature::Player, PowerId::Surrounded) {
                g.player.c.flip_horizontal = draw_x < g.player.c.draw_x;
                let a = RemoveSpecificPowerAction::by_id(
                    Some(Creature::Player),
                    Some(Creature::Player),
                    PowerId::Surrounded,
                );
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            }
            let mo = Creature::Monster(o);
            if has_power(g, mo, PowerId::BackAttack) {
                let a = RemoveSpecificPowerAction::by_id(Some(mo), Some(mo), PowerId::BackAttack);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            }
        }
        crate::cme_guard!(cme_len, g.mons.list.len(), i);
    }
}
