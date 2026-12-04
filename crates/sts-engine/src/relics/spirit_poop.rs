//! Java: com/megacrit/cardcrawl/relics/SpiritPoop.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `SpiritPoop`.
pub struct SpiritPoop;

/// The generated id the class registers under (`RelicId::SpiritPoop`).
pub const ID: RelicId = RelicId::SpiritPoop;

// `new SpiritPoop()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SpiritPoop {
    /// Nothing to port: the class has no hook (:6-18; Bonfire Elementals hands it out for a curse).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
