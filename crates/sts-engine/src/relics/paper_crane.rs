//! Java: com/megacrit/cardcrawl/relics/PaperCrane.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `PaperCrane`.
pub struct PaperCrane;

/// The generated id the class registers under (`RelicId::PaperCrane`).
pub const ID: RelicId = RelicId::PaperCrane;

// `new PaperCrane()` (:8-10): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PaperCrane {
    /// No hook: WeakPower's `atDamageGive` reads its id (`powers/weak_power.rs`).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:13-15): text
    //   makeCopy (:18-20): the constructor (`new`)
}
