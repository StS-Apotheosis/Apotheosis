//! Java: com/megacrit/cardcrawl/relics/CeramicFish.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `CeramicFish`.
pub struct CeramicFish;

/// The generated id the class registers under (`RelicId::CeramicFish`).
pub const ID: RelicId = RelicId::CeramicFish;

// `new CeramicFish()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

// `use()` (:20-28), a copy of Omamori's charge count, has no caller: the obtain effects call
// `use()` on `getRelic("Omamori")` only (J:vfx/FastCardObtainEffect.java:16-20).

impl RelicClass for CeramicFish {
    /// Every override is ported (`onObtainCard`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onObtainCard(c)` (:31-33): `player.gainGold(9)`.
    fn on_obtain_card(g: &mut Game, _i: usize, _c: CardRef) {
        abstract_player::gain_gold(g, 9);
    }

    /// `canSpawn()` (:36-38): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:41-43): the constructor (`new`)
}
