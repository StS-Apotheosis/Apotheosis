//! Java: com/megacrit/cardcrawl/potions/FearPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::vulnerable_power;

/// `FearPotion`.
pub struct FearPotion;

/// The generated id the class registers under (`PotionId::FearPotion`).
pub const ID: PotionId = PotionId::FearPotion;

// `new FearPotion()` (:17-21): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for FearPotion {
    /// Everything it creates (ApplyPowerAction, VulnerablePower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:33-35).
    fn use_(g: &mut Game, slot: usize, target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let t = target.expect("a thrown potion's target (targetRequired)");
        let v = vulnerable_power::new(g, t, potency, false);
        let a = ApplyPowerAction::new(g, Some(t), Some(Creature::Player), v, potency);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:24-30): text and potency (`getPotency`)
    //   getPotency (:38-40): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:43-45): the constructor (`new`)
}
