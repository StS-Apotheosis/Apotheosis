//! Java: com/megacrit/cardcrawl/relics/MagicFlower.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::enums::RoomPhase;
use crate::generated::ids::RelicId;
use crate::num::jround;
use crate::relics::RelicClass;

/// `MagicFlower`.
pub struct MagicFlower;

/// The generated id the class registers under (`RelicId::MagicFlower`).
pub const ID: RelicId = RelicId::MagicFlower;

// `new MagicFlower()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MagicFlower {
    /// Ported in full (M2 R1b).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onPlayerHeal(healAmount)` (:21-28): in combat, `MathUtils.round((float) healAmount *
    /// 1.5F)` (`i2f`, `fmul`, `MathUtils.round`; javap). `currMapNode != null` holds in every
    /// engine state (a scenario starts in a room), so only the phase is tested.
    fn on_player_heal(g: &mut Game, _i: usize, heal: i32) -> i32 {
        if g.room.phase == RoomPhase::Combat {
            // flash: cosmetic
            jround(heal as f32 * 1.5)
        } else {
            heal
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:31-33): the constructor (`new`)
}
