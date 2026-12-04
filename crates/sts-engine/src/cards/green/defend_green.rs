//! Java: com/megacrit/cardcrawl/cards/green/Defend_Green.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Defend_Green`.
pub struct DefendGreen;

/// The generated id the class registers under (`CardId::DefendG`).
pub const ID: CardId = CardId::DefendG;

// `new Defend_Green()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DefendGreen {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-38), the non-debug branch (:36; `Settings.isDebug` is false).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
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
