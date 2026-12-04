//! Java: com/megacrit/cardcrawl/relics/Torii.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Torii`.
pub struct Torii;

/// The generated id the class registers under (`RelicId::Torii`).
pub const ID: RelicId = RelicId::Torii;

// `new Torii()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Torii {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttacked(info, damageAmount)` (:21-33): an owned hit (not HP_LOSS or THORNS) of 2-5
    /// after block and the earlier hooks becomes 1, with a RelicAbove placeholder at the bottom.
    fn on_attacked(g: &mut Game, _i: usize, info: &DamageInfo, d: i32) -> i32 {
        if info.owner.is_some()
            && info.ty != DamageType::HpLoss
            && info.ty != DamageType::Thorns
            && d > 1
            && d <= 5
        {
            // flash: cosmetic
            add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
            1
        } else {
            d
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:36-38): the constructor (`new`)
}
