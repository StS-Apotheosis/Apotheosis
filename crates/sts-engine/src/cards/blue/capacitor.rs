//! Java: com/megacrit/cardcrawl/cards/blue/Capacitor.java

use crate::actions::Action;
use crate::actions::defect::increase_max_orb_action::IncreaseMaxOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Capacitor`.
pub struct Capacitor;

/// The generated id the class registers under (`CardId::Capacitor`).
pub const ID: CardId = CardId::Capacitor;

// `new Capacitor()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Capacitor {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let magic = g.cards[c].magic;
        add_to_bottom(g, Action::IncreaseMaxOrb(IncreaseMaxOrbAction::new(magic)));
    }

    /// `upgrade()` (:36-43).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:46-48): the constructor (`new`)
}
