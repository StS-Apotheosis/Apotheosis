//! Java: com/megacrit/cardcrawl/powers/StormPower.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::{OrbId, PowerId};
use crate::orbs;
use crate::powers::{Power, PowerClass, PowerRef};

/// `StormPower`.
pub struct StormPower;

/// The generated id the class registers under (`PowerId::Storm`).
pub const ID: PowerId = PowerId::Storm;

/// `new StormPower(owner, amount)` (:17-24).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and image
    p
}

impl PowerClass for StormPower {
    /// Everything it creates (ChannelAction, Lightning) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:27-35).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Power && g.powers[p].amount > 0 {
            // flash: cosmetic
            let mut i = 0;
            while i < g.powers[p].amount {
                let orb = orbs::new(g, OrbId::Lightning);
                add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
                i += 1;
            }
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:38-40): text
}
