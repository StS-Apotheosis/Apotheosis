//! Java: com/megacrit/cardcrawl/cards/purple/Omniscience.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::omniscience_action::OmniscienceAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Omniscience`.
pub struct Omniscience;

/// The generated id the class registers under (`CardId::Omniscience`).
pub const ID: CardId = CardId::Omniscience;

// `new Omniscience()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Omniscience {
    /// Ported in full (S10b's leaf unit): OmniscienceAction is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let n = g.cards[c].magic;
        add_to_bottom(g, Action::Omniscience(OmniscienceAction::new(n))); // :33
    }

    /// `upgrade()` (:37-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card); // :39
            abstract_card::upgrade_base_cost(card, 3); // :40
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
