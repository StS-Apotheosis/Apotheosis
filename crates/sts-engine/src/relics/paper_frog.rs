//! Java: com/megacrit/cardcrawl/relics/PaperFrog.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `PaperFrog`.
pub struct PaperFrog;

/// The generated id the class registers under (`RelicId::PaperFrog`).
pub const ID: RelicId = RelicId::PaperFrog;

// `new PaperFrog()` (:8-10): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PaperFrog {
    /// Ported (M2 R1b): no logic of its own. Its effect is `VulnerablePower.atDamageReceive`'s
    /// 1.75F on a Vulnerable monster (J:powers/VulnerablePower.java:73, `vulnerable_power.rs`);
    /// the other sites are `updateDescription` text.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:18-20): the constructor (`new`)
}
