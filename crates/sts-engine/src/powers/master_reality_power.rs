//! Java: com/megacrit/cardcrawl/powers/watcher/MasterRealityPower.java

use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass};

/// `MasterRealityPower`.
pub struct MasterRealityPower;

/// The generated id the class registers under (`PowerId::MasterRealityPower`).
pub const ID: PowerId = PowerId::MasterRealityPower;

/// `new MasterRealityPower(owner)` (:12-19).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    // updateDescription, loadRegion: text and images only; amount stays -1 (the base's)
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for MasterRealityPower {
    /// No hook: the card-making sites read its id (`vfx::card_manip::has_master_reality_power`).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   updateDescription (:22-24): text
}
