//! Java: com/megacrit/cardcrawl/relics/GremlinMask.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::weak_power;
use crate::relics::RelicClass;

/// `GremlinMask`.
pub struct GremlinMask;

/// The generated id the class registers under (`RelicId::GremlinMask`).
pub const ID: RelicId = RelicId::GremlinMask;

// `new GremlinMask()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for GremlinMask {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:21-25): a RelicAbove placeholder, then
    /// `ApplyPowerAction(p, p, WeakPower(p, 1, false), 1)`, at the bottom (after the opening
    /// draw). A player-sourced Weak on the player: `justApplied` false, so it counts down at the
    /// first end of round.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let p = weak_power::new(Creature::Player, 1, false);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:28-30): the constructor (`new`)
}
