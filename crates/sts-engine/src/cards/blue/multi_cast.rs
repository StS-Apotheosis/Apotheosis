//! Java: com/megacrit/cardcrawl/cards/blue/MultiCast.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::multicast_action::MulticastAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `MultiCast`.
pub struct MultiCast;

/// The generated id the class registers under (`CardId::MultiCast`).
pub const ID: CardId = CardId::MultiCast;

// `new MultiCast()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for MultiCast {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let card = &g.cards[c];
        let a = MulticastAction::new(
            Some(Creature::Player),
            card.energy_on_use,
            card.upgraded,
            card.free_to_play_once,
        );
        add_to_bottom(g, Action::Multicast(a));
    }

    /// `upgrade()` (:35-41).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:44-46): the constructor (`new`)
}
