//! Java: com/megacrit/cardcrawl/relics/SsserpentHead.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::RoomClass;

/// `SsserpentHead`.
pub struct SsserpentHead;

/// The generated id the class registers under (`RelicId::SsserpentHead`).
pub const ID: RelicId = RelicId::SsserpentHead;

// `new SsserpentHead()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SsserpentHead {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEnterRoom(room)` (:21-26): `room instanceof EventRoom` → `flash()` (display) and
    /// `player.gainGold(50)`. `room` is `nextRoom.room` as `nextRoomTransition` passes it
    /// (J:dungeons/AbstractDungeon.java:1871-1875), before the `?` roll replaces it (:1884-1890):
    /// the map node's class, so a `?` that rolls into a combat pays too.
    fn on_enter_room(g: &mut Game, _i: usize) {
        if g.next_room_class == Some(RoomClass::EventRoom) {
            abstract_player::gain_gold(g, 50);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:29-31): the constructor (`new`)
}
