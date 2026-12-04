//! Java: com/megacrit/cardcrawl/powers/watcher/FreeAttackPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `FreeAttackPower`.
pub struct FreeAttackPower;

/// The generated id the class registers under (`PowerId::FreeAttackPower`).
pub const ID: PowerId = PowerId::FreeAttackPower;

/// `new FreeAttackPower(owner, amount)` (:15-22).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for FreeAttackPower {
    /// Everything it creates (RemoveSpecificPowerAction) is ported; `freeToPlay` reads its id (`cards/abstract_card.rs`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:34-42).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack
            && !g.cards[card].purge_on_use
            && g.powers[p].amount > 0
        {
            // flash: cosmetic
            g.powers[p].amount -= 1;
            if g.powers[p].amount == 0 {
                let owner = g.powers[p].owner;
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_top(g, Action::RemoveSpecificPower(a));
            }
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-31): text
}
