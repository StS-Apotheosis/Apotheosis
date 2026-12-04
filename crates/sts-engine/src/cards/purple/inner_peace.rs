//! Java: com/megacrit/cardcrawl/cards/purple/InnerPeace.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::inner_peace_action::InnerPeaceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `InnerPeace`.
pub struct InnerPeace;

/// The generated id the class registers under (`CardId::InnerPeace`).
pub const ID: CardId = CardId::InnerPeace;

// `new InnerPeace()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for InnerPeace {
    /// Everything it creates (InnerPeaceAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let a = InnerPeaceAction::new(g.cards[c].magic);
        add_to_bottom(g, Action::InnerPeace(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
