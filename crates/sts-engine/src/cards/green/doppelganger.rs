//! Java: com/megacrit/cardcrawl/cards/green/Doppelganger.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::doppelganger_action::DoppelgangerAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Doppelganger`.
pub struct Doppelganger;

/// The generated id the class registers under (`CardId::Doppelganger`).
pub const ID: CardId = CardId::Doppelganger;

// `new Doppelganger()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Doppelganger {
    /// Everything it creates (DoppelgangerAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // The X-cost pattern (`WhirlwindAction`'s module docs).
        let card = &g.cards[c];
        let a = DoppelgangerAction::new(
            Some(Creature::Player),
            card.upgraded,
            card.free_to_play_once,
            card.energy_on_use,
        );
        add_to_bottom(g, Action::Doppelganger(a));
    }

    /// `upgrade()` (:35-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // :38-39 rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
