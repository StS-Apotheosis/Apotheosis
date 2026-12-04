//! Java: com/megacrit/cardcrawl/powers/ToolsOfTheTradePower.java

use crate::actions::Action;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ToolsOfTheTradePower`.
pub struct ToolsOfTheTradePower;

/// The generated id the class registers under (`PowerId::ToolsOfTheTrade`).
pub const ID: PowerId = PowerId::ToolsOfTheTrade;

/// `new ToolsOfTheTradePower(owner, drawAmount)` (:15-23).
pub fn new(owner: Creature, draw_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = draw_amount;
    // updateDescription, loadRegion: text and images only
    p.priority = 25;
    p
}

impl PowerClass for ToolsOfTheTradePower {
    /// Everything it creates (DrawCardAction, DiscardAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurnPostDraw()` (:35-39).
    fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
        // :36 flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        // :37 `new DrawCardAction(owner, amount)`: `endTurnDraw = false`
        let d = DrawCardAction::new(g, Some(owner), amount, false);
        add_to_bottom(g, Action::DrawCard(d));
        // :38 `new DiscardAction(owner, owner, amount, false)`: `endTurn = false`
        let a = DiscardAction::new(owner, Some(owner), amount, false, false);
        add_to_bottom(g, Action::Discard(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-32): text
}
