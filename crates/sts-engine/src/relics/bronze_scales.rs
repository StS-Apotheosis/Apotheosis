//! Java: com/megacrit/cardcrawl/relics/BronzeScales.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::thorns_power;
use crate::relics::RelicClass;

/// `BronzeScales`.
pub struct BronzeScales;

/// The generated id the class registers under (`RelicId::BronzeScales`).
pub const ID: RelicId = RelicId::BronzeScales;

// `new BronzeScales()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for BronzeScales {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:21-24): `ApplyPowerAction(p, p, ThornsPower(p, 3), 3)` on top (no
    /// RelicAbove placeholder).
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let p = thorns_power::new(Creature::Player, 3);
        let a = ApplyPowerAction::new(g, Some(Creature::Player), Some(Creature::Player), p, 3);
        add_to_top(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:27-29): the constructor (`new`)
}
