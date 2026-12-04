//! Java: com/megacrit/cardcrawl/powers/ElectroPower.java

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `ElectroPower`.
pub struct ElectroPower;

/// The generated id the class registers under (`PowerId::Electro`).
pub const ID: PowerId = PowerId::Electro;

/// `new ElectroPower(owner)` (:13-19).
pub fn new(owner: Creature) -> Power {
    // No amount: the field initialiser's -1 (`Power::base`). updateDescription, loadRegion:
    // text and image.
    Power::base(ID, owner)
}

impl PowerClass for ElectroPower {
    /// Ported in full (the multi-character port's S10 orb unit): a marker, read by id
    /// (`hasPower("Electro")`, J:orbs/Lightning.java:56, 67).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:22-24): text
}
