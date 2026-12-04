//! Java: com/megacrit/cardcrawl/cards/blue/Aggregate.java

use crate::actions::Action;
use crate::actions::defect::aggregate_energy_action::AggregateEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Aggregate`.
pub struct Aggregate;

/// The generated id the class registers under (`CardId::Aggregate`).
pub const ID: CardId = CardId::Aggregate;

// `new Aggregate()` (:14-28): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Aggregate {
    /// Everything it creates (AggregateEnergyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:31-33).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        let a = AggregateEnergyAction::new(g.cards[c].magic);
        add_to_bottom(g, Action::AggregateEnergy(a));
    }

    /// `upgrade()` (:36-42).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, -1);
            // initializeDescription(): text
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:45-47): the constructor (`new`)
}
