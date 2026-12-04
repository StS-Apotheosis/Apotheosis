//! Java: com/megacrit/cardcrawl/powers/FadingPower.java (M5, the Transient).

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::suicide_action::SuicideAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `FadingPower`.
pub struct FadingPower;

/// The generated id the class registers under (`PowerId::Fading`).
pub const ID: PowerId = PowerId::Fading;

/// `new FadingPower(owner, turns)` (:18-25): `amount = turns`, the base BUFF and priority;
/// `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature, turns: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = turns;
    p
}

impl PowerClass for FadingPower {
    /// Ported in full (M5): everything it queues (VFXAction, SuicideAction, ReducePowerAction)
    /// is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `duringTurn()` (:37-45), after the owner's `takeTurn` (`applyTurnPowers`,
    /// J:actions/GameActionManager.java:336-360). At amount 1 with the owner not dying: the
    /// `VFXAction(ExplosionSmallEffect, 0.1F)` (a queue slot) and `SuicideAction(owner)` (relics
    /// triggered): the owner dies in its own turn. Otherwise a `ReducePowerAction(owner, owner,
    /// "Fading", 1)`; `updateDescription` is text.
    fn during_turn(g: &mut Game, p: PowerRef) {
        let (amount, owner) = (g.powers[p].amount, g.powers[p].owner);
        if amount == 1 && !g.core(owner).is_dying {
            add_to_bottom(g, Action::cosmetic(CosmeticClass::Vfx));
            let Creature::Monster(m) = owner else {
                unreachable!("FadingPower casts its owner to AbstractMonster")
            };
            add_to_bottom(g, Action::Suicide(SuicideAction::new(m, true)));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:28-34): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/FadingPower.java:18-25): `amount = turns`, the base BUFF and priority.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner, 5);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, owner, 5, PowerType::Buff, 5)
        );
    }
}
