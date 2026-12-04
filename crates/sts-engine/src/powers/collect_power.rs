//! Java: com/megacrit/cardcrawl/powers/CollectPower.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card::{self, CardAt};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::powers::{Power, PowerClass, PowerRef, abstract_power};

/// `CollectPower`.
pub struct CollectPower;

/// The generated id the class registers under (`PowerId::Collect`).
pub const ID: PowerId = PowerId::Collect;

/// `new CollectPower(owner, numTurns)` (:18-30).
pub fn new(owner: Creature, num_turns: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = num_turns;
    p.is_turn_based = true;
    if p.amount >= 999 {
        p.amount = 999;
    }
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for CollectPower {
    /// Everything it creates (MakeTempCardInHandAction, Miracle, ReducePowerAction,
    /// RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:33-38).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // :34 super.stackPower(stackAmount)
        abstract_power::stack_power(g, p, amount);
        // :35-37
        if g.powers[p].amount >= 999 {
            g.powers[p].amount = 999;
        }
    }

    /// `onEnergyRecharge()` (:50-60).
    fn on_energy_recharge(g: &mut Game, p: PowerRef) {
        // :51 flash: cosmetic
        // :52-53 `new Miracle()`, then `card.upgrade()`
        let mut miracle = abstract_card::new_card(g, CardId::Miracle);
        abstract_card::upgrade_in(g, CardAt::Value(&mut miracle));
        let card = g.cards.push(miracle);
        let a = MakeTempCardInHandAction::new(g, card, 1);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
        let owner = g.powers[p].owner;
        if g.powers[p].amount <= 1 {
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:41-47): text
}
