//! Java: com/megacrit/cardcrawl/relics/ChemicalX.java
//!
//! Its effect is a core site: an X-cost card gets 2 more (`hasRelic("Chemical X")` in
//! `WhirlwindAction.update`, J:actions/unique/WhirlwindAction.java:38, and in
//! `TransmutationAction.update`, J:actions/unique/TransmutationAction.java:33-36).

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `ChemicalX`.
pub struct ChemicalX;

/// The generated id the class registers under (`RelicId::ChemicalX`).
pub const ID: RelicId = RelicId::ChemicalX;

// `new ChemicalX()` (:9-11): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for ChemicalX {
    /// It has no hook; its one in-scope site (WhirlwindAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:19-21): the constructor (`new`)
}
