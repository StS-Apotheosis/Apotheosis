//! Java: com/megacrit/cardcrawl/cards/blue/Stack.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Stack`.
pub struct Stack;

/// The generated id the class registers under (`CardId::Stack`).
pub const ID: CardId = CardId::Stack;

// `new Stack()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Stack {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // rawDescription / initializeDescription: text
    }

    /// `applyPowers()` (:43-58).
    fn apply_powers(g: &mut Game, c: CardRef) {
        g.cards[c].base_block = g.player.discard.len() as i32; // :44 discardPile.size()
        if g.cards[c].upgraded {
            g.cards[c].base_block += 3; // :46
        }
        abstract_card::apply_powers_base(g, c); // :49 super.applyPowers()
        // rawDescription / initializeDescription: text
    }

    /// `upgrade()` (:61-68).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
            // rawDescription / initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:71-73): the constructor (`new`)
}
