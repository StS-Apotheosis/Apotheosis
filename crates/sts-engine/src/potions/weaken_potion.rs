//! Java: com/megacrit/cardcrawl/potions/WeakenPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::weak_power;

/// `WeakenPotion`.
pub struct WeakenPotion;

/// The generated id the class registers under (`PotionId::WeakPotion`).
pub const ID: PotionId = PotionId::WeakPotion;

// `new WeakenPotion()` (:17-21): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for WeakenPotion {
    /// Everything it creates (ApplyPowerAction, WeakPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:33-35).
    fn use_(g: &mut Game, slot: usize, target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let t = target.expect("a thrown potion's target (targetRequired)");
        let w = weak_power::new(t, potency, false);
        let a = ApplyPowerAction::new(g, Some(t), Some(Creature::Player), w, potency);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:24-30): text and potency (`getPotency`)
    //   getPotency (:38-40): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:43-45): the constructor (`new`)
}
