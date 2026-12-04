//! Java: com/megacrit/cardcrawl/powers/BackAttackPower.java
//!
//! The marker a monster behind the player gets while the player is Surrounded (Act 4): core's
//! `AbstractMonster.applyPowers` applies it and multiplies the monster's damage by 1.5
//! (`monsters::abstract_monster::apply_powers`); `removeSurroundedPower`, Spire Shield's and
//! Spire Spear's `die` and Smoke Bomb's `canUse` read it. It has no hook of its own.

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerCtor};

/// `BackAttackPower`.
pub struct BackAttackPower;

/// The generated id the class registers under (`PowerId::BackAttack`).
pub const ID: PowerId = PowerId::BackAttack;

/// `new BackAttackPower(owner)` (:14-26): BUFF, `amount = -1`; `updateDescription` is text, and
/// the region by the owner's side of the screen (`hb.cX < WIDTH / 2`) is an image.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.ty = PowerType::Buff;
    p.amount = -1;
    p
}

impl PowerClass for BackAttackPower {
    /// Ported in full (A4-M): the class has no logic of its own.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// [`PowerClass::ctor`]: `new BackAttackPower(owner)` (no amount) for core's
    /// `AbstractMonster.applyBackAttack` (J:monsters/AbstractMonster.java:1186-1213).
    fn ctor() -> Option<PowerCtor> {
        Some(PowerCtor(|owner, _amount| new(owner)))
    }

    // Overrides with no logic to port:
    //   updateDescription (:29-31): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monsters::MonRef;

    /// :14-26: BUFF, amount -1, the base priority.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(1));
        let p = new(owner);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority),
            (ID, owner, -1, PowerType::Buff, 5)
        );
    }
}
