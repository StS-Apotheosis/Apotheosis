//! Java: com/megacrit/cardcrawl/relics/Strawberry.java

use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Strawberry`.
pub struct Strawberry;

/// The generated id the class registers under (`RelicId::Strawberry`).
pub const ID: RelicId = RelicId::Strawberry;

// `new Strawberry()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Strawberry {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:20-22): `player.increaseMaxHp(7, true)` (healed by as much).
    fn on_equip(g: &mut Game, _i: usize) {
        creature::increase_max_hp(g, Creature::Player, 7, true);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:25-27): the constructor (`new`)
}
