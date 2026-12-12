//! Java: com/megacrit/cardcrawl/monsters/exordium/Lagavulin.java
//!
//! A0 and the A3/A8/A18 branches are verified by lockstep at every level (the spec's `ascension`,
//! since 2026-10-01).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::common::set_move_action::SetMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, EnemyType, Intent};
use crate::generated::ids::{MonsterId, PowerId};
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{dexterity_power, metallicize_power, strength_power};

/// `Lagavulin`.
pub struct Lagavulin;

/// The generated id the class registers under (`MonsterId::Lagavulin`).
pub const ID: MonsterId = MonsterId::Lagavulin;

crate::java_fields! {
    /// J:monsters/exordium/Lagavulin.java:49-56
    pub struct Fields {
        attack_dmg: i32 = "attackDmg",
        debuff: i32 = "debuff",
        is_out: bool = "isOut",
        asleep: bool = "asleep",
        is_out_triggered: bool = "isOutTriggered",
        idle_count: i32 = "idleCount",
        debuff_turn_count: i32 = "debuffTurnCount",
    }
}

/// `DEBUFF` (:39).
pub const DEBUFF: i8 = 1;
/// `STRONG_ATK` (:40).
pub const STRONG_ATK: i8 = 3;
/// `OPEN` (:41).
pub const OPEN: i8 = 4;
/// `IDLE` (:42).
pub const IDLE: i8 = 5;
/// `OPEN_NATURAL` (:43).
pub const OPEN_NATURAL: i8 = 6;

const LEAF_DEBUFF_AFTER_TWO_ATTACKS: usize = 0;
const LEAF_ATTACK: usize = 1;
const LEAF_DEBUFF_TURN_COUNT: usize = 2;
const LEAF_SLEEP: usize = 3;

/// `ARMOR_AMT` (:48): the sleeping block and Metallicize.
const ARMOR_AMT: i32 = 8;

/// `new Lagavulin(setAsleep)` (:58-97); the monster joins the current group.
pub fn new(g: &mut Game, set_asleep: bool) -> MonRef {
    let r = g.mons.alloc_ref();
    // The field initialisers (:49-56) run after `super(...)`, before the body: `isOut = false`,
    // `isOutTriggered = false`, `idleCount = 0`, `debuffTurnCount = 0`; `attackDmg`, `debuff`
    // and `asleep` have none.
    let ai = MonsterAi::Lagavulin(Fields {
        attack_dmg: 0,
        debuff: 0,
        is_out: false,
        asleep: false,
        is_out_triggered: false,
        idle_count: 0,
        debuff_turn_count: 0,
    });
    // super(NAME, "Lagavulin", 111, 0.0F, -25.0F, 320.0F, 220.0F, null, 0.0F, 20.0F)
    g.mons.push_new(r, ID, 111, 0.0, ai);
    g.mons.get_mut(r).ty = EnemyType::Elite;
    // dialogX: display
    if g.ascension_level >= 8 {
        abstract_monster::set_hp(g, r, 112, 115);
    } else {
        abstract_monster::set_hp(g, r, 109, 111);
    }
    let attack_dmg = if g.ascension_level >= 3 { 20 } else { 18 };
    let debuff = if g.ascension_level >= 18 { -2 } else { -1 };
    let f = Lagavulin::f_mut(g, r);
    f.attack_dmg = attack_dmg;
    f.debuff = debuff;
    g.mons
        .get_mut(r)
        .damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), attack_dmg));
    let f = Lagavulin::f_mut(g, r);
    f.asleep = set_asleep;
    // loadAnimation: cosmetic
    if !f.asleep {
        f.is_out = true;
        f.is_out_triggered = true;
        // "Idle_2" animation, updateHitbox: display
    }
    // the animation mixes and MathUtils.random() start time: cosmetic
    r
}

fn set_debuff(g: &mut Game, m: MonRef) {
    // setMove(DEBUFF_NAME, 1, STRONG_DEBUFF): the name is display text.
    abstract_monster::set_move_named(g, m, DEBUFF, Intent::StrongDebuff);
}

fn set_strong_attack(g: &mut Game, m: MonRef) {
    let base = g.mons.get(m).damage[0].base;
    abstract_monster::set_move_dmg(g, m, STRONG_ATK, Intent::Attack, base);
}

