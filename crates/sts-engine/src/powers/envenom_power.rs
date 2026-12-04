//! Java: com/megacrit/cardcrawl/powers/EnvenomPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, poison_power};

/// `EnvenomPower`.
pub struct EnvenomPower;

/// The generated id the class registers under (`PowerId::Envenom`).
pub const ID: PowerId = PowerId::Envenom;

/// `new EnvenomPower(owner, newAmount)` (:15-22).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for EnvenomPower {
    /// Everything it creates (Poison through ApplyPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttack(info, damageAmount, target)` (:30-35).
    fn on_attack(g: &mut Game, p: PowerRef, info: &DamageInfo, d: i32, target: Creature) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        // :31
        if d > 0 && target != owner && info.ty == DamageType::Normal {
            // :32 flash(): cosmetic
            // :33: the `isFast` flag only matters when `Settings.FAST_MODE` is off (J:actions/common/ApplyPowerAction.java:32-34)
            let pw = poison_power::new(target, owner, amount);
            let a = ApplyPowerAction::new(g, Some(target), Some(owner), pw, amount);
            add_to_top(g, Action::ApplyPower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-27): text
}
