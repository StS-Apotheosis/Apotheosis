//! Java: com/megacrit/cardcrawl/orbs/Dark.java

use crate::actions::Action;
use crate::actions::common::attack_damage_random_enemy_action::AttackEffect;
use crate::actions::common::dark_orb_evoke_action::DarkOrbEvokeAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::{OrbId, PowerId};
use crate::orbs::{self, Orb, OrbClass};

/// `Dark`.
pub struct Dark;

/// The generated id the class registers under (`OrbId::Dark`).
pub const ID: OrbId = OrbId::Dark;

// Fields the oracle gate's `UNDECLARED_ALLOWED` (xtask/src/oracle_gate.rs) lists,
// with its reason, so not declared:
//   vfxTimer: float

// `new Dark()` (:29-39): `construct` below; `orbs::new` builds a class by its id.

impl OrbClass for Dark {
    /// Ported in full (the multi-character port's S10 orb unit), with DarkOrbEvokeAction.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `new Dark()` (:29-39): the constructor.
    fn construct(g: &Game) -> Orb {
        let mut orb = Orb {
            id: ID,
            base_evoke_amount: 6,
            evoke_amount: 6,
            base_passive_amount: 6,
            passive_amount: 6,
        };
        Self::update_description(g, &mut orb);
        orb
    }

    /// `updateDescription()` (:42-45).
    fn update_description(g: &Game, orb: &mut Orb) {
        Self::apply_focus(g, orb);
        // description: text
    }

    /// `onEvoke()` (:48-53).
    fn on_evoke(g: &mut Game, slot: usize) {
        let evoke_amount = g.player.orbs.as_slice()[slot].evoke_amount;
        let info = DamageInfo::new(Some(Creature::Player), evoke_amount, DamageType::Thorns);
        let a = DarkOrbEvokeAction::new(g, info, AttackEffect::Fire);
        add_to_top(g, Action::DarkOrbEvoke(a));
    }

    /// `onEndOfTurn()` (:56-65).
    fn on_end_of_turn(g: &mut Game, slot: usize) {
        // speedTime (:57-60): the VFXAction's duration, 0 under FAST_MODE
        // VFXAction(new OrbFlareEffect(this, DARK), speedTime)
        add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
        let orb = &mut g.player.orbs.as_mut_slice()[slot];
        orb.evoke_amount = orb.evoke_amount.wrapping_add(orb.passive_amount);
        orbs::update_description(g, slot);
    }

    /// `triggerEvokeAnimation()` (:68-71).
    fn trigger_evoke_animation(_g: &mut Game, _slot: usize) {
        // sound "ORB_DARK_EVOKE"; DarkOrbActivateEffect: cosmetic
    }

    /// `applyFocus()` (:74-81).
    fn apply_focus(g: &Game, orb: &mut Orb) {
        // The passive amount alone: the evoke amount is what the orb has gathered.
        match creature::get_power(g, Creature::Player, PowerId::Focus) {
            Some(power) => {
                let amount = g.powers[power].amount;
                orb.passive_amount = orb.base_passive_amount.wrapping_add(amount).max(0);
            }
            None => {
                orb.passive_amount = orb.base_passive_amount;
            }
        }
    }

    // Overrides with no logic to port:
    //   updateAnimation (:84-92): animation (rendering)
    //   render (:95-157): rendering
    //   renderText (:160-179): rendering
    //   playChannelSFX (:182-184): sound
    //   makeCopy (:187-189): the constructor (`new`)
}
