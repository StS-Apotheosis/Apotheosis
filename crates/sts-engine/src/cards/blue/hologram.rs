//! Java: com/megacrit/cardcrawl/cards/blue/Hologram.java

use crate::actions::Action;
use crate::actions::common::better_discard_pile_to_hand_action::BetterDiscardPileToHandAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Hologram`.
pub struct Hologram;

/// The generated id the class registers under (`CardId::Hologram`).
pub const ID: CardId = CardId::Hologram;

// `new Hologram()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Hologram {
    /// Everything it creates (GainBlockAction, BetterDiscardPileToHandAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        // :33
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // :34, the one-argument form: `optional = false`
        let a = BetterDiscardPileToHandAction::new(1, false);
        add_to_bottom(g, Action::BetterDiscardPileToHand(a));
    }

    /// `upgrade()` (:38-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 2);
            card.exhaust = false;
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
