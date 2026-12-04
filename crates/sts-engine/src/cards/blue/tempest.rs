//! Java: com/megacrit/cardcrawl/cards/blue/Tempest.java

use crate::actions::Action;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::tempest_action::TempestAction;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Tempest`.
pub struct Tempest;

/// The generated id the class registers under (`CardId::Tempest`).
pub const ID: CardId = CardId::Tempest;

// `new Tempest()` (:14-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Tempest {
    /// Ported in full (the multi-character port's wave unit D-m20-25).
    const PORTED: bool = true;

    /// `use(p, m)` (:32-34).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let card = &g.cards[c];
        let a = TempestAction::new(
            Some(Creature::Player),
            card.energy_on_use,
            card.upgraded,
            card.free_to_play_once,
        );
        add_to_bottom(g, Action::Tempest(a));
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
