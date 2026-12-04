//! Java: com/megacrit/cardcrawl/powers/SadisticPower.java
//!
//! Sadistic Nature's: `ApplyPowerAction` calls the source's `onApplyPower` hooks before it
//! applies (J:actions/common/ApplyPowerAction.java:112-114), so a debuff the owner applies to
//! someone else queues `amount` THORNS damage there, unless the target has Artifact at that
//! moment (the Artifact that will then negate the debuff) or the debuff is "Shackled" (Dark
//! Shackles' GainStrengthPower; its Strength loss is a negative StrengthPower, a DEBUFF that does
//! count).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::{Creature, has_power};
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `SadisticPower`.
pub struct SadisticPower;

/// The generated id the class registers under (`PowerId::Sadistic`).
pub const ID: PowerId = PowerId::Sadistic;

/// `new SadisticPower(owner, amount)` (:16-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for SadisticPower {
    /// Everything it creates (DamageAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onApplyPower(power, target, source)` (:31-40): `DamageAction(target, DamageInfo(owner,
    /// amount, THORNS))` at the bottom for a DEBUFF object other than "Shackled", applied by the
    /// owner to another creature without Artifact.
    fn on_apply_power(
        g: &mut Game,
        p: PowerRef,
        power: PowerRef,
        target: Creature,
        source: Creature,
    ) {
        let owner = g.powers[p].owner;
        if g.powers[power].ty == PowerType::Debuff
            && g.powers[power].id != PowerId::Shackled
            && source == owner
            && target != owner
            && !has_power(g, target, PowerId::Artifact)
        {
            // flash: cosmetic
            let amount = g.powers[p].amount;
            let info = DamageInfo::new(Some(owner), amount, DamageType::Thorns);
            // AttackEffect.FIRE: cosmetic
            let a = DamageAction::new(g, Some(target), DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}
