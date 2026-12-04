//! Java: com/megacrit/cardcrawl/orbs/Lightning.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::defect::lightning_orb_evoke_action::LightningOrbEvokeAction;
use crate::actions::defect::lightning_orb_passive_action::LightningOrbPassiveAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::{OrbId, PowerId};
use crate::orbs::{Orb, OrbClass};

/// `Lightning`.
pub struct Lightning;

/// The generated id the class registers under (`OrbId::Lightning`).
pub const ID: OrbId = OrbId::Lightning;

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   vfxTimer: float

// `new Lightning()` (:35-46): `construct` below; `orbs::new` builds a class by its id.

// Private helpers, in source order:
//   triggerPassiveEffect(DamageInfo info, boolean hitAll) (:82-118): dead, nothing in the jar
//   calls it (`onEndOfTurn` queues LightningOrbPassiveAction, which holds the same logic)

impl OrbClass for Lightning {
    /// Ported in full (the multi-character port's S10 orb unit), with everything it queues
    /// (LightningOrbEvokeAction, LightningOrbPassiveAction).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `new Lightning()` (:35-46): the constructor.
    fn construct(g: &Game) -> Orb {
        let mut orb = Orb {
            id: ID,
            base_evoke_amount: 8,
            evoke_amount: 8,
            base_passive_amount: 3,
            passive_amount: 3,
        };
        Self::update_description(g, &mut orb);
        // angle = MathUtils.random(360.0F): the unseeded stream, render
        orb
    }

    /// `updateDescription()` (:49-52).
    fn update_description(g: &Game, orb: &mut Orb) {
        Self::apply_focus(g, orb);
        // description: text
    }

    /// `onEvoke()` (:55-63).
    fn on_evoke(g: &mut Game, slot: usize) {
        let evoke_amount = g.player.orbs.as_slice()[slot].evoke_amount;
        let info = DamageInfo::new(Some(Creature::Player), evoke_amount, DamageType::Thorns);
        if has_power(g, Creature::Player, PowerId::Electro) {
            let a = LightningOrbEvokeAction::new(info, true);
            add_to_top(g, Action::LightningOrbEvoke(a));
        } else {
            let a = LightningOrbEvokeAction::new(info, false);
            add_to_top(g, Action::LightningOrbEvoke(a));
        }
    }

    /// `onEndOfTurn()` (:66-80).
    fn on_end_of_turn(g: &mut Game, slot: usize) {
        let orb = g.player.orbs.as_slice()[slot];
        let info = DamageInfo::new(
            Some(Creature::Player),
            orb.passive_amount,
            DamageType::Thorns,
        );
        if has_power(g, Creature::Player, PowerId::Electro) {
            // speedTime (:68-71): the VFXAction's duration, 0 under FAST_MODE
            // VFXAction(new OrbFlareEffect(this, LIGHTNING), speedTime)
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            let a = LightningOrbEvokeAction::new(info, true);
            add_to_bottom(g, Action::LightningOrbEvoke(a));
        } else {
            // The action holds `this`, the orb in its slot, by value (it reads it for the
            // flare effect alone).
            let a = LightningOrbPassiveAction::new(info, orb, false);
            add_to_bottom(g, Action::LightningOrbPassive(a));
        }
    }

    /// `triggerEvokeAnimation()` (:121-124).
    fn trigger_evoke_animation(_g: &mut Game, _slot: usize) {
        // sound "ORB_LIGHTNING_EVOKE"; LightningOrbActivateEffect: cosmetic
    }

    // Overrides with no logic to port:
    //   updateAnimation (:127-139): animation (rendering)
    //   render (:142-204): rendering
    //   playChannelSFX (:207-209): sound
    //   makeCopy (:212-214): the constructor (`new`)
}
