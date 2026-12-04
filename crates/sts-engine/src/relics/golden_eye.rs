//! Java: com/megacrit/cardcrawl/relics/GoldenEye.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `GoldenEye`.
pub struct GoldenEye;

/// The generated id the class registers under (`RelicId::GoldenEye`).
pub const ID: RelicId = RelicId::GoldenEye;

// `new GoldenEye()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for GoldenEye {
    /// It has no hook: `ScryAction`'s constructor reads the relic by its id
    /// (J:actions/utility/ScryAction.java:19-22: two more cards).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
