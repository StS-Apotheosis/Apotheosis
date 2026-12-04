//! Java: com/megacrit/cardcrawl/relics/Akabeko.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::vigor_power;
use crate::relics::RelicClass;

/// `Akabeko`.
pub struct Akabeko;

/// The generated id the class registers under (`RelicId::Akabeko`).
pub const ID: RelicId = RelicId::Akabeko;

// `new Akabeko()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Akabeko {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-26): both on top, so the RelicAbove placeholder runs first, then
    /// `ApplyPowerAction(p, p, VigorPower(p, 8), 8)`.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let p = vigor_power::new(Creature::Player, 8);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 8);
        add_to_top(g, Action::ApplyPower(a));
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:29-31): the constructor (`new`)
}
