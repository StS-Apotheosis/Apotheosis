//! Java: com/megacrit/cardcrawl/cards/green/Survivor.java

use crate::actions::Action;
use crate::actions::common::discard_action::DiscardAction;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Survivor`.
pub struct Survivor;

/// The generated id the class registers under (`CardId::Survivor`).
pub const ID: CardId = CardId::Survivor;

// `new Survivor()` (:15-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Survivor {
    /// Everything it creates (GainBlockAction, DiscardAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // :32
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
        // :33, `new DiscardAction(p, p, 1, false)`: the four-argument constructor passes
        // `endTurn = false` (J:actions/common/DiscardAction.java:22-24).
        let a = DiscardAction::new(Creature::Player, Some(Creature::Player), 1, false, false);
        add_to_bottom(g, Action::Discard(a));
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
