//! Java: com/megacrit/cardcrawl/relics/JuzuBracelet.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `JuzuBracelet`.
pub struct JuzuBracelet;

/// The generated id the class registers under (`RelicId::JuzuBracelet`).
pub const ID: RelicId = RelicId::JuzuBracelet;

// `new JuzuBracelet()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for JuzuBracelet {
    /// Every override is ported (`canSpawn`); its effect is `hasRelic("Juzu Bracelet")` in
    /// `EventHelper.roll` (track B).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:19-21): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:24-26): the constructor (`new`)
}
