//! Java: com/megacrit/cardcrawl/relics/Sundial.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Sundial`.
pub struct Sundial;

/// The generated id the class registers under (`RelicId::Sundial`).
pub const ID: RelicId = RelicId::Sundial;

// `new Sundial()` (:13-15): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:22-24)

impl RelicClass for Sundial {
    /// Ported in full (its acquisition's `onEquip` too).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onShuffle()` (:32-40): every third shuffle, two energy at the bottom. `counter++` is a
    /// Java int increment (a spec's default -1 reaches 3 after four shuffles).
    fn on_shuffle(g: &mut Game, i: usize) {
        let r = &mut g.player.relics[i];
        r.counter = r.counter.wrapping_add(1);
        if r.counter == 3 {
            r.counter = 0;
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(2)));
        }
    }

    /// `onEquip()` (:27-29): `counter = 0` (the constructor's -1 reads as never counted). A combat
    /// spec grants relics without it (DESIGN §7.8 step 3) and may set the counter.
    fn on_equip(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:43-45): the constructor (`new`)
}
