//! Java: com/megacrit/cardcrawl/cards/colorless/ThinkingAhead.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::put_on_deck_action::PutOnDeckAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ThinkingAhead`.
pub struct ThinkingAhead;

/// The generated id the class registers under (`CardId::ThinkingAhead`).
pub const ID: CardId = CardId::ThinkingAhead;

// `new ThinkingAhead()` (:16-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ThinkingAhead {
    /// Ported in full (M3 track X): everything it creates (DrawCardAction, PutOnDeckAction and its
    /// hand select) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-37): draw 2 (the literal), then, if the hand holds a card now (the played
    /// card has left it), `PutOnDeckAction(p, p, 1, false)`.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let p = Some(Creature::Player);
        let d = DrawCardAction::new(g, p, 2, false);
        add_to_bottom(g, Action::DrawCard(d));
        if !g.player.hand.is_empty() {
            let a = PutOnDeckAction::new(Creature::Player, p, 1, false);
            add_to_bottom(g, Action::PutOnDeck(a));
        }
    }

    /// `upgrade()` (:45-52).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            card.exhaust = false;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:40-42): the constructor (`new`)
}
