//! Java: com/megacrit/cardcrawl/powers/RegrowPower.java (M5, the Darklings). It has no hook: the
//! Darklings' revive is their own code (J:monsters/beyond/Darkling.java:114-127, 187-229); the
//! power only marks them (its `ID` is "Life Link").

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `RegrowPower`.
pub struct RegrowPower;

/// The generated id the class registers under (`PowerId::LifeLink`).
pub const ID: PowerId = PowerId::LifeLink;

/// `new RegrowPower(owner)` (:13-20): the base amount (-1) and priority, type BUFF;
/// `updateDescription` and `loadRegion` are text and images.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for RegrowPower {
    /// Ported in full (M5): no hooks.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monsters::MonRef;

    /// Java-cited (J:powers/RegrowPower.java:13-20; J:powers/AbstractPower.java:52-54): amount
    /// -1, BUFF, priority 5.
    #[test]
    fn constructor() {
        let owner = Creature::Monster(MonRef(0));
        let p = new(owner);
        assert_eq!(
            (p.id, p.owner, p.amount, p.ty, p.priority, p.is_turn_based),
            (ID, owner, -1, PowerType::Buff, 5, false)
        );
    }
}
