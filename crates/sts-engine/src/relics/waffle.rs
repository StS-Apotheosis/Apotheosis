//! Java: com/megacrit/cardcrawl/relics/Waffle.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Waffle`.
pub struct Waffle;

/// The generated id the class registers under (`RelicId::LeesWaffle`).
pub const ID: RelicId = RelicId::LeesWaffle;

// `new Waffle()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Waffle {
    /// Every override is ported (`onEquip`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:19-22): `increaseMaxHp(7, false)` (healed by 7), then
    /// `player.heal(maxHealth)`: the player's `heal(int)` with its bloodied re-check
    /// (J:characters/AbstractPlayer.java:1775-1784).
    fn on_equip(g: &mut Game, _i: usize) {
        creature::increase_max_hp(g, Creature::Player, 7, false);
        let max = g.player.c.max_hp;
        abstract_player::heal(g, max);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:25-27): the constructor (`new`)
}
