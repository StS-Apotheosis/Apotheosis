//! Java: com/megacrit/cardcrawl/relics/MawBank.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::RoomClass;

/// `MawBank`.
pub struct MawBank;

/// The generated id the class registers under (`RelicId::MawBank`).
pub const ID: RelicId = RelicId::MawBank;

// `new MawBank()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MawBank {
    /// Every override is ported (`onEnterRoom`, `onSpendGold`, `setCounter`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEnterRoom(room)` (:22-27): while not used up, `player.gainGold(12)` (none under
    /// Ectoplasm), in every room; the flash is display.
    fn on_enter_room(g: &mut Game, i: usize) {
        if !g.player.relics[i].used_up {
            // flash(): display
            abstract_player::gain_gold(g, 12);
        }
    }

    /// `onSpendGold()` (:30-35): while not used up, `setCounter(-2)` (spent for good); the flash
    /// is display. `loseGold` calls it in a ShopRoom (track S's call site).
    fn on_spend_gold(g: &mut Game, i: usize) {
        if !g.player.relics[i].used_up {
            // flash(): display
            Self::set_counter(g, i, -2);
        }
    }

    /// `setCounter(setCounter)` (:38-44): the counter, then at -2 `usedUp()` (`grayscale`,
    /// `usedUp`; the description and tips are text, J:relics/AbstractRelic.java:140-147) and the
    /// counter at -2 again.
    fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
        let r = &mut g.player.relics[i];
        r.counter = set_counter;
        if set_counter == -2 {
            r.grayscale = true;
            r.used_up = true;
            r.counter = -2;
        }
    }

    /// `canSpawn()` (:47-49): `(Settings.isEndless || floorNum <= 48) && !(getCurrRoom()
    /// instanceof ShopRoom)`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48 && g.room.class != RoomClass::ShopRoom
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:52-54): the constructor (`new`)
}
