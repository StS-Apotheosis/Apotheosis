//! Java: com/megacrit/cardcrawl/relics/HappyFlower.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `HappyFlower`.
pub struct HappyFlower;

/// The generated id the class registers under (`RelicId::HappyFlower`).
pub const ID: RelicId = RelicId::HappyFlower;

// `new HappyFlower()` (:14-16): `Relic::make_copy` builds the object from the jar dump.

// Private helpers (text only, not ported):
//   setDescription(AbstractPlayer.PlayerClass c) (:23-25)

impl RelicClass for HappyFlower {
    /// Ported in full (its acquisition's `onEquip` too).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:41-54): also at battle start (J:rooms/AbstractRoom.java:272). A
    /// counter still at -1 (never equipped: a spec's default) jumps to 1. Every third turn, one
    /// energy at the bottom. The increments are Java int arithmetic.
    fn at_turn_start(g: &mut Game, i: usize) {
        let r = &mut g.player.relics[i];
        if r.counter == -1 {
            r.counter = r.counter.wrapping_add(2);
        } else {
            r.counter = r.counter.wrapping_add(1);
        }
        if r.counter == 3 {
            r.counter = 0;
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
    }

    /// `onEquip()` (:36-38): `counter = 0` (the constructor's -1 reads as never counted). A combat
    /// spec grants relics without it (DESIGN §7.8 step 3) and may set the counter.
    fn on_equip(g: &mut Game, i: usize) {
        g.player.relics[i].counter = 0;
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:19-21): text
    //   updateDescription (:28-33): text
    //   makeCopy (:57-59): the constructor (`new`)
}
