//! Java: com/megacrit/cardcrawl/orbs/Frost.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::OrbId;
use crate::orbs::{Orb, OrbClass};

/// `Frost`.
pub struct Frost;

/// The generated id the class registers under (`OrbId::Frost`).
pub const ID: OrbId = OrbId::Frost;

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   hFlip1: boolean
//   hFlip2: boolean
//   vfxTimer: float
//   vfxIntervalMin: float
//   vfxIntervalMax: float

// `new Frost()` (:26-37): `construct` below; `orbs::new` builds a class by its id.

impl OrbClass for Frost {
    /// Ported in full (the multi-character port's S10 orb unit).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `new Frost()` (:26-37): the constructor.
    fn construct(g: &Game) -> Orb {
        // hFlip1, hFlip2 = MathUtils.randomBoolean(): the unseeded stream, render
        let mut orb = Orb {
            id: ID,
            base_evoke_amount: 5,
            evoke_amount: 5,
            base_passive_amount: 2,
            passive_amount: 2,
        };
        Self::update_description(g, &mut orb);
        orb
    }

    /// `updateDescription()` (:40-43).
    fn update_description(g: &Game, orb: &mut Orb) {
        Self::apply_focus(g, orb);
        // description: text
    }

    /// `onEvoke()` (:46-48).
    fn on_evoke(g: &mut Game, slot: usize) {
        let evoke_amount = g.player.orbs.as_slice()[slot].evoke_amount;
        let a = GainBlockAction::new(Some(Creature::Player), Some(Creature::Player), evoke_amount);
        add_to_top(g, Action::GainBlock(a));
    }

    /// `onEndOfTurn()` (:66-74).
    fn on_end_of_turn(g: &mut Game, slot: usize) {
        // speedTime (:67-70): the VFXAction's duration, 0 under FAST_MODE
        // VFXAction(new OrbFlareEffect(this, FROST), speedTime)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let passive_amount = g.player.orbs.as_slice()[slot].passive_amount;
        let a = GainBlockAction::new_fast(
            Some(Creature::Player),
            Some(Creature::Player),
            passive_amount,
            true,
        );
        add_to_bottom(g, Action::GainBlock(a));
    }

    /// `triggerEvokeAnimation()` (:77-80).
    fn trigger_evoke_animation(_g: &mut Game, _slot: usize) {
        // sound "ORB_FROST_EVOKE"; FrostOrbActivateEffect: cosmetic
    }

    // Overrides with no logic to port:
    //   updateAnimation (:51-63): animation (rendering)
    //   render (:83-141): rendering
    //   playChannelSFX (:144-146): sound
    //   makeCopy (:149-151): the constructor (`new`)
}
