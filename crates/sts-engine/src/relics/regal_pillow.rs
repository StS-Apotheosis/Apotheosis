//! Java: com/megacrit/cardcrawl/relics/RegalPillow.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `RegalPillow`.
pub struct RegalPillow;

/// The generated id the class registers under (`RelicId::RegalPillow`).
pub const ID: RelicId = RelicId::RegalPillow;

// `new RegalPillow()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RegalPillow {
    /// Every override is ported (`canSpawn`); its effect is `hasRelic("Regal Pillow")` in
    /// `CampfireSleepEffect` (track B).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:25-27): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:20-22): the constructor (`new`)
}
