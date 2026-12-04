//! Java: com/megacrit/cardcrawl/powers/ThieveryPower.java

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `ThieveryPower`.
pub struct ThieveryPower;

/// The generated id the class registers under (`PowerId::Thievery`).
pub const ID: PowerId = PowerId::Thievery;

/// `new ThieveryPower(owner, stealAmount)` (:13-20): `amount = stealAmount`. A display power:
/// the steal itself is the Looter's `DamageAction(…, goldAmt)`.
pub fn new(owner: Creature, steal_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = steal_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for ThieveryPower {
    /// No hooks; ported in full (T5).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}
