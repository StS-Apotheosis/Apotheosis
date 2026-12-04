//! Java: com/megacrit/cardcrawl/relics/Lantern.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `Lantern`.
pub struct Lantern;

/// The generated id the class registers under (`RelicId::Lantern`).
pub const ID: RelicId = RelicId::Lantern;

crate::java_fields! {
    /// J:relics/Lantern.java:13
    pub struct Fields {
        first_turn: bool = "firstTurn",
    }
}

// `new Lantern()` (:15-18): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below. `energyBased = true` only selects the
// description text.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:25-27)

impl RelicClass for Lantern {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers: `firstTurn = true` (:13).
    fn new_data() -> RelicData {
        RelicData::Lantern(Fields { first_turn: true })
    }

    /// `atPreBattle()` (:38-40).
    fn at_pre_battle(g: &mut Game, i: usize) {
        Self::f_mut(g, i).first_turn = true;
    }

    /// `atTurnStart()` (:43-50): both to the top, so the energy comes after the placeholder.
    fn at_turn_start(g: &mut Game, i: usize) {
        if Self::f(g, i).first_turn {
            // flash: cosmetic
            add_to_top(g, Action::GainEnergy(GainEnergyAction::new(1)));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            Self::f_mut(g, i).first_turn = false;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   updateDescription (:30-35): text
    //   makeCopy (:53-55): the constructor (`new`)
}
