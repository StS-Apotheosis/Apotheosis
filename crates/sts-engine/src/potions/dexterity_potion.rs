//! Java: com/megacrit/cardcrawl/potions/DexterityPotion.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};
use crate::powers::dexterity_power;

/// `DexterityPotion`.
pub struct DexterityPotion;

/// The generated id the class registers under (`PotionId::DexterityPotion`).
pub const ID: PotionId = PotionId::DexterityPotion;

// `new DexterityPotion()` (:19-22): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for DexterityPotion {
    /// Everything it creates (ApplyPowerAction, DexterityPower) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:34-38).
    fn use_(g: &mut Game, slot: usize, _target: Option<Creature>) {
        // target = AbstractDungeon.player; FlashAtkImgEffect(SHIELD): display
        let potency = potions::potency(g, slot);
        let p = Some(Creature::Player);
        let d = dexterity_power::new(Creature::Player, potency);
        let a = ApplyPowerAction::new(g, p, p, d, potency);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:25-31): text and potency (`getPotency`)
    //   getPotency (:41-43): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:46-48): the constructor (`new`)
}
