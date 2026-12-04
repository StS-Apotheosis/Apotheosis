//! Java: com/megacrit/cardcrawl/relics/EternalFeather.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::RoomClass;

/// `EternalFeather`.
pub struct EternalFeather;

/// The generated id the class registers under (`RelicId::EternalFeather`).
pub const ID: RelicId = RelicId::EternalFeather;

// `new EternalFeather()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for EternalFeather {
    /// Every override is ported (`onEnterRoom`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEnterRoom(room)` (:20-26): entering a RestRoom (`room` is `nextRoom.room`, the map
    /// node's class, J:dungeons/AbstractDungeon.java:1871-1875), `player.heal(masterDeck.size()
    /// / 5 * 3)` (int arithmetic; the player's `heal(int)`); the flash is display.
    fn on_enter_room(g: &mut Game, _i: usize) {
        if g.next_room_class == Some(RoomClass::RestRoom) {
            // flash(): display
            let amount_to_gain = (g.player.master_deck.len() as i32 / 5).wrapping_mul(3);
            abstract_player::heal(g, amount_to_gain);
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:29-31): the constructor (`new`)
}
