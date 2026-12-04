//! Java: com/megacrit/cardcrawl/cards/green/Prepared.java

use crate::actions::Action;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Prepared`.
pub struct Prepared;

/// The generated id the class registers under (`CardId::Prepared`).
pub const ID: CardId = CardId::Prepared;

// `new Prepared()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Prepared {
    /// Everything it creates (DrawCardAction, DiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        // :33
        let d = DrawCardAction::new(g, Some(Creature::Player), magic, false);
        add_to_bottom(g, Action::DrawCard(d));
        // :34, `new DiscardAction(p, p, n, false)`: the four-argument constructor passes
        // `endTurn = false` (J:actions/common/DiscardAction.java:22-24).
        let a = DiscardAction::new(
            Creature::Player,
            Some(Creature::Player),
            magic,
            false,
            false,
        );
        add_to_bottom(g, Action::Discard(a));
    }

    /// `upgrade()` (:38-45).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // :42-43 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:48-50): the constructor (`new`)
}
