//! Java: com/megacrit/cardcrawl/cards/purple/ForeignInfluence.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::foreign_influence_action::ForeignInfluenceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `ForeignInfluence`.
pub struct ForeignInfluence;

/// The generated id the class registers under (`CardId::ForeignInfluence`).
pub const ID: CardId = CardId::ForeignInfluence;

// `new ForeignInfluence()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for ForeignInfluence {
    /// Everything it creates (ForeignInfluenceAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let upgraded = g.cards[c].upgraded;
        add_to_bottom(
            g,
            Action::ForeignInfluence(ForeignInfluenceAction::new(upgraded)),
        );
    }

    /// `upgrade()` (:35-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription(): text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
