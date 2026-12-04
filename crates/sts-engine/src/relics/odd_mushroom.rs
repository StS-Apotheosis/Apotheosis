//! Java: com/megacrit/cardcrawl/relics/OddMushroom.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `OddMushroom`.
pub struct OddMushroom;

/// The generated id the class registers under (`RelicId::OddMushroom`).
pub const ID: RelicId = RelicId::OddMushroom;

// `new OddMushroom()` (:8-10): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for OddMushroom {
    /// Ported (M2 R1b): no logic of its own. Its effect is `VulnerablePower.atDamageReceive`'s
    /// 1.25F on a Vulnerable player (J:powers/VulnerablePower.java:70-71, `vulnerable_power.rs`);
    /// the other sites are `updateDescription` text and the Mushrooms event (M3).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:18-20): the constructor (`new`)
}
