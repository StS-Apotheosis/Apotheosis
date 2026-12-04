//! Java: com/megacrit/cardcrawl/powers/EvolvePower.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `EvolvePower`.
pub struct EvolvePower;

/// The generated id the class registers under (`PowerId::Evolve`).
pub const ID: PowerId = PowerId::Evolve;

/// `new EvolvePower(owner, drawAmt)` (:13-20).
pub fn new(owner: Creature, draw_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = draw_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for EvolvePower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onCardDraw(card)` (:32-37).
    fn on_card_draw(g: &mut Game, p: PowerRef, card: CardRef) {
        let owner = g.powers[p].owner;
        if g.cards[card].card_type() == CardType::Status && !has_power(g, owner, PowerId::NoDraw) {
            // flash: cosmetic
            let amount = g.powers[p].amount;
            let a = DrawCardAction::new(g, Some(owner), amount, false);
            add_to_bottom(g, Action::DrawCard(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:23-29): text
}
