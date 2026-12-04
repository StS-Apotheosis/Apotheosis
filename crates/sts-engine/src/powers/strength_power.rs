//! Java: com/megacrit/cardcrawl/powers/StrengthPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerCtor, PowerRef};

/// `StrengthPower`.
pub struct StrengthPower;

/// The generated id the class registers under (`PowerId::Strength`).
pub const ID: PowerId = PowerId::Strength;

/// `new StrengthPower(owner, amount)` (:15-31).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    if p.amount >= 999 {
        p.amount = 999;
    }
    if p.amount <= -999 {
        p.amount = -999;
    }
    update_description_of(&mut p);
    p.can_go_negative = true;
    p
}

fn update_description_of(p: &mut Power) {
    // :77-86 the text is not modelled; `type` follows the sign of amount.
    if p.amount > 0 {
        p.ty = PowerType::Buff;
    } else {
        p.ty = PowerType::Debuff;
    }
}

impl PowerClass for StrengthPower {
    /// Ported in full (M0).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// [`PowerClass::ctor`]: `new StrengthPower(owner, amount)` for the burning elite's
    /// buff (J:rooms/MonsterRoomElite.java:31-37).
    fn ctor() -> Option<PowerCtor> {
        Some(PowerCtor(new))
    }

    /// `stackPower(stackAmount)` (:38-57). `this.amount += stackAmount` is a Java `int` sum that
    /// wraps before the ±999 clamp: ApplyPowerAction passes its own raw amount (Girya's and
    /// Du-Vu Doll's relic `counter`, which an edge spec draws from the whole `int` range, or a
    /// Transient's GainStrengthPower amount), not the clamped power's.
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        g.powers[p].amount = g.powers[p].amount.wrapping_add(stack_amount);
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        // JAXXED achievement: not modelled
        let pw = &mut g.powers[p];
        if pw.amount >= 999 {
            pw.amount = 999;
        }
        if pw.amount <= -999 {
            pw.amount = -999;
        }
    }

    /// `reducePower(reduceAmount)` (:59-74). It queues the removal by `NAME`, the localized name,
    /// which is "Strength" in English, the same string as the id.
    /// Its `this.amount -= reduceAmount` wraps before the clamp, as `stackPower`'s sum does.
    fn reduce_power(g: &mut Game, p: PowerRef, reduce_amount: i32) {
        g.powers[p].amount = g.powers[p].amount.wrapping_sub(reduce_amount);
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        let pw = &mut g.powers[p];
        if pw.amount >= 999 {
            pw.amount = 999;
        }
        if pw.amount <= -999 {
            pw.amount = -999;
        }
    }

    /// `updateDescription()` (:76-86).
    fn update_description(g: &mut Game, p: PowerRef) {
        update_description_of(&mut g.powers[p]);
    }

    /// `atDamageGive(damage, type)` (:88-91).
    fn at_damage_give(g: &Game, p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage + g.powers[p].amount as f32
        } else {
            damage
        }
    }
}
