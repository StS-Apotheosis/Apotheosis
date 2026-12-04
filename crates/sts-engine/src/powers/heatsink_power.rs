//! Java: com/megacrit/cardcrawl/powers/HeatsinkPower.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `HeatsinkPower`.
pub struct HeatsinkPower;

/// The generated id the class registers under (`PowerId::Heatsink`).
pub const ID: PowerId = PowerId::Heatsink;

/// `new HeatsinkPower(owner, drawAmt)` (:16-23).
pub fn new(owner: Creature, draw_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = draw_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for HeatsinkPower {
    /// Everything it creates (DrawCardAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:26-31).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Power {
            // flash: cosmetic
            let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
            // :29, `new DrawCardAction(this.owner, this.amount)`: endTurnDraw false
            let a = DrawCardAction::new(g, Some(owner), amount, false);
            add_to_top(g, Action::DrawCard(a));
        }
    }

    /// `stackPower(stackAmount)` (:34-37).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount += stack_amount;
    }

    // Overrides with no logic to port:
    //   updateDescription (:40-46): text
}
