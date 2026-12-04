//! Java: com/megacrit/cardcrawl/orbs/Plasma.java

use crate::actions::Action;
use crate::actions::common::gain_energy_action::GainEnergyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::OrbId;
use crate::orbs::{Orb, OrbClass};

/// `Plasma`.
pub struct Plasma;

/// The generated id the class registers under (`OrbId::Plasma`).
pub const ID: OrbId = OrbId::Plasma;

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   vfxTimer: float
//   vfxIntervalMin: float
//   vfxIntervalMax: float

// `new Plasma()` (:29-40): `construct` below; `orbs::new` builds a class by its id.

impl OrbClass for Plasma {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `new Plasma()` (:29-40): the constructor.
    fn construct(g: &Game) -> Orb {
        let mut orb = Orb {
            id: ID,
            base_evoke_amount: 2,
            evoke_amount: 2,
            base_passive_amount: 1,
            passive_amount: 1,
        };
        Self::update_description(g, &mut orb);
        // angle = MathUtils.random(360.0F): the unseeded stream, render
        orb
    }

    /// `updateDescription()` (:43-46).
    fn update_description(g: &Game, orb: &mut Orb) {
        // The base `applyFocus()`, which leaves a Plasma its base amounts.
        Self::apply_focus(g, orb);
        // description: text
    }

    /// `onEvoke()` (:49-51).
    fn on_evoke(g: &mut Game, slot: usize) {
        let evoke_amount = g.player.orbs.as_slice()[slot].evoke_amount;
        add_to_top(g, Action::GainEnergy(GainEnergyAction::new(evoke_amount)));
    }

    /// `onStartOfTurn()` (:54-57).
    fn on_start_of_turn(g: &mut Game, slot: usize) {
        // VFXAction(new OrbFlareEffect(this, PLASMA), 0.1F)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let passive_amount = g.player.orbs.as_slice()[slot].passive_amount;
        add_to_bottom(g, Action::GainEnergy(GainEnergyAction::new(passive_amount)));
    }

    /// `triggerEvokeAnimation()` (:60-63).
    fn trigger_evoke_animation(_g: &mut Game, _slot: usize) {
        // sound "ORB_PLASMA_EVOKE"; PlasmaOrbActivateEffect: cosmetic
    }

    // Overrides with no logic to port:
    //   updateAnimation (:66-74): animation (rendering)
    //   render (:77-120): rendering
    //   renderText (:123-135): rendering
    //   playChannelSFX (:138-140): sound
    //   makeCopy (:143-145): the constructor (`new`)
}
