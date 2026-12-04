//! Java: com/megacrit/cardcrawl/cards/red/SeeingRed.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `SeeingRed`.
pub struct SeeingRed;

/// The generated id the class registers under (`CardId::SeeingRed`).
pub const ID: CardId = CardId::SeeingRed;

// `new SeeingRed()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for SeeingRed {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(2)));
    }

    /// `upgrade()` (:35-40).
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_base_cost(card, 0);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:43-45): the constructor (`new`)
}
