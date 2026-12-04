//! Java: com/megacrit/cardcrawl/relics/DreamCatcher.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `DreamCatcher`.
pub struct DreamCatcher;

/// The generated id the class registers under (`RelicId::DreamCatcher`).
pub const ID: RelicId = RelicId::DreamCatcher;

// `new DreamCatcher()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for DreamCatcher {
    /// Every override is ported (`canSpawn`); its effect is `hasRelic("Dream Catcher")` in
    /// `CampfireSleepEffect` (a card reward after resting; track B).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:24-26): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:19-21): the constructor (`new`)
}
