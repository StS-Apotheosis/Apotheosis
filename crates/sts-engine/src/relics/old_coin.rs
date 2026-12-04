//! Java: com/megacrit/cardcrawl/relics/OldCoin.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::rooms::RoomClass;

/// `OldCoin`.
pub struct OldCoin;

/// The generated id the class registers under (`RelicId::OldCoin`).
pub const ID: RelicId = RelicId::OldCoin;

// `new OldCoin()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for OldCoin {
    /// Every override is ported (`onEquip`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:22-25): `player.gainGold(300)` (none under Ectoplasm); the sound is
    /// display.
    fn on_equip(g: &mut Game, _i: usize) {
        // CardCrawlGame.sound.play("GOLD_GAIN"): display
        abstract_player::gain_gold(g, 300);
    }

    /// `canSpawn()` (:28-30): `(Settings.isEndless || floorNum <= 48) && !(getCurrRoom()
    /// instanceof ShopRoom)`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48 && g.room.class != RoomClass::ShopRoom
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:33-35): the constructor (`new`)
}
