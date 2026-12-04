//! Java: com/megacrit/cardcrawl/relics/Ginger.java — no hook: `ApplyPowerAction.update` reads
//! `hasRelic("Ginger")` and negates Weak on the player (J:actions/common/ApplyPowerAction.java:
//! 132-137).

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Ginger`.
pub struct Ginger;

/// The generated id the class registers under (`RelicId::Ginger`).
pub const ID: RelicId = RelicId::Ginger;

// `new Ginger()` (:6-8): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for Ginger {
    /// Its one site, in `ApplyPowerAction`, is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
