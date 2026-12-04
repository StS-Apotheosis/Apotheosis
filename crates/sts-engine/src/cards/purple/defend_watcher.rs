//! Java: com/megacrit/cardcrawl/cards/purple/Defend_Watcher.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Defend_Watcher`.
pub struct DefendWatcher;

/// The generated id the class registers under (`CardId::DefendP`).
pub const ID: CardId = CardId::DefendP;

// `new Defend_Watcher()` (:15-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DefendWatcher {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-38), the non-debug branch (:36; `Settings.isDebug` is false).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let block = g.cards[c].block;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), block);
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `upgrade()` (:46-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_block(card, 3);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:41-43): the constructor (`new`)
}
