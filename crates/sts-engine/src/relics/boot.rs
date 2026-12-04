//! Java: com/megacrit/cardcrawl/relics/Boot.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Boot`.
pub struct Boot;

/// The generated id the class registers under (`RelicId::Boot`).
pub const ID: RelicId = RelicId::Boot;

// `new Boot()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Boot {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttackToChangeDamage(info, damageAmount)` (:21-31): an owned hit (not HP_LOSS or
    /// THORNS) of 1-4 after block becomes 5, with a RelicAbove placeholder at the bottom.
    fn on_attack_to_change_damage(g: &mut Game, _i: usize, info: &DamageInfo, d: i32) -> i32 {
        if info.owner.is_some()
            && info.ty != DamageType::HpLoss
            && info.ty != DamageType::Thorns
            && d > 0
            && d < 5
        {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            5
        } else {
            d
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:34-36): the constructor (`new`)
}
