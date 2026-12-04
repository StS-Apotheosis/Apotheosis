//! Java: com/megacrit/cardcrawl/relics/BustedCrown.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BustedCrown`.
pub struct BustedCrown;

/// The generated id the class registers under (`RelicId::BustedCrown`).
pub const ID: RelicId = RelicId::BustedCrown;

// `new BustedCrown()` (:11-13): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:20-22)

impl RelicClass for BustedCrown {
    /// It has no logic in combat; its out-of-combat hooks are ported (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `changeNumberOfCardsInReward(numberOfCards)` (:43-45): two cards fewer.
    fn change_number_of_cards_in_reward(_g: &mut Game, _i: usize, number_of_cards: i32) -> i32 {
        number_of_cards.wrapping_sub(2)
    }

    /// `onEquip()` (:33-35): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:38-40): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   updateDescription (:25-30): text
    //   makeCopy (:48-50): the constructor (`new`)
}
