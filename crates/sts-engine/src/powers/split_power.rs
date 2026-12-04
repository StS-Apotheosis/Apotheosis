//! Java: com/megacrit/cardcrawl/powers/SplitPower.java

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `SplitPower`.
pub struct SplitPower;

/// The generated id the class registers under (`PowerId::Split`).
pub const ID: PowerId = PowerId::Split;

/// `new SplitPower(owner)` (:14-21): `amount = -1`. A display power: the split itself is the
/// large slimes' `damage` override and their SPLIT move.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = -1;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for SplitPower {
    /// No hooks; ported in full (T5).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:24-26): text
}
