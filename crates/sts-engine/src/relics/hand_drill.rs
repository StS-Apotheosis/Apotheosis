//! Java: com/megacrit/cardcrawl/relics/HandDrill.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::monsters::MonRef;
use crate::powers::vulnerable_power;
use crate::relics::RelicClass;

/// `HandDrill`.
pub struct HandDrill;

/// The generated id the class registers under (`RelicId::HandDrill`).
pub const ID: RelicId = RelicId::HandDrill;

// `new HandDrill()` (:13-15): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for HandDrill {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onBlockBroken(m)` (:23-27): a monster's block broken (`AbstractCreature.brokeBlock`)
    /// queues a RelicAbove placeholder, then `ApplyPowerAction(m, p, VulnerablePower(m, 2,
    /// false), 2)`, both at the bottom.
    fn on_block_broken(g: &mut Game, _i: usize, m: MonRef) {
        // flash: cosmetic
        let mo = Creature::Monster(m);
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let p = vulnerable_power::new(g, mo, 2, false);
        let a = ApplyPowerAction::new(g, Some(mo), Some(Creature::Player), p, 2);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:18-20): text
    //   makeCopy (:30-32): the constructor (`new`)
}
