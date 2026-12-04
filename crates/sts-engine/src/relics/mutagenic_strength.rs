//! Java: com/megacrit/cardcrawl/relics/MutagenicStrength.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::{lose_strength_power, strength_power};
use crate::relics::RelicClass;

/// `MutagenicStrength`.
pub struct MutagenicStrength;

/// The generated id the class registers under (`RelicId::MutagenicStrength`).
pub const ID: RelicId = RelicId::MutagenicStrength;

// `new MutagenicStrength()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MutagenicStrength {
    /// Everything it creates (StrengthPower, LoseStrengthPower, ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:23-28): three on top, so they run in reverse: the RelicAbove
    /// placeholder, `ApplyPowerAction(p, p, LoseStrengthPower(p, 3), 3)`, then
    /// `ApplyPowerAction(p, p, StrengthPower(p, 3), 3)`.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let p = Some(Creature::Player);
        let power = strength_power::new(Creature::Player, 3);
        let a = ApplyPowerAction::new(g, p, p, power, 3);
        add_to_top(g, Action::ApplyPower(a));
        let power = lose_strength_power::new(Creature::Player, 3);
        let a = ApplyPowerAction::new(g, p, p, power, 3);
        add_to_top(g, Action::ApplyPower(a));
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:31-33): the constructor (`new`)
}
