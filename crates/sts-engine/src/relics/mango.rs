//! Java: com/megacrit/cardcrawl/relics/Mango.java

use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Mango`.
pub struct Mango;

/// The generated id the class registers under (`RelicId::Mango`).
pub const ID: RelicId = RelicId::Mango;

// `new Mango()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Mango {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:20-22): `player.increaseMaxHp(14, true)` (healed by as much).
    fn on_equip(g: &mut Game, _i: usize) {
        creature::increase_max_hp(g, Creature::Player, 14, true);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:25-27): the constructor (`new`)
}
