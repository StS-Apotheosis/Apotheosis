//! Java: com/megacrit/cardcrawl/monsters/exordium/JawWorm.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::sfx_action::SfxAction;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::strength_power;
use crate::rng;
use crate::site;

/// `JawWorm`.
pub struct JawWorm;

/// The generated id the class registers under (`MonsterId::JawWorm`).
pub const ID: MonsterId = MonsterId::JawWorm;

crate::java_fields! {
    /// J:monsters/exordium/JawWorm.java:36-45
    pub struct Fields {
        bellow_block: i32 = "bellowBlock",
        chomp_dmg: i32 = "chompDmg",
        thrash_dmg: i32 = "thrashDmg",
        thrash_block: i32 = "thrashBlock",
        bellow_str: i32 = "bellowStr",
        first_move: bool = "firstMove",
        hard_mode: bool = "hardMode",
    }
}

const CHOMP: i8 = 1;
const BELLOW: i8 = 2;
const THRASH: i8 = 3;

/// `new JawWorm(x, y, hard)` (:51-86); the monster joins the current group.
pub fn new(g: &mut Game, x: f32, _y: f32, hard: bool) -> MonRef {
    let r = g.mons.alloc_ref();
    let placeholder = MonsterAi::JawWorm(Fields {
        bellow_block: 0,
        chomp_dmg: 0,
        thrash_dmg: 0,
        thrash_block: 0,
        bellow_str: 0,
        first_move: true,
        hard_mode: hard,
    });
    g.mons.push_new(r, ID, 44, x, placeholder);
    let first_move = !hard;
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 42, 46);
    } else {
        abstract_monster::set_hp(g, r, 40, 44);
    }
    let (bellow_str, bellow_block, chomp_dmg, thrash_dmg, thrash_block) = if g.ascension_level >= 17
    {
        (5, 9, 12, 7, 5)
    } else if g.ascension_level >= 2 {
        (4, 6, 12, 7, 5)
    } else {
        (3, 6, 11, 7, 5)
    };
    let mo = g.mons.get_mut(r);
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), chomp_dmg));
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), thrash_dmg));
    mo.ai = MonsterAi::JawWorm(Fields {
        bellow_block,
        chomp_dmg,
        thrash_dmg,
        thrash_block,
        bellow_str,
        first_move,
        hard_mode: hard,
    });
    // loadAnimation, MathUtils.random() animation time: cosmetic
    r
}

impl MonsterClass for JawWorm {
    /// Ported in full (M0).
    const PORTED: bool = true;
    type Fields = Fields;
    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a move
    /// (inner `randomBoolean(chance)` draws, `lastMove`/`lastTwoMoves`), and `takeTurn` changes no
    /// field it reads and always queues the roll: the default `script_after`.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:88-94).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let f = Self::f(g, m).clone();
        if f.hard_mode {
            let me = Creature::Monster(m);
            let p = strength_power::new(me, f.bellow_str);
            let a = ApplyPowerAction::new(g, Some(me), Some(me), p, f.bellow_str);
            add_to_bottom(g, Action::ApplyPower(a));
            let b = GainBlockAction::new(Some(me), Some(me), f.bellow_block);
            add_to_bottom(g, Action::GainBlock(b));
        }
    }

    /// `takeTurn()` (:96-120).
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let f = Self::f(g, m).clone();
        match g.mons.get(m).next_move {
            CHOMP => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::SetAnimation));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            BELLOW => {
                // state.setAnimation: cosmetic
                add_to_bottom(g, Action::Sfx(SfxAction::new()));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::ShakeScreen));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let p = strength_power::new(me, f.bellow_str);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, f.bellow_str);
                add_to_bottom(g, Action::ApplyPower(a));
                let b = GainBlockAction::new(Some(me), Some(me), f.bellow_block);
                add_to_bottom(g, Action::GainBlock(b));
            }
            THRASH => {
                add_to_bottom(g, Action::cosmetic(CosmeticClass::AnimateHop));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 1 },
                );
                add_to_bottom(g, Action::Damage(a));
                let b = GainBlockAction::new(Some(me), Some(me), f.thrash_block);
                add_to_bottom(g, Action::GainBlock(b));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:128-164).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let f = Self::f(g, m).clone();
        let chomp_base = g.mons.get(m).damage[0].base;
        let thrash_base = g.mons.get(m).damage[1].base;
        if f.first_move {
            Self::f_mut(g, m).first_move = false;
            abstract_monster::set_move_dmg(g, m, CHOMP, Intent::Attack, chomp_base);
        } else if num < 25 {
            if abstract_monster::last_move(g, m, CHOMP) {
                if rng!(
                    g,
                    AiRng.random_boolean_chance(0.5625),
                    site!("JawWorm#getMove")
                ) {
                    abstract_monster::set_move_named(g, m, BELLOW, Intent::DefendBuff);
                } else {
                    abstract_monster::set_move_dmg(g, m, THRASH, Intent::AttackDefend, thrash_base);
                }
            } else {
                abstract_monster::set_move_dmg(g, m, CHOMP, Intent::Attack, chomp_base);
            }
        } else if num < 55 {
            if abstract_monster::last_two_moves(g, m, THRASH) {
                if rng!(
                    g,
                    AiRng.random_boolean_chance(0.357),
                    site!("JawWorm#getMove")
                ) {
                    abstract_monster::set_move_dmg(g, m, CHOMP, Intent::Attack, chomp_base);
                } else {
                    abstract_monster::set_move_named(g, m, BELLOW, Intent::DefendBuff);
                }
            } else {
                abstract_monster::set_move_dmg(g, m, THRASH, Intent::AttackDefend, thrash_base);
            }
        } else if abstract_monster::last_move(g, m, BELLOW) {
            if rng!(
                g,
                AiRng.random_boolean_chance(0.416),
                site!("JawWorm#getMove")
            ) {
                abstract_monster::set_move_dmg(g, m, CHOMP, Intent::Attack, chomp_base);
            } else {
                abstract_monster::set_move_dmg(g, m, THRASH, Intent::AttackDefend, thrash_base);
            }
        } else {
            abstract_monster::set_move_named(g, m, BELLOW, Intent::DefendBuff);
        }
    }
}
