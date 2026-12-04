//! Java: com/megacrit/cardcrawl/powers/watcher/BlockReturnPower.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BlockReturnPower`.
pub struct BlockReturnPower;

/// The generated id the class registers under (`PowerId::BlockReturnPower`).
pub const ID: PowerId = PowerId::BlockReturnPower;

/// `new BlockReturnPower(owner, blockAmt)` (:16-24).
pub fn new(owner: Creature, block_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = block_amt;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for BlockReturnPower {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:27-31).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale, updateDescription: cosmetic and text. Unlike the base body, no -1 guard.
        g.powers[p].amount += stack_amount;
    }

    /// `onAttacked(info, damageAmount)` (:34-41).
    ///
    /// An attacker other than the owner, neither THORNS nor HP_LOSS: the player gains `amount`
    /// block, at the top of the queue (`Settings.FAST_MODE`: superFast). Returns `damageAmount`.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, damage_amount: i32) -> i32 {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        if let Some(attacker) = info.owner
            && info.ty != DamageType::Thorns
            && info.ty != DamageType::HpLoss
            && attacker != owner
        {
            // flash: cosmetic
            let a = GainBlockAction::with_target_fast(Some(Creature::Player), amount, true);
            add_to_top(g, Action::GainBlock(a));
        }
        damage_amount
    }

    // Overrides with no logic to port:
    //   updateDescription (:44-46): text
}
