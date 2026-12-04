//! Java: com/megacrit/cardcrawl/powers/LockOnPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `LockOnPower`.
pub struct LockOnPower;

/// The generated id the class registers under (`PowerId::Lockon`).
pub const ID: PowerId = PowerId::Lockon;

/// `new LockOnPower(owner, amount)` (:17-26).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and image
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p
}

impl PowerClass for LockOnPower {
    /// Ported in full (the multi-character port's S10 orb unit). The half again of orb damage is
    /// core's (`orbs::apply_lock_on`, `DamageInfo.createDamageMatrix`'s orb form), which read
    /// the power by id.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfRound()` (:29-35).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        if g.powers[p].amount == 0 {
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:38-46): text
}
