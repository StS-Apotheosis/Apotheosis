//! Java: com/megacrit/cardcrawl/relics/Ectoplasm.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Ectoplasm`.
pub struct Ectoplasm;

/// The generated id the class registers under (`RelicId::Ectoplasm`).
pub const ID: RelicId = RelicId::Ectoplasm;

// `new Ectoplasm()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:19-21)

impl RelicClass for Ectoplasm {
    /// It has no logic in combat; its out-of-combat hooks are ported (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:32-34): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:37-39): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    /// `canSpawn()` (:42-44): `actNum <= 1`.
    fn can_spawn(g: &Game) -> bool {
        g.act_num <= 1
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   updateDescription (:24-29): text
    //   makeCopy (:47-49): the constructor (`new`)
    // Its other effect, no gold gained, is `hasRelic("Ectoplasm")` in `AbstractPlayer.gainGold`
    // (J:characters/AbstractPlayer.java:799-814).
}
