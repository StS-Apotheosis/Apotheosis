//! Java: com/megacrit/cardcrawl/relics/RedCirclet.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `RedCirclet`.
pub struct RedCirclet;

/// The generated id the class registers under (`RelicId::RedCirclet`).
pub const ID: RelicId = RelicId::RedCirclet;

// `new RedCirclet()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RedCirclet {
    /// No override with logic: the boss pool's fallback once it is empty
    /// (`returnRandomRelicKey(BOSS)`, J:dungeons/AbstractDungeon.java:811-814).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
