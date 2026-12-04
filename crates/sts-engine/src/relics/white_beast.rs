//! Java: com/megacrit/cardcrawl/relics/WhiteBeast.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `WhiteBeast`.
pub struct WhiteBeast;

/// The generated id the class registers under (`RelicId::WhiteBeastStatue`).
pub const ID: RelicId = RelicId::WhiteBeastStatue;

// `new WhiteBeast()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for WhiteBeast {
    /// No override with logic; its effect is `hasRelic("White Beast Statue")` in
    /// `AbstractRoom.addPotionToRewards` (a potion after every fight; track C).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
