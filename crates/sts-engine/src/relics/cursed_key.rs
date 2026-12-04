//! Java: com/megacrit/cardcrawl/relics/CursedKey.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;
use crate::vfx::{self, card_manip::show_card_and_obtain_effect};

/// `CursedKey`.
pub struct CursedKey;

/// The generated id the class registers under (`RelicId::CursedKey`).
pub const ID: RelicId = RelicId::CursedKey;

// `new CursedKey()` (:15-17): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:34-36)

impl RelicClass for CursedKey {
    /// Every override is ported (combat has none; `onChestOpen`, `onEquip`, `onUnequip`). Its
    /// other effect, the closed chest (the CHEST decision), is `hasRelic("Cursed Key")` in the
    /// treasure rooms (track B).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onChestOpen(bossChest)` (:39-44): for a non-boss chest a random curse
    /// (`returnRandomCurse()`: `CardLibrary.getCurse()` on `cardRng`) obtained through a
    /// `ShowCardAndObtainEffect` on `topLevelEffects` (its position is display), then a
    /// `RelicAboveCreatureAction` at the top (a cosmetic placeholder, which `addToTop` drops
    /// outside COMBAT, J:actions/GameActionManager.java:132-136).
    fn on_chest_open(g: &mut Game, _i: usize, boss_chest: bool) {
        if !boss_chest {
            let c = abstract_dungeon::return_random_curse(g);
            let e = show_card_and_obtain_effect::new(g, c);
            vfx::add_to_top_level(g, e);
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    /// `onEquip()` (:55-57): `energy.energyMaster++`. A combat spec obtains its relics without
    /// `onEquip` (`instantObtain(p, slot, false)`, DESIGN §7.8 step 3, on both sides) and sets
    /// `energy_master` itself.
    fn on_equip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_add(1);
    }

    /// `onUnequip()` (:60-62): `energy.energyMaster--`.
    fn on_unequip(g: &mut Game, _i: usize) {
        g.player.energy_master = g.player.energy_master.wrapping_sub(1);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:20-22): text
    //   justEnteredRoom (:25-32): `pulse` in a TreasureRoom, else off (the glow; the flash)
    //   updateDescription (:47-52): text
    //   makeCopy (:65-67): the constructor (`new`)
}
