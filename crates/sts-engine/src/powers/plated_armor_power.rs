//! Java: com/megacrit/cardcrawl/powers/PlatedArmorPower.java

use crate::actions::Action;
use crate::actions::common::change_state_action::ChangeStateAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `PlatedArmorPower`.
pub struct PlatedArmorPower;

/// The generated id the class registers under (`PowerId::PlatedArmor`).
pub const ID: PowerId = PowerId::PlatedArmor;

/// `new PlatedArmorPower(owner, amt)` (:19-26): the base BUFF, not turn-based.
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for PlatedArmorPower {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:29-37): capped at 999 (no `amount == -1` test).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale: cosmetic
        let pw = &mut g.powers[p];
        pw.amount += stack_amount;
        if pw.amount > 999 {
            pw.amount = 999;
        }
        // updateDescription: text
    }

    /// `wasHPLost(info, damageAmount)` (:54-63): an unblocked hit from another creature (not
    /// HP_LOSS or THORNS) queues `ReducePowerAction(owner, owner, "Plated Armor", 1)` at the
    /// bottom.
    fn was_hp_lost(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32) {
        let owner = g.powers[p].owner;
        if info.owner.is_some()
            && info.owner != Some(owner)
            && info.ty != DamageType::HpLoss
            && info.ty != DamageType::Thorns
            && d > 0
        {
            // flash: cosmetic
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    /// `onRemove()` (:66-70): a monster owner changes state to "ARMOR_BREAK" (at the bottom).
    fn on_remove(g: &mut Game, p: PowerRef) {
        if let Creature::Monster(m) = g.powers[p].owner {
            let a = ChangeStateAction::new(m, "ARMOR_BREAK");
            add_to_bottom(g, Action::ChangeState(a));
        }
    }

    /// `atEndOfTurnPreEndTurnCards(isPlayer)` (:73-76): `amount` block at the bottom.
    fn at_end_of_turn_pre_end_turn_cards(g: &mut Game, p: PowerRef, _is_player: bool) {
        // flash: cosmetic
        let owner = g.powers[p].owner;
        let a = GainBlockAction::new(Some(owner), Some(owner), g.powers[p].amount);
        add_to_bottom(g, Action::GainBlock(a));
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:40-42): sound
    //   updateDescription (:45-51): text
}
