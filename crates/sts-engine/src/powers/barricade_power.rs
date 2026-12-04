//! Java: com/megacrit/cardcrawl/powers/BarricadePower.java
//!
//! No hooks: the block it keeps is read by `hasPower("Barricade")` in core
//! (J:actions/GameActionManager.java:394 for the player, J:monsters/MonsterGroup.java:95 for
//! monsters).

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `BarricadePower`.
pub struct BarricadePower;

/// The generated id the class registers under (`PowerId::Barricade`).
pub const ID: PowerId = PowerId::Barricade;

/// `new BarricadePower(owner)` (:13-20).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for BarricadePower {
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:23-29): text
}
