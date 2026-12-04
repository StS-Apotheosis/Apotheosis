//! Java: com/megacrit/cardcrawl/powers/FlightPower.java (M5 track MC, with Byrd).
//!
//! Halves the damage the owner receives (not HP_LOSS or THORNS, in `atDamageFinalReceive`);
//! each damaging hit it survives costs one stack, and the last stack's removal grounds the Byrd
//! ("GROUNDED"). The stacks come back to `storedAmount` at the start of the owner's turn.

use crate::actions::Action;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `FlightPower`.
pub struct FlightPower;

/// The generated id the class registers under (`PowerId::Flight`).
pub const ID: PowerId = PowerId::Flight;

crate::java_fields! {
    /// J:powers/FlightPower.java:16
    pub struct Fields {
        stored_amount: i32 = "storedAmount",
    }
}

/// `new FlightPower(owner, amount)` (:18-27): the base BUFF at priority 50; `storedAmount` is
/// the amount.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    p.data = PowerData::Flight(Fields {
        stored_amount: amount,
    });
    // updateDescription, loadRegion: text and images only
    p.priority = 50;
    p
}

/// `calculateDamageTakenAmount(damage, type)` (:50-52): `damage / 2.0F` unless HP_LOSS or
/// THORNS.
fn calculate_damage_taken_amount(damage: f32, ty: DamageType) -> f32 {
    if ty != DamageType::HpLoss && ty != DamageType::Thorns {
        damage / 2.0
    } else {
        damage
    }
}

impl PowerClass for FlightPower {
    /// Everything it creates (ReducePowerAction, ChangeStateAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atStartOfTurn()` (:40-43): `amount` back to `storedAmount`.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        g.powers[p].amount = Self::f(g, p).stored_amount;
        // updateDescription: text
    }

    /// `atDamageFinalReceive(damage, type)` (:46-48).
    fn at_damage_final_receive(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        calculate_damage_taken_amount(damage, ty)
    }

    /// `onAttacked(info, damageAmount)` (:55-63): `willLive` halves the (already halved) damage
    /// again and compares it with the owner's HP as floats (`i2f`, `fcmpg`: NaN is not alive);
    /// a hit from a creature, not HP_LOSS or THORNS, that does damage and leaves the owner alive
    /// by that test queues `ReducePowerAction(owner, owner, "Flight", 1)` at the bottom.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) -> i32 {
        let owner = g.powers[p].owner;
        let will_live = calculate_damage_taken_amount(d as f32, info.ty) < g.core(owner).hp as f32;
        if info.owner.is_some()
            && info.ty != DamageType::HpLoss
            && info.ty != DamageType::Thorns
            && d > 0
            && will_live
        {
            // flash: cosmetic
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
        d
    }

    /// `onRemove()` (:66-68): `ChangeStateAction((AbstractMonster) owner, "GROUNDED")` at the
    /// bottom (the cast fails for a player owner, which no content makes).
    fn on_remove(g: &mut Game, p: PowerRef) {
        let Creature::Monster(m) = g.powers[p].owner else {
            unreachable!("FlightPower.onRemove casts its owner to AbstractMonster")
        };
        add_to_bottom(
            g,
            Action::ChangeState(ChangeStateAction::new(m, "GROUNDED")),
        );
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:30-32): sound
    //   updateDescription (:35-37): text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// J:powers/FlightPower.java:50-52: halved unless HP_LOSS or THORNS, in float.
    #[test]
    fn halves_but_not_hp_loss_or_thorns() {
        assert_eq!(calculate_damage_taken_amount(7.0, DamageType::Normal), 3.5);
        assert_eq!(calculate_damage_taken_amount(7.0, DamageType::HpLoss), 7.0);
        assert_eq!(calculate_damage_taken_amount(7.0, DamageType::Thorns), 7.0);
    }
}
