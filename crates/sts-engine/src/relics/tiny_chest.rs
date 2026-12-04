//! Java: com/megacrit/cardcrawl/relics/TinyChest.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `TinyChest`.
pub struct TinyChest;

/// The generated id the class registers under (`RelicId::TinyChest`).
pub const ID: RelicId = RelicId::TinyChest;

// `new TinyChest()` (:10-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for TinyChest {
    /// Every override is ported (`onEquip`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:21-23): `counter = 0` (the constructor's -1 reads as never counted). Its
    /// effect, a TREASURE room every fourth `?`, is `hasRelic("Tiny Chest")` in `EventHelper.roll`
    /// (track B).
    fn on_equip(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    /// `canSpawn()` (:26-28): `Settings.isEndless || floorNum <= 35`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 35
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:31-33): the constructor (`new`)
}
