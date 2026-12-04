//! Java: com/megacrit/cardcrawl/powers/DoubleDamagePower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `DoubleDamagePower`.
pub struct DoubleDamagePower;

/// The generated id the class registers under (`PowerId::DoubleDamage`).
pub const ID: PowerId = PowerId::DoubleDamage;

crate::java_fields! {
    /// J:powers/DoubleDamagePower.java:15
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new DoubleDamagePower(owner, amount, isSourceMonster)` (:17-28).
pub fn new(owner: Creature, amount: i32, is_source_monster: bool) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.data = PowerData::DoubleDamage(Fields {
        just_applied: is_source_monster,
    });
    p.ty = PowerType::Buff;
    p.is_turn_based = true;
    p.priority = 6;
    p
}

impl PowerClass for DoubleDamagePower {
    /// Everything it creates (RemoveSpecificPowerAction, ReducePowerAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfRound()` (:31-41).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        // :32
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
        } else {
            let owner = g.powers[p].owner;
            if g.powers[p].amount == 0 {
                // :36
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            } else {
                // :38
                let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
                add_to_bottom(g, Action::ReducePower(a));
            }
        }
    }

    /// `atDamageGive(damage, type)` (:53-55).
    fn at_damage_give(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        // :54: `damage * 2.0F`
        if ty == DamageType::Normal {
            damage * 2.0
        } else {
            damage
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:44-50): text
}
