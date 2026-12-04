//! Java: com/megacrit/cardcrawl/powers/FlameBarrierPower.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `FlameBarrierPower`.
pub struct FlameBarrierPower;

/// The generated id the class registers under (`PowerId::FlameBarrier`).
pub const ID: PowerId = PowerId::FlameBarrier;

/// `new FlameBarrierPower(owner, thornsDamage)` (:21-28).
pub fn new(owner: Creature, thorns_damage: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = thorns_damage;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for FlameBarrierPower {
    /// Everything it creates (DamageAction, RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:31-39): the base body plus `updateDescription` (text).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        let pw = &mut g.powers[p];
        if pw.amount == -1 {
            // "does not stack" (logged)
        } else {
            // fontScale: cosmetic
            pw.amount += stack_amount;
            // updateDescription: text
        }
    }

    /// `onAttacked(info, damageAmount)` (:42-51): a damage source other than the owner, neither
    /// THORNS nor HP_LOSS, gets a THORNS hit of `amount` at the top of the queue. Returns
    /// `damageAmount` unchanged.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, damage_amount: i32) -> i32 {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        if let Some(attacker) = info.owner
            && info.ty != DamageType::Thorns
            && info.ty != DamageType::HpLoss
            && attacker != owner
        {
            // flash: cosmetic
            let thorns = DamageInfo::new(Some(owner), amount, DamageType::Thorns);
            let a = DamageAction::new(g, Some(attacker), DamageInfoRef::Owned(thorns));
            add_to_top(g, Action::Damage(a));
        }
        damage_amount
    }

    /// `atStartOfTurn()` (:54-56): the removal names the player, not `owner`.
    fn at_start_of_turn(g: &mut Game, _p: PowerRef) {
        let player = Some(Creature::Player);
        let a = RemoveSpecificPowerAction::by_id(player, player, ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:59-61): text
}
