//! Java: com/megacrit/cardcrawl/cards/blue/DoubleEnergy.java

use crate::actions::Action;
use crate::actions::defect::double_energy_action::DoubleEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::{Card, CardRef};
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `DoubleEnergy`.
pub struct DoubleEnergy;

/// The generated id the class registers under (`CardId::DoubleEnergy`).
pub const ID: CardId = CardId::DoubleEnergy;

// `new DoubleEnergy()` (:14-27): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for DoubleEnergy {
    /// Everything it creates (DoubleEnergyAction) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:30-32).
    fn use_(g: &mut Game, _c: CardRef, _m: Option<MonRef>) {
        add_to_bottom(g, Action::DoubleEnergy(DoubleEnergyAction::new()));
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
