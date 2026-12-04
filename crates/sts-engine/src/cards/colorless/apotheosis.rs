//! Java: com/megacrit/cardcrawl/cards/colorless/Apotheosis.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::apotheosis_action::ApotheosisAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Apotheosis`.
pub struct Apotheosis;

/// The generated id the class registers under (`CardId::Apotheosis`).
pub const ID: CardId = CardId::Apotheosis;

// `new Apotheosis()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Apotheosis {
    /// Ported in full (M3 track X): everything it creates (ApotheosisAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Apotheosis(ApotheosisAction::new()));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 1);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
