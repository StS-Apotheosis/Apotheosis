//! Java: com/megacrit/cardcrawl/powers/ReactivePower.java (M5, the Writhing Mass; its ID is
//! "Compulsive").

use crate::actions::Action;
use crate::actions::common::roll_move_action::RollMoveAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::damage_info::DamageInfo;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ReactivePower`.
pub struct ReactivePower;

/// The generated id the class registers under (`PowerId::Compulsive`).
pub const ID: PowerId = PowerId::Compulsive;

/// `new ReactivePower(owner)` (:16-23): the base amount (-1) and BUFF, priority 50;
/// `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.priority = 50;
    p
}

impl PowerClass for ReactivePower {
    /// Ported in full (M5): everything it queues (RollMoveAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAttacked(info, damageAmount)` (:31-42): a hit with an owner, not HP_LOSS or THORNS,
    /// with `0 < damageAmount < owner.currentHealth` (one that leaves it alive: HP is not yet
    /// reduced here) queues a `RollMoveAction(owner)` at the bottom: a new intent (`flash()` is
    /// cosmetic). Returns `damageAmount` unchanged.
    fn on_attacked(g: &mut Game, p: PowerRef, info: &DamageInfo, damage_amount: i32) -> i32 {
        let owner = g.powers[p].owner;
        if info.owner.is_some()
            && info.ty != DamageType::HpLoss
            && info.ty != DamageType::Thorns
            && damage_amount > 0
            && damage_amount < g.core(owner).hp
        {
            let Creature::Monster(m) = owner else {
                unreachable!("ReactivePower casts its owner to AbstractMonster")
            };
            add_to_bottom(g, Action::RollMove(RollMoveAction::new(m)));
        }
        damage_amount
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-28): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated::enums::PowerType;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/ReactivePower.java:16-23): amount -1, BUFF, priority 50.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner);
        assert_eq!(
            (p.id, p.amount, p.ty, p.priority),
            (ID, -1, PowerType::Buff, 50)
        );
    }
}
