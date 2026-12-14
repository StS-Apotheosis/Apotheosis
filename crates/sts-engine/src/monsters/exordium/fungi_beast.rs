//! Java: com/megacrit/cardcrawl/monsters/exordium/FungiBeast.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cov_leaf;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::Intent;
use crate::generated::ids::MonsterId;
use crate::monsters::{MonRef, MonsterAi, MonsterClass, abstract_monster};
use crate::powers::{spore_cloud_power, strength_power};

/// `FungiBeast`.
pub struct FungiBeast;

/// The generated id the class registers under (`MonsterId::FungiBeast`).
pub const ID: MonsterId = MonsterId::FungiBeast;

crate::java_fields! {
    /// J:monsters/exordium/FungiBeast.java:34-35
    pub struct Fields {
        bite_damage: i32 = "biteDamage",
        str_amt: i32 = "strAmt",
    }
}

/// `BITE` (:39).
pub const BITE: i8 = 1;
/// `GROW` (:40).
pub const GROW: i8 = 2;

/// `new FungiBeast(x, y)` (:43-64); the monster joins the current group. One `monsterHpRng` draw
/// (`setHp`); `strAmt` 3 and `biteDamage` 6 at A0.
pub fn new(g: &mut Game, x: f32, _y: f32) -> MonRef {
    let r = g.mons.alloc_ref();
    let placeholder = MonsterAi::FungiBeast(Fields {
        bite_damage: 0,
        str_amt: 0,
    });
    g.mons.push_new(r, ID, 28, x, placeholder);
    if g.ascension_level >= 7 {
        abstract_monster::set_hp(g, r, 24, 28);
    } else {
        abstract_monster::set_hp(g, r, 22, 28);
    }
    let (str_amt, bite_damage) = if g.ascension_level >= 2 {
        (4, 6)
    } else {
        (3, 6)
    };
    // loadAnimation, MathUtils.random() animation time and time scale: cosmetic
    let mo = g.mons.get_mut(r);
    mo.ai = MonsterAi::FungiBeast(Fields {
        bite_damage,
        str_amt,
    });
    mo.damage
        .push(DamageInfo::normal(Some(Creature::Monster(r)), bite_damage));
    r
}

impl MonsterClass for FungiBeast {
    /// Everything the class creates is ported (Spore
    /// Cloud and the Vulnerable it applies, Strength, `ChangeStateAction`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The class's move constants by Java name (a test checks them against
    /// `generated::monsters::MOVES`).
    const MOVE_CONSTS: &'static [(&'static str, i8)] = &[("BITE", BITE), ("GROW", GROW)];

    /// The A0 getMove leaves `cov_leaf!` indexes (M1 plan Decision 16), `getMove` :93-103 in order.
    const AI_LEAVES: &'static [&'static str] = &[
        "lt60_after_two_bites_grow",
        "lt60_bite",
        "ge60_after_grow_bite",
        "ge60_grow",
    ];

    /// Audited (`crate::move_dist`, "Auditing a class"): `getMove` is the only place that sets a
    /// move (no inner draw; `lastMove`/`lastTwoMoves`); `takeTurn` changes no field and always
    /// queues the roll: the default `script_after`. Spore Cloud acts on death and sets no move.
    const MOVE_DIST_AUDITED: bool = true;

    /// `usePreBattleAction()` (:66-69): `ApplyPowerAction(this, this, new SporeCloudPower(this,
    /// 2))`, the three-argument form (stack amount = the power's amount).
    fn use_pre_battle_action(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        let p = spore_cloud_power::new(me, 2);
        let stack = p.amount;
        let a = ApplyPowerAction::new(g, Some(me), Some(me), p, stack);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `takeTurn()` (:71-89): BITE = `ChangeState("ATTACK")`, a Wait, `DamageAction(damage[0])`;
    /// GROW = Strength `strAmt` on itself. Then `RollMoveAction`.
    fn take_turn(g: &mut Game, m: MonRef) {
        let me = Creature::Monster(m);
        match g.mons.get(m).next_move {
            BITE => {
                add_to_bottom(g, Action::ChangeState(ChangeStateAction::new(m, "ATTACK")));
                add_to_bottom(g, Action::cosmetic(CosmeticClass::Wait));
                let a = DamageAction::new(
                    g,
                    Some(Creature::Player),
                    DamageInfoRef::MonsterMove { m, idx: 0 },
                );
                add_to_bottom(g, Action::Damage(a));
            }
            GROW => {
                let amount = if g.ascension_level >= 17 {
                    Self::f(g, m).str_amt + 1
                } else {
                    Self::f(g, m).str_amt
                };
                let p = strength_power::new(me, amount);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), p, amount);
                add_to_bottom(g, Action::ApplyPower(a));
            }
            _ => {}
        }
        add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
    }

    /// `getMove(num)` (:91-104).
    fn get_move(g: &mut Game, m: MonRef, num: i32) {
        let bite = g.mons.get(m).damage[0].base;
        if num < 60 {
            if abstract_monster::last_two_moves(g, m, BITE) {
                cov_leaf!(g, ID, 0);
                abstract_monster::set_move_named(g, m, GROW, Intent::Buff);
            } else {
                cov_leaf!(g, ID, 1);
                abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
            }
        } else if abstract_monster::last_move(g, m, GROW) {
            cov_leaf!(g, ID, 2);
            abstract_monster::set_move_dmg(g, m, BITE, Intent::Attack, bite);
        } else {
            cov_leaf!(g, ID, 3);
            abstract_monster::set_move_named(g, m, GROW, Intent::Buff);
        }
    }

    /// `changeState(key)` (:106-113): only animations (`"ATTACK"`), so no logic.
    fn change_state(_g: &mut Game, _m: MonRef, _key: &'static str) {}

    /// `damage(info)` (:115-122): `super.damage(info)`, then a hit animation (cosmetic).
    fn damage(g: &mut Game, m: MonRef, info: &mut DamageInfo) {
        abstract_monster::damage(g, m, info);
        // info.owner != null && type != THORNS && output > 0: state.setAnimation("Hit"): cosmetic
    }
}
