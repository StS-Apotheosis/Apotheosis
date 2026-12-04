//! Java: com/megacrit/cardcrawl/cards/blue/Darkness.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::defect::dark_impulse_action::DarkImpulseAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::{CardId, OrbId};
use crate::monsters::MonRef;
use crate::orbs;

/// `Darkness`.
pub struct Darkness;

/// The generated id the class registers under (`CardId::Darkness`).
pub const ID: CardId = CardId::Darkness;

// `new Darkness()` (:16-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Darkness {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;

    /// `use(p, m)` (:35-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // `new Dark()` is built here, with the Focus of now; the action holds it.
        let orb = orbs::new(g, OrbId::Dark);
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        if g.cards[c].upgraded {
            add_to_bottom(g, Action::DarkImpulse(DarkImpulseAction::new()));
        }
    }

    /// `upgrade()` (:43-49).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            // rawDescription, initializeDescription: text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:52-54): the constructor (`new`)
}
