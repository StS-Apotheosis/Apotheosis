//! Java: com/megacrit/cardcrawl/stances/WrathStance.java

use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::StanceId;
use crate::stances::StanceClass;

/// `WrathStance`.
pub struct WrathStance;

/// The generated id the class registers under (`StanceId::Wrath`).
pub const ID: StanceId = StanceId::Wrath;

// `new WrathStance()` (:21-25): built by `stances::new`, by its id (derived by the list).

impl StanceClass for WrathStance {
    /// It creates nothing.
    const PORTED: bool = true;

    /// `atDamageGive(damage, type)` (:28-30): `damage * 2.0F` for NORMAL damage.
    fn at_damage_give(damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage * 2.0
        } else {
            damage
        }
    }

    /// `atDamageReceive(damage, type)` (:33-35): `damage * 2.0F` for NORMAL damage.
    fn at_damage_receive(damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage * 2.0
        } else {
            damage
        }
    }

    /// `onEnterStance()` (:60-69): the idle loop's sound, a BorderFlashEffect and a
    /// StanceChangeParticleGenerator on `effectsQueue` (sound and display only).
    fn on_enter_stance(_g: &mut Game) {}

    /// `onExitStance()` (:72-74): `stopIdleSfx()`, sound.
    fn on_exit_stance(_g: &mut Game) {}

    // Overrides with no logic to port:
    //   updateAnimation (:38-52): animation (rendering)
    //   updateDescription (:55-57): text
    //   stopIdleSfx (:77-82): sound
}
