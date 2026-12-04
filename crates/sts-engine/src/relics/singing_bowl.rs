//! Java: com/megacrit/cardcrawl/relics/SingingBowl.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `SingingBowl`.
pub struct SingingBowl;

/// The generated id the class registers under (`RelicId::SingingBowl`).
pub const ID: RelicId = RelicId::SingingBowl;

// `new SingingBowl()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SingingBowl {
    /// Every override is ported (`canSpawn`; `update` is display); its effect is the card reward
    /// screen's +2 Max HP button (`SingingBowlButton`, track C).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:32-34): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   update (:23-29): after the base `update()`, a click on its hitbox plays a sound (an
    //     unseeded `MathUtils.random` pitch) and flashes: display
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:37-39): the constructor (`new`)
}
