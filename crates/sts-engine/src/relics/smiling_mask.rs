//! Java: com/megacrit/cardcrawl/relics/SmilingMask.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::RoomClass;

/// `SmilingMask`.
pub struct SmilingMask;

/// The generated id the class registers under (`RelicId::SmilingMask`).
pub const ID: RelicId = RelicId::SmilingMask;

// `new SmilingMask()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SmilingMask {
    /// Every override is ported (`canSpawn`; `onEnterRoom` is the glow); its purge price is
    /// `hasRelic("Smiling Mask")` in the shop (track S).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `canSpawn()` (:32-34): `(Settings.isEndless || floorNum <= 48) && !(getCurrRoom()
    /// instanceof ShopRoom)`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48 && g.room.class != RoomClass::ShopRoom
    }

    // Overrides with no logic to port:
    //   onEnterRoom (:20-27): `pulse` in a ShopRoom, else off (the glow; the flash)
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:37-39): the constructor (`new`)
}
