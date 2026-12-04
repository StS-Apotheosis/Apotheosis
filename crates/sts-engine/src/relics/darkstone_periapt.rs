//! Java: com/megacrit/cardcrawl/relics/DarkstonePeriapt.java

use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::enums::CardColor;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `DarkstonePeriapt`.
pub struct DarkstonePeriapt;

/// The generated id the class registers under (`RelicId::DarkstonePeriapt`).
pub const ID: RelicId = RelicId::DarkstonePeriapt;

// `new DarkstonePeriapt()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for DarkstonePeriapt {
    /// Every override is ported (`onObtainCard`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onObtainCard(card)` (:18-27): a CURSE (`card.color`) raises max HP by 6
    /// (`increaseMaxHp(6, true)`; the Hoarder mod's two more are off).
    fn on_obtain_card(g: &mut Game, _i: usize, card: CardRef) {
        if g.cards[card].def().color == CardColor::Curse {
            // ModHelper.isModEnabled("Hoarder"): off
            creature::increase_max_hp(g, Creature::Player, 6, true);
        }
    }

    /// `canSpawn()` (:35-37): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:30-32): text
    //   makeCopy (:40-42): the constructor (`new`)
}
