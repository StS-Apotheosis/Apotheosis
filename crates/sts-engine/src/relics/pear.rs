//! Java: com/megacrit/cardcrawl/relics/Pear.java

use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Pear`.
pub struct Pear;

/// The generated id the class registers under (`RelicId::Pear`).
pub const ID: RelicId = RelicId::Pear;

// `new Pear()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Pear {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:20-22): `player.increaseMaxHp(10, true)` (healed by as much).
    fn on_equip(g: &mut Game, _i: usize) {
        creature::increase_max_hp(g, Creature::Player, 10, true);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:25-27): the constructor (`new`)
}
