//! Java: com/megacrit/cardcrawl/relics/Vajra.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::strength_power;
use crate::relics::RelicClass;

/// `Vajra`.
pub struct Vajra;

/// The generated id the class registers under (`RelicId::Vajra`).
pub const ID: RelicId = RelicId::Vajra;

// `new Vajra()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Vajra {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-26): both on top, so the RelicAbove placeholder runs first, then
    /// `ApplyPowerAction(p, p, StrengthPower(p, 1), 1)`.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let p = strength_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 1);
        add_to_top(g, Action::ApplyPower(a));
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:29-31): the constructor (`new`)
}
