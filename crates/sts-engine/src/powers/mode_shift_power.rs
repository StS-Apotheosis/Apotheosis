//! Java: com/megacrit/cardcrawl/powers/ModeShiftPower.java

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `ModeShiftPower`.
pub struct ModeShiftPower;

/// The generated id the class registers under (`PowerId::ModeShift`).
pub const ID: PowerId = PowerId::ModeShift;

/// `new ModeShiftPower(owner, newAmount)` (:13-20): the base BUFF, not turn-based. A counter
/// only: The Guardian's `damage` override takes its HP losses off `amount` and switches modes
/// (J:monsters/exordium/TheGuardian.java:262-280).
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for ModeShiftPower {
    /// No hooks; ported in full.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}
