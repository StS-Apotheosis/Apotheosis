//! Java: com/megacrit/cardcrawl/powers/ExplosivePower.java (M5, the Exploder).

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::suicide_action::SuicideAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ExplosivePower`.
pub struct ExplosivePower;

/// The generated id the class registers under (`PowerId::Explosive`).
pub const ID: PowerId = PowerId::Explosive;

/// `DAMAGE_AMOUNT` (:21): the explosion's damage.
const DAMAGE_AMOUNT: i32 = 30;

/// `new ExplosivePower(owner, damage)` (:23-30): `amount = damage` (the turns left, despite the
/// parameter's name); the base type BUFF and priority; `updateDescription` and `loadRegion` are
/// text and images.
pub fn new(owner: Creature, damage: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = damage;
    p
}

impl PowerClass for ExplosivePower {
    /// Ported in full (M5): everything it queues (VFXAction, SuicideAction, DamageAction,
    /// ReducePowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `duringTurn()` (:42-52), after the owner's `takeTurn` (`applyTurnPowers`,
    /// J:actions/GameActionManager.java:336-360). At amount 1 with the owner not dying: the
    /// `VFXAction(ExplosionSmallEffect, 0.1F)` (a queue slot), `SuicideAction(owner)` (relics
    /// triggered), then a `DamageAction` on the player of `new DamageInfo(owner, 30, THORNS)`
    /// (`superFast`: FAST_MODE waits for nothing either way). THORNS passes DamageAction's cancel
    /// and dying-owner checks although the owner is dying by then (J:actions/common/
    /// DamageAction.java:55-62). Otherwise a `ReducePowerAction(owner, owner, "Explosive", 1)`;
    /// `updateDescription` is text.
    fn during_turn(g: &mut Game, p: PowerRef) {
        let (amount, owner) = (g.powers[p].amount, g.powers[p].owner);
        if amount == 1 && !g.core(owner).is_dying {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            let Creature::Monster(m) = owner else {
                unreachable!("ExplosivePower casts its owner to AbstractMonster")
            };
            add_to_bottom(g, Action::Suicide(SuicideAction::new(m, true)));
            let info = DamageInfo::new(Some(owner), DAMAGE_AMOUNT, DamageType::Thorns);
            let a = DamageAction::new(g, Some(Creature::Player), DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:33-39): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/ExplosivePower.java:23-30): `amount = damage`, the base BUFF and
    /// priority.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner, 3);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, owner, 3, PowerType::Buff, 5)
        );
    }
}
