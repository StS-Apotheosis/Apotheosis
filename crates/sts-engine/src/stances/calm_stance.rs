//! Java: com/megacrit/cardcrawl/stances/CalmStance.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::game::Game;
use crate::generated::ids::StanceId;
use crate::stances::StanceClass;

/// `CalmStance`.
pub struct CalmStance;

/// The generated id the class registers under (`StanceId::Calm`).
pub const ID: StanceId = StanceId::Calm;

// `new CalmStance()` (:20-24): built by `stances::new`, by its id (derived by the list).

impl StanceClass for CalmStance {
    /// Everything it creates (GainEnergyAction) is ported.
    const PORTED: bool = true;

    /// `onEnterStance()` (:49-57): the idle loop's sound and a BorderFlashEffect on
    /// `effectsQueue` (sound and display only).
    fn on_enter_stance(_g: &mut Game) {}

    /// `onExitStance()` (:60-63): two energy at the bottom of the queue; `stopIdleSfx()` is
    /// sound.
    fn on_exit_stance(g: &mut Game) {
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(2)));
    }

    // Overrides with no logic to port:
    //   updateDescription (:27-29): text
    //   updateAnimation (:32-46): animation (rendering)
    //   stopIdleSfx (:66-71): sound
}
