//! Java: com/megacrit/cardcrawl/cards/blue/Defend_Blue.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Defend_Blue`.
pub struct DefendBlue;

/// The generated id the class registers under (`CardId::DefendB`).
pub const ID: CardId = CardId::DefendB;

// `new Defend_Blue()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DefendBlue {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-38).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // The non-debug branch (:36): `Settings.isDebug` is off.
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:41-46).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}
