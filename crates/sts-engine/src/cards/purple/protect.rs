//! Java: com/megacrit/cardcrawl/cards/purple/Protect.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Protect`.
pub struct Protect;

/// The generated id the class registers under (`CardId::Protect`).
pub const ID: CardId = CardId::Protect;

// `new Protect()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Protect {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let p = Some(Creature::Player);
        add_to_bottom(g, Action::GainBlock(GainBlockAction::new(p, p, block)));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 4);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:36-38): the constructor (`new`)
}
