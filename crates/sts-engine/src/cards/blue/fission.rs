//! Java: com/megacrit/cardcrawl/cards/blue/Fission.java

use crate::actions::Action;
use crate::actions::defect::fission_action::FissionAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Fission`.
pub struct Fission;

/// The generated id the class registers under (`CardId::Fission`).
pub const ID: CardId = CardId::Fission;

// `new Fission()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Fission {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let upgraded = g.cards[c].upgraded;
        add_to_bottom(g, Action::Fission(FissionAction::new(upgraded)));
    }

    /// `upgrade()` (:37-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
