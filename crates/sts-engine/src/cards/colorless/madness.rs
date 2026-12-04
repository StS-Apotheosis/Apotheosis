//! Java: com/megacrit/cardcrawl/cards/colorless/Madness.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::madness_action::MadnessAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Madness`.
pub struct Madness;

/// The generated id the class registers under (`CardId::Madness`).
pub const ID: CardId = CardId::Madness;

// `new Madness()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Madness {
    /// Ported in full (M3 track X): everything it creates (MadnessAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Madness(MadnessAction::new()));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
