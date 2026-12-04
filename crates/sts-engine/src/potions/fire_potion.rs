//! Java: com/megacrit/cardcrawl/potions/FirePotion.java

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{self, DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PotionId;
use crate::potions::{self, PotionClass};

/// `FirePotion`.
pub struct FirePotion;

/// The generated id the class registers under (`PotionId::FirePotion`).
pub const ID: PotionId = PotionId::FirePotion;

// `new FirePotion()` (:16-20): built by `potions::new`
// (`PotionHelper.getPotion`); rarity, `isThrown` and `targetRequired` are the jar dump
// (`PotionDef`), and its field initialisers, if any, are `new_data` below.

impl PotionClass for FirePotion {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `use(target)` (:31-35).
    fn use_(g: &mut Game, slot: usize, target: Option<Creature>) {
        let potency = potions::potency(g, slot);
        let t = target.expect("a thrown potion's target (targetRequired)");
        let mut info = DamageInfo::new(Some(Creature::Player), potency, DamageType::Thorns);
        damage_info::apply_enemy_powers_only(g, &mut info, t);
        // AttackEffect.FIRE: display
        let a = DamageAction::new(g, Some(t), DamageInfoRef::Owned(info));
        add_to_bottom(g, Action::Damage(a));
    }

    // Overrides with no logic to port:
    //   initializeData (:23-28): text and potency (`getPotency`)
    //   getPotency (:38-40): the A0 potency is `PotionDef::potency` (`potions::get_potency`)
    //   makeCopy (:43-45): the constructor (`new`)
}
