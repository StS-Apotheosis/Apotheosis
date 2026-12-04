//! Java: com/megacrit/cardcrawl/relics/SelfFormingClay.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::powers::next_turn_block_power;
use crate::relics::RelicClass;

/// `SelfFormingClay`.
pub struct SelfFormingClay;

/// The generated id the class registers under (`RelicId::SelfFormingClay`).
pub const ID: RelicId = RelicId::SelfFormingClay;

// `new SelfFormingClay()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SelfFormingClay {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `wasHPLost(damageAmount)` (:22-27): any HP loss in combat queues
    /// `ApplyPowerAction(p, p, NextTurnBlockPower(p, 3, this.name), 3)` on top (no RelicAbove
    /// placeholder). The power's name is display text.
    fn was_hp_lost(g: &mut Game, _i: usize, d: i32) {
        if g.room.phase == RoomPhase::Combat && d > 0 {
            // flash: cosmetic
            let p = next_turn_block_power::new(Creature::Player, 3, "Self-Forming Clay");
            let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 3);
            add_to_top(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:30-32): the constructor (`new`)
}
