//! Java: com/megacrit/cardcrawl/cards/blue/AutoShields.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `AutoShields`.
pub struct AutoShields;

/// The generated id the class registers under (`CardId::AutoShields`).
pub const ID: CardId = CardId::AutoShields;

// `new AutoShields()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for AutoShields {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-35).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :32
        if g.player.c.block == 0 {
            // :33
            let block = g.cards[c].block;
            let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
            add_to_bottom(g, Action::GainBlock(a));
        }
    }

    /// `upgrade()` (:38-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
