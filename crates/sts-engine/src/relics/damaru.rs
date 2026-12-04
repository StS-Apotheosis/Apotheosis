//! Java: com/megacrit/cardcrawl/relics/Damaru.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::mantra_power;
use crate::relics::RelicClass;

/// `Damaru`.
pub struct Damaru;

/// The generated id the class registers under (`RelicId::Damaru`).
pub const ID: RelicId = RelicId::Damaru;

// `new Damaru()` (:14-16): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Damaru {
    /// Everything it creates (RelicAboveCreatureAction, ApplyPowerAction, MantraPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:24-28).
    fn at_turn_start(g: &mut Game, _i: usize) {
        // flash(): cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let power = mantra_power::new(g, Creature::Player, 1);
        // source null (:27)
        let a = ApplyPowerAction::new(g, Some(Creature::Player), None, power, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `update()` (:31-37).
    fn update(_g: &mut Game, _i: usize) {
        // :33-36 plays a sound and flashes when the relic is clicked: input and display only
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:19-21): text
    //   makeCopy (:40-42): the constructor (`new`)
}
