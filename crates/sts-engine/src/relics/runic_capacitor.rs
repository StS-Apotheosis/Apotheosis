//! Java: com/megacrit/cardcrawl/relics/RunicCapacitor.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::increase_max_orb_action::IncreaseMaxOrbAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{RelicClass, RelicData};

/// `RunicCapacitor`.
pub struct RunicCapacitor;

/// The generated id the class registers under (`RelicId::RunicCapacitor`).
pub const ID: RelicId = RelicId::RunicCapacitor;

crate::java_fields! {
    /// J:relics/RunicCapacitor.java:9
    pub struct Fields {
        first_turn: bool = "firstTurn",
    }
}

// `new RunicCapacitor()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RunicCapacitor {
    /// Everything it creates (RelicAboveCreatureAction, IncreaseMaxOrbAction) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// The field initialisers (:9): `firstTurn = true`.
    fn new_data() -> RelicData {
        RelicData::RunicCapacitor(Fields { first_turn: true })
    }

    /// `atPreBattle()` (:21-23).
    fn at_pre_battle(g: &mut Game, i: usize) {
        Self::f_mut(g, i).first_turn = true;
    }

    /// `atTurnStart()` (:26-33).
    fn at_turn_start(g: &mut Game, i: usize) {
        // Also at battle start (J:rooms/AbstractRoom.java:272), after `atPreBattle`.
        if Self::f(g, i).first_turn {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::IncreaseMaxOrb(IncreaseMaxOrbAction::new(3)));
            Self::f_mut(g, i).first_turn = false;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:36-38): the constructor (`new`)
}
