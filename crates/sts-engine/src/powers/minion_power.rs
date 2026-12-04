//! Java: com/megacrit/cardcrawl/powers/MinionPower.java (M5, Gremlin Leader's gremlins). It has no
//! hook: its readers test the id (`hasPower("Minion")`: Feed and Hand of Greed's kill rule, the
//! env's `minion` column).

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `MinionPower`.
pub struct MinionPower;

/// The generated id the class registers under (`PowerId::Minion`).
pub const ID: PowerId = PowerId::Minion;

/// `new MinionPower(owner)` (:13-20): the base amount (-1) and priority, type BUFF;
/// `updateDescription` and `loadRegion` are text and images. `owner` is whatever the caller
/// passes: Gremlin Leader's `usePreBattleAction` passes the leader itself
/// (J:monsters/city/GremlinLeader.java:90), SummonGremlinAction the gremlin (owner is not
/// dumped, canonical_state.md §9.2, and nothing reads it here).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for MinionPower {
    /// Ported in full (M5): no hooks.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Java-cited (J:powers/MinionPower.java:13-20; J:powers/AbstractPower.java:52-54): amount
    /// -1, BUFF, priority 5.
    #[test]
    fn constructor() {
        let p = new(Creature::Player);
        assert_eq!(
            (p.id, p.amount, p.ty, p.priority, p.is_turn_based),
            (ID, -1, PowerType::Buff, 5, false)
        );
    }
}
