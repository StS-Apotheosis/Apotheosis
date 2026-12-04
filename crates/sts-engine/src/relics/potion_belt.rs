//! Java: com/megacrit/cardcrawl/relics/PotionBelt.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `PotionBelt`.
pub struct PotionBelt;

/// The generated id the class registers under (`RelicId::PotionBelt`).
pub const ID: RelicId = RelicId::PotionBelt;

// `new PotionBelt()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PotionBelt {
    /// No combat logic: its two overrides are acquisition and the relic pools.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:20-24): `potionSlots += 2`, then two `PotionSlot`s appended (the slots at
    /// `potionSlots - 2` and `potionSlots - 1`: their indices are the list's). A spec states
    /// `potion_slots` itself (the SetupOp never calls `onEquip`, protocol.md §4.5).
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.potion_slots = g.player.potion_slots.wrapping_add(2);
        g.player.potions.push(None);
        g.player.potions.push(None);
    }

    /// `canSpawn()` (:27-29): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:32-34): the constructor (`new`)
}
