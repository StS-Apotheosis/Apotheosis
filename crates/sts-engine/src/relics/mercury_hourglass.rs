//! Java: com/megacrit/cardcrawl/relics/MercuryHourglass.java

use crate::actions::Action;
use crate::actions::common::damage_all_enemies_action::DamageAllEnemiesAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::create_damage_matrix;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `MercuryHourglass`.
pub struct MercuryHourglass;

/// The generated id the class registers under (`RelicId::MercuryHourglass`).
pub const ID: RelicId = RelicId::MercuryHourglass;

// `new MercuryHourglass()` (:13-15): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for MercuryHourglass {
    /// Everything it creates (RelicAboveCreatureAction, DamageAllEnemiesAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStart()` (:23-29): also at battle start (J:rooms/AbstractRoom.java:272). 3 THORNS
    /// damage to every enemy (null source), at the bottom.
    fn at_turn_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let damage = create_damage_matrix(g, 3, true);
        // AttackEffect.BLUNT_LIGHT: cosmetic
        let a = DamageAllEnemiesAction::new(None, Some(damage), DamageType::Thorns, false);
        add_to_bottom(g, Action::DamageAllEnemies(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:32-34): the constructor (`new`)
}
