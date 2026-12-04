//! Java: com/megacrit/cardcrawl/stances/DivinityStance.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::StanceId;
use crate::stances::StanceClass;

/// `DivinityStance`.
pub struct DivinityStance;

/// The generated id the class registers under (`StanceId::Divinity`).
pub const ID: StanceId = StanceId::Divinity;

// `new DivinityStance()` (:23-27): built by `stances::new`, by its id (derived by the list).

impl StanceClass for DivinityStance {
    /// Everything it creates (ChangeStanceAction, GainEnergyAction) is ported.
    const PORTED: bool = true;

    /// `atStartOfTurn()` (:47-49): back to Neutral, at the bottom of the queue.
    fn at_start_of_turn(g: &mut Game) {
        let a = ChangeStanceAction::new(StanceId::Neutral);
        add_to_bottom(g, Action::ChangeStance(a));
    }

    /// `atDamageGive(damage, type)` (:52-54): `damage * 3.0F` for NORMAL damage.
    fn at_damage_give(damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage * 3.0
        } else {
            damage
        }
    }

    /// `onEnterStance()` (:62-72): three energy at the bottom of the queue (:71). The idle
    /// loop's sound, the BorderFlashEffect and the StanceChangeParticleGenerator on
    /// `effectsQueue` are sound and display.
    fn on_enter_stance(g: &mut Game) {
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(3)));
    }

    /// `onExitStance()` (:75-77): `stopIdleSfx()`, sound.
    fn on_exit_stance(_g: &mut Game) {}

    // Overrides with no logic to port:
    //   updateAnimation (:30-44): animation (rendering)
    //   updateDescription (:57-59): text
    //   stopIdleSfx (:80-85): sound
}
