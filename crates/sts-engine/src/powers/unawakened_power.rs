//! Java: com/megacrit/cardcrawl/powers/UnawakenedPower.java
//!
//! Awakened One's phase-1 marker (Act 3): no logic of its own (amount -1, the default BUFF
//! type); the rebirth removes it (`AwakenedOne.damage`).

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `UnawakenedPower`.
pub struct UnawakenedPower;

/// The generated id the class registers under (`PowerId::Unawakened`).
pub const ID: PowerId = PowerId::Unawakened;

/// `new UnawakenedPower(owner)` (:13-20): amount -1; the type stays the default BUFF.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for UnawakenedPower {
    /// It creates nothing; no override has logic.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}
