//! Java: com/megacrit/cardcrawl/relics/VioletLotus.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `VioletLotus`.
pub struct VioletLotus;

/// The generated id the class registers under (`RelicId::VioletLotus`).
pub const ID: RelicId = RelicId::VioletLotus;

// `new VioletLotus()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for VioletLotus {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onChangeStance(prevStance, newStance)` (:19-24): one energy at the bottom on leaving
    /// Calm (before Calm's own two, which its `onExitStance` queues after the relics ran).
    fn on_change_stance(
        g: &mut Game,
        _i: usize,
        prev_stance: crate::generated::ids::StanceId,
        new_stance: crate::generated::ids::StanceId,
    ) {
        if prev_stance != new_stance && prev_stance == crate::generated::ids::StanceId::Calm {
            // flash: cosmetic
            add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(1)));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:27-29): the constructor (`new`)
}
