//! Java: com/megacrit/cardcrawl/cards/blue/Chaos.java

use crate::actions::Action;
use crate::actions::defect::channel_action::ChannelAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::orbs;

/// `Chaos`.
pub struct Chaos;

/// The generated id the class registers under (`CardId::Chaos`).
pub const ID: CardId = CardId::Chaos;

// `new Chaos()` (:15-31): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Chaos {
    /// Ported in full (the multi-character port's S10 orb unit). `getRandomOrb` builds the
    /// four orb classes, all ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:34-40).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        // Each `getRandomOrb(true)` draws on `cardRandomRng` here, when the card is used. A
        // stopped episode (`None`: an orb class not ported) queues nothing more.
        if g.cards[c].upgraded {
            let Some(orb) = orbs::get_random_orb(g, true) else {
                return;
            };
            add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
        }
        let Some(orb) = orbs::get_random_orb(g, true) else {
            return;
        };
        add_to_bottom(g, Action::Channel(ChannelAction::new(orb)));
    }

    /// `upgrade()` (:43-51).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 1);
            // showEvokeOrbCount, rawDescription, initializeDescription: display
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}
