//! Java: com/megacrit/cardcrawl/cards/purple/Tranquility.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, StanceId};
use crate::monsters::MonRef;

/// `Tranquility`.
pub struct Tranquility;

/// The generated id the class registers under (`CardId::ClearTheMind`).
pub const ID: CardId = CardId::ClearTheMind;

// `new Tranquility()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Tranquility {
    /// Everything it creates (ChangeStanceAction, CalmStance) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        let a = ChangeStanceAction::new(StanceId::Calm);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `upgrade()` (:36-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
