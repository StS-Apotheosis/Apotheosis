//! Java: com/megacrit/cardcrawl/cards/colorless/Enlightenment.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::enlightenment_action::EnlightenmentAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Enlightenment`.
pub struct Enlightenment;

/// The generated id the class registers under (`CardId::Enlightenment`).
pub const ID: CardId = CardId::Enlightenment;

// `new Enlightenment()` (:14-26): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Enlightenment {
    /// Ported in full (M3 track X): everything it creates (EnlightenmentAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:29-31): `EnlightenmentAction(upgraded)`.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let upgraded = g.cards[c].upgraded;
        add_to_bottom(g, Action::Enlightenment(EnlightenmentAction::new(upgraded)));
    }

    /// `upgrade()` (:34-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
