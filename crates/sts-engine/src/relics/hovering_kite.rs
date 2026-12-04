//! Java: com/megacrit/cardcrawl/relics/HoveringKite.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `HoveringKite`.
pub struct HoveringKite;

/// The generated id the class registers under (`RelicId::HoveringKite`).
pub const ID: RelicId = RelicId::HoveringKite;

crate::java_fields! {
    /// J:relics/HoveringKite.java:9
    pub struct Fields {
        triggered_this_turn: bool = "triggeredThisTurn",
    }
}

// `new HoveringKite()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for HoveringKite {
    /// Everything it creates (RelicAboveCreatureAction, GainEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers (:9): `triggeredThisTurn = false`.
    fn new_data() -> RelicData {
        RelicData::HoveringKite(Fields {
            triggered_this_turn: false,
        })
    }

    /// `atTurnStart()` (:21-23).
    fn at_turn_start(g: &mut Game, i: usize) {
        Self::f_mut(g, i).triggered_this_turn = false;
    }

    /// `onManualDiscard()` (:26-33).
    fn on_manual_discard(g: &mut Game, i: usize) {
        if !Self::f(g, i).triggered_this_turn {
            Self::f_mut(g, i).triggered_this_turn = true;
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:36-38): the constructor (`new`)
}
