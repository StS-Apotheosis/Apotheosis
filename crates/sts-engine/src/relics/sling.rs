//! Java: com/megacrit/cardcrawl/relics/Sling.java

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

/// `Sling`.
pub struct Sling;

/// The generated id the class registers under (`RelicId::Sling`).
pub const ID: RelicId = RelicId::Sling;

/// `STR` (:10).
const STR: i32 = 2;

impl RelicClass for Sling {
    /// Everything it creates (StrengthPower, ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-28): in a room with `eliteTrigger` (a `MonsterRoomElite`), 2
    /// Strength, then the RelicAboveCreatureAction on top of it (both `addToTop`). `flash()` is
    /// display.
    fn at_battle_start(g: &mut Game, _i: usize) {
        if g.room.elite_trigger {
            let p = strength_power::new(Creature::Player, STR);
            let a =
                ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, STR);
            add_to_top(g, Action::ApplyPower(a));
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:31-33): the constructor (`new`)
}
