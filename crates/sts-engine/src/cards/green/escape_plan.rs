//! Java: com/megacrit/cardcrawl/cards/green/EscapePlan.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::escape_plan_action::EscapePlanAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `EscapePlan`.
pub struct EscapePlan;

/// The generated id the class registers under (`CardId::EscapePlan`).
pub const ID: CardId = CardId::EscapePlan;

// `new EscapePlan()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for EscapePlan {
    /// Everything it creates (DrawCardAction, EscapePlanAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        // `new DrawCardAction(1, new EscapePlanAction(block))`: clearDrawHistory true (:49-51).
        let follow = Box::new(Action::EscapePlan(EscapePlanAction::new(block)));
        let a = DrawCardAction::with_follow_up(g, 1, Some(follow), true);
        add_to_bottom(g, Action::DrawCard(a));
    }

    /// `upgrade()` (:36-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
            // initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
