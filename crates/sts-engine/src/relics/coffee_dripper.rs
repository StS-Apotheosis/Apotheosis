//! Java: com/megacrit/cardcrawl/relics/CoffeeDripper.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::ui::campfire::{CampfireOption, CampfireOptionKind};

/// `CoffeeDripper`.
pub struct CoffeeDripper;

/// The generated id the class registers under (`RelicId::CoffeeDripper`).
pub const ID: RelicId = RelicId::CoffeeDripper;

// `new CoffeeDripper()` (:12-14): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:21-23)

impl RelicClass for CoffeeDripper {
    /// It has no logic in combat; its out-of-combat hooks are ported (track E).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onEquip()` (:34-36): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:39-41): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    /// `canUseCampfireOption(option)` (:44-51): false for a `RestOption` itself (`getClass()`'s
    /// name, not a subclass: none in scope), which `updateUsability(false)` also marks unusable
    /// (its `usable` and text; `initializeButtons` then writes `usable = false` itself).
    fn can_use_campfire_option(_g: &Game, _i: usize, option: &CampfireOption) -> bool {
        option.kind != CampfireOptionKind::Rest
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   updateDescription (:26-31): text
    //   makeCopy (:54-56): the constructor (`new`)
}