impl MonsterClass for Lagavulin {
    /// Everything the class creates (DexterityPower, MetallicizePower, StrengthPower,
    /// GainBlockAction, ApplyPowerAction, ChangeStateAction, DamageAction, ReducePowerAction,
    /// SetMoveAction, RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (checked against
    /// `generated::monsters::MOVES` by a test).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[
        ("DEBUFF", DEBUFF),
        ("STRONG_ATK", STRONG_ATK),
        ("OPEN", OPEN),
        ("IDLE", IDLE),
        ("OPEN_NATURAL", OPEN_NATURAL),
    ];

    /// The A0 `getMove` leaves, in source order (:209-222). The first needs the last two moves
    /// set to be STRONG_ATK with fewer than two of them executed since the last DEBUFF (a move
    /// overwritten or a turn skipped), which nothing in scope does: expect it never hit.
    const AI_LEAVES: &'static [&'static str] = &[
        "out_debuff_after_two_attacks",
        "out_attack",
        "out_debuff_after_two_debuff_turns",
        "asleep_idle",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` draws nothing and reads `isOut`,
    /// `debuffTurnCount` and `lastTwoMoves`; `takeTurn` moves the counters, and its IDLE sets a
    /// move itself (IDLE and a roll, or STRONG_ATK by a `SetMoveAction` on the third):
    /// [`Lagavulin::script_after`]. The triggers are public: the first hit that costs HP
    /// (`damage`: OPEN with its intent at once) and the awake variant's pre-battle DEBUFF.
    const MOVE_DIST_AUDITED: bool = true;

    /// Not Java (`crate::move_dist`): what `takeTurn()` (:114-170) changes for the script, and
    /// its own sets. DEBUFF: `debuffTurnCount = 0`. STRONG_ATK: `debuffTurnCount++`. OPEN: no
    /// change (`isOut` is set by the `ChangeStateAction` the waking hit queued, which has run by
    /// any decision). IDLE: `idleCount++`; the third wakes it (`isOutTriggered`, `isOut` by its
    /// `ChangeStateAction`) and sets STRONG_ATK without a roll; the first two set IDLE and roll.
    /// OPEN_NATURAL (set by nothing in the jar): as written.
    fn script_after(g: &mut Game, m: MonRef, a: &crate::monsters::EnemyMoveInfo) {
        match a.next_move {
            DEBUFF => Self::f_mut(g, m).debuff_turn_count = 0,
            STRONG_ATK => Self::f_mut(g, m).debuff_turn_count += 1,
            OPEN => {}
            IDLE => {
                let f = Self::f_mut(g, m);
                f.idle_count += 1;
                if f.idle_count >= 3 {
                    f.is_out_triggered = true;
                    f.is_out = true;
                    set_strong_attack(g, m);
                    return;
                }
                abstract_monster::set_move_named(g, m, IDLE, Intent::Sleep);
            }
            OPEN_NATURAL => {
                let f = Self::f_mut(g, m);
                f.is_out = true;
                f.is_out_triggered = true;
                set_strong_attack(g, m);
            }
            _ => {}
        }
        crate::move_dist::then_roll(g, m);
    }

    /// `usePreBattleAction()` (:100-111): asleep, 8 block and 8 Metallicize; awake (the
    /// "Lagavulin Event" encounter), DEBUFF replaces the move `init()` rolled. The music calls
    /// are audio.
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        if Self::f(g, m).asleep {
            add_to_bottom(
                g,
                Action::GainBlock(GainBlockAction::new(Some(me), Some(me), ARMOR_AMT)),
            );
            let p = metallicize_power::new(me, ARMOR_AMT);
            let a = ApplyPowerAction::new(g, Some(me), Some(me), p, ARMOR_AMT);
            add_to_bottom(g, Action::ApplyPower(a));
        } else {
            set_debuff(g, m);
        }
    }

    /// `takeTurn()` (:114-170). There is no common tail: each case queues its own
    /// `RollMoveAction` (DEBUFF falls through into `case 2: default: break`).
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            DEBUFF => {
                Self::f_mut(g, m).debuff_turn_count = 0;
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "DEBUFF")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let debuff = Self::f(g, m).debuff;
                let p = dexterity_power::new(Creature::Player, debuff);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, debuff);
                add_to_bottom(g, Action::ApplyPower(a));
                let p = strength_power::new(Creature::Player, debuff);
                let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(me), p, debuff);
                add_to_bottom(g, Action::ApplyPower(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            STRONG_ATK => {
                let f = Self::f_mut(g, m);
                f.debuff_turn_count += 1;
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            OPEN => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::TextAboveCreature));
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            IDLE => {
                let f = Self::f_mut(g, m);
                f.idle_count += 1;
                let idle_count = f.idle_count;
                if idle_count >= 3 {
                    // logger.info: logging
                    Self::f_mut(g, m).is_out_triggered = true;
                    add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "OPEN")));
                    // :137 no RollMoveAction: the SetMoveAction sets STRONG_ATK.
                    let base = g.mons.get(m).damage[0].base;
                    let a = SetMoveAction::new_dmg(m, STRONG_ATK, Intent::Attack, base);
                    add_to_bottom(g, Action::SetMove(a));
                } else {
                    abstract_monster::set_move_named(g, m, IDLE, Intent::Sleep);
                }
                match idle_count {
                    1 | 2 => {
                        add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
                        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
                    }
                    _ => {}
                }
            }
            // No code sets OPEN_NATURAL (the third IDLE's SetMoveAction sets STRONG_ATK): dead in
            // the jar, ported as written.
            OPEN_NATURAL => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "OPEN")));
                set_strong_attack(g, m);
                abstract_monster::create_intent(g, m);
                Self::f_mut(g, m).is_out_triggered = true;
                add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
            }
            _ => {}
        }
    }

    /// `changeState(stateName)` (:173-191): "ATTACK" and "DEBUFF" are animations; "OPEN" (unless
    /// dying) wakes it: `isOut`, a TalkAction and the 8 Metallicize reduced by id, at the bottom.
    /// The hitbox, music and animations are display and audio.
    fn change_state(g: &mut Game, m: MonRef, state_name: &'static str) {
        let me = Creature::Monster(m);
        if state_name == "ATTACK" || state_name == "DEBUFF" {
            // setAnimation/addAnimation: cosmetic
        } else if state_name == "OPEN" && !g.mons.get(m).c.is_dying {
            Self::f_mut(g, m).is_out = true;
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Talk));
            let a = ReducePowerAction::by_id(Some(me), Some(me), PowerId::Metallicize, ARMOR_AMT);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    /// `damage(info)` (:194-206): the first hit that changes its HP while asleep stuns it (OPEN
    /// with STUN, `createIntent`) and queues the wake-up at the bottom. The "Hit" animation is
    /// cosmetic.
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        let previous_health = g.mons.get(m).c.hp;
        abstract_monster::damage(g, m, info);
        if g.mons.get(m).c.hp != previous_health && !Self::f(g, m).is_out_triggered {
            abstract_monster::set_move_named(g, m, OPEN, Intent::Stun);
            abstract_monster::create_intent(g, m);
            Self::f_mut(g, m).is_out_triggered = true;
            add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "OPEN")));
        } else if Self::f(g, m).is_out_triggered
            && info.owner.is_some()
            && info.ty != DamageType::Thorns
            && info.output > 0
        {
            // "Hit" animation: cosmetic
        }
    }

    /// `getMove(num)` (:209-223).
    fn get_move(g: &mut Game, m: MonRef, _num: i32) {
        let f = Self::f(g, m);
        if f.is_out {
            if f.debuff_turn_count < 2 {
                if abstract_monster::last_two_moves(g, m, STRONG_ATK) {
                    cov_leaf!(g, ID, LEAF_DEBUFF_AFTER_TWO_ATTACKS);
                    set_debuff(g, m);
                } else {
                    cov_leaf!(g, ID, LEAF_ATTACK);
                    set_strong_attack(g, m);
                }
            } else {
                cov_leaf!(g, ID, LEAF_DEBUFF_TURN_COUNT);
                set_debuff(g, m);
            }
        } else {
            cov_leaf!(g, ID, LEAF_SLEEP);
            abstract_monster::set_move_named(g, m, IDLE, Intent::Sleep);
        }
    }

    /// `die()` (:226-230): `super.die()`; the ambiance and music are audio.
    fn die(g: &mut Game, m: MonRef) {
        abstract_monster::die(g, m, true);
    }
}
