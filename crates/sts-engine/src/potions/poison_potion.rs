//! Java: com/megacrit/cardcrawl/potions/PoisonPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::poison_power;

/// `PoisonPotion`.
pub struct PoisonPotion;

/// The generated id the class registers under (`PotionId::PoisonPotion`).
pub const ID: PotionId = PotionId::PoisonPotion;

// `new PoisonPotion()` (:18-23): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for PoisonPotion {
    /// Everything it creates (ApplyPowerAction, PoisonPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:35-37).
    fn use_(g: &mut Game, slot: usize, target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let t = target.expect("a thrown potion's target (targetRequired)");
        let pw = poison_power::new(t, Creature::Player, potency);
        let a = ApplyPowerAction::new(g, Some(t), Some(Creature::Player), pw, potency);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:26-32): text and potency (`getPotency`)
    //   getPotency (:40-42): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:45-47): the constructor (`new`)
}
