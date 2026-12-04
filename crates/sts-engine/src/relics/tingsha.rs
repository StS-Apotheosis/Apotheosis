//! Java: com/megacrit/cardcrawl/relics/Tingsha.java

use crate::actions::Action;
use crate::actions::common::damage_random_enemy_action::DamageRandomEnemyAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Tingsha`.
pub struct Tingsha;

/// The generated id the class registers under (`RelicId::Tingsha`).
pub const ID: RelicId = RelicId::Tingsha;

// `new Tingsha()` (:16-18): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Tingsha {
    /// Everything it creates (RelicAboveCreatureAction, DamageRandomEnemyAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onManualDiscard()` (:26-31).
    fn on_manual_discard(g: &mut Game, _i: usize) {
        // flash, the TINGSHA sound: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // :30 `new DamageInfo(player, 3, THORNS)`; AttackEffect.FIRE: cosmetic
        let info = DamageInfo::new(Some(Creature::Player), 3, DamageType::Thorns);
        add_to_bottom(
            g,
            Action::DamageRandomEnemy(DamageRandomEnemyAction::new(info)),
        );
    }

    /// `update()` (:34-40).
    fn update(_g: &mut Game, _i: usize) {
        // :35 `super.update()` is `relics::update`, which runs before this body. :36-39 a
        // click on the hovered relic plays a sound at an unseeded `MathUtils.random` pitch
        // and flashes: input and display only, no logic.
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:21-23): text
    //   makeCopy (:43-45): the constructor (`new`)
}
