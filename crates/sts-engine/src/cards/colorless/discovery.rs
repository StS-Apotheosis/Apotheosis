//! Java: com/megacrit/cardcrawl/cards/colorless/Discovery.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::discovery_action::DiscoveryAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Discovery`.
pub struct Discovery;

/// The generated id the class registers under (`CardId::Discovery`).
pub const ID: CardId = CardId::Discovery;

// `new Discovery()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Discovery {
    /// Ported in full (M3 track X): everything it creates (DiscoveryAction, its screen and the
    /// colored cards it offers) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32): `new DiscoveryAction()`, any type, one copy.
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::Discovery(DiscoveryAction::new()));
    }

    /// `upgrade()` (:35-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
            card.exhaust = false;
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
