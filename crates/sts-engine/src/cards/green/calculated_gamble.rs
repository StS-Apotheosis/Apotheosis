//! Java: com/megacrit/cardcrawl/cards/green/CalculatedGamble.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::calculated_gamble_action::CalculatedGambleAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `CalculatedGamble`.
pub struct CalculatedGamble;

/// The generated id the class registers under (`CardId::CalculatedGamble`).
pub const ID: CardId = CardId::CalculatedGamble;

// `new CalculatedGamble()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for CalculatedGamble {
    /// Everything it creates (CalculatedGambleAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(
            g,
            Action::CalculatedGamble(CalculatedGambleAction::new(false)),
        );
    }

    /// `upgrade()` (:35-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :38-39, the description: text only.
            card.exhaust = false;
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
