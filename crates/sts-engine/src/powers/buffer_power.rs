//! Java: com/megacrit/cardcrawl/powers/BufferPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BufferPower`.
pub struct BufferPower;

/// The generated id the class registers under (`PowerId::Buffer`).
pub const ID: PowerId = PowerId::Buffer;

/// `new BufferPower(owner, bufferAmt)` (:15-22): the base BUFF, not turn-based.
pub fn new(owner: Creature, buffer_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = buffer_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for BufferPower {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:25-28): no `amount == -1` test, unlike the base.
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount += stack_amount;
    }

    /// `onAttackedToChangeDamage(info, damageAmount)` (:40-46): always 0; a positive hit also
    /// queues `ReducePowerAction(owner, owner, "Buffer", 1)` on top.
    fn on_attacked_to_change_damage(g: &mut Game, p: PowerRef, _info: &DamageInfo, d: i32) -> i32 {
        if d > 0 {
            let owner = g.powers[p].owner;
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_top(g, Action::ReducePower(a));
        }
        0
    }

    // Overrides with no logic to port:
    //   updateDescription (:31-37): text
}
