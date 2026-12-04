//! Java: com/megacrit/cardcrawl/powers/RetainCardPower.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::retain_cards_action::RetainCardsAction;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player::has_relic;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::ids::{PowerId, RelicId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `RetainCardPower`.
pub struct RetainCardPower;

/// The generated id the class registers under (`PowerId::RetainCards`).
pub const ID: PowerId = PowerId::RetainCards;

/// `new RetainCardPower(owner, numCards)` (:15-22).
pub fn new(owner: Creature, num_cards: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = num_cards;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for RetainCardPower {
    /// Everything it creates (RetainCardsAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:34-41).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player
            && !g.player.hand.is_empty()
            && !has_relic(g, RelicId::RunicPyramid)
            && !has_power(g, Creature::Player, PowerId::Equilibrium)
        {
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            let a = RetainCardsAction::new(Some(owner), amount);
            add_to_bottom(g, Action::RetainCards(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-31): text
}
