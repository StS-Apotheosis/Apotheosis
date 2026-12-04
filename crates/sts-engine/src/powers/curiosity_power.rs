//! Java: com/megacrit/cardcrawl/powers/CuriosityPower.java
//!
//! Awakened One's Curiosity (Act 3): every Power card the player plays gives its owner
//! `amount` Strength. Removed by the rebirth (`AwakenedOne.damage`).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `CuriosityPower`.
pub struct CuriosityPower;

/// The generated id the class registers under (`PowerId::Curiosity`).
pub const ID: PowerId = PowerId::Curiosity;

/// `new CuriosityPower(owner, amount)` (:16-24): a BUFF.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for CuriosityPower {
    /// It creates StrengthPower and ApplyPowerAction, ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:32-37): a POWER card queues
    /// `ApplyPowerAction(owner, owner, new StrengthPower(owner, amount), amount)` at the bottom
    /// (the flash is display).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Power {
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let s = strength_power::new(owner, amount);
            let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
            add_to_bottom(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:27-29): text
}
