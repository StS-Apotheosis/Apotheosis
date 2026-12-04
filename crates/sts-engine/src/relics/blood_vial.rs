//! Java: com/megacrit/cardcrawl/relics/BloodVial.java

use crate::actions::Action;
use crate::actions::common::heal_action::HealAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BloodVial`.
pub struct BloodVial;

/// The generated id the class registers under (`RelicId::BloodVial`).
pub const ID: RelicId = RelicId::BloodVial;

// `new BloodVial()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for BloodVial {
    /// Ported in full (M2 T1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:21-25): both to the top, so the heal (duration 0.0F) runs first.
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let p = Some(Creature::Player);
        add_to_top(g, Action::Heal(HealAction::with_duration(p, p, 2, 0.0)));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:28-30): the constructor (`new`)
}
