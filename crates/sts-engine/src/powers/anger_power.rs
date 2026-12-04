//! Java: com/megacrit/cardcrawl/powers/AngerPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `AngerPower`.
pub struct AngerPower;

/// The generated id the class registers under (`PowerId::Anger`).
pub const ID: PowerId = PowerId::Anger;

/// `new AngerPower(owner, amount)` (:16-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for AngerPower {
    /// Everything it creates (StrengthPower, ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:31-36): a skill gives the owner `amount` Strength, at the top
    /// of the queue (the `UseCardAction` constructor runs the monsters' power hooks after the
    /// player's powers and relics, J:actions/utility/UseCardAction.java:37-58).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Skill {
            let owner = g.powers[p].owner;
            let amount = g.powers[p].amount;
            let s = strength_power::new(owner, amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
            add_to_top(g, Action::ApplyPower(a));
            // flash: cosmetic
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
