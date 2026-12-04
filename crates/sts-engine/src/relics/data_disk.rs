//! Java: com/megacrit/cardcrawl/relics/DataDisk.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::powers::focus_power;
use crate::relics::RelicClass;

/// `DataDisk`.
pub struct DataDisk;

/// The generated id the class registers under (`RelicId::DataDisk`).
pub const ID: RelicId = RelicId::DataDisk;

// `new DataDisk()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for DataDisk {
    /// Everything it creates (ApplyPowerAction, FocusPower, RelicAboveCreatureAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-26).
    fn at_battle_start(g: &mut Game, _i: usize) {
        // flash: cosmetic
        let p = Some(Creature::Player);
        let f = focus_power::new(Creature::Player, 1);
        let a = ApplyPowerAction::new(g, p, p, f, 1);
        add_to_top(g, Action::ApplyPower(a));
        // :25 RelicAboveCreatureAction at the top: a cosmetic placeholder holds its queue slot.
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:29-31): the constructor (`new`)
}
