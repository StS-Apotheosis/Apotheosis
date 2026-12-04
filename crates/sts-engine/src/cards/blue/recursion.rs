//! Java: com/megacrit/cardcrawl/cards/blue/Recursion.java

use crate::actions::Action;
use crate::actions::defect::redo_action::RedoAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Recursion`.
pub struct Recursion;

/// The generated id the class registers under (`CardId::Redo`).
pub const ID: CardId = CardId::Redo;

// `new Recursion()` (:14-26): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Recursion {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:29-31).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Redo(RedoAction::new()));
    }

    /// `upgrade()` (:34-39).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:42-44): the constructor (`new`)
}
