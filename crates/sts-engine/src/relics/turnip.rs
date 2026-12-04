//! Java: com/megacrit/cardcrawl/relics/Turnip.java — no hook: `ApplyPowerAction.update` reads
//! `hasRelic("Turnip")` and negates Frail on the player (J:actions/common/ApplyPowerAction.java:
//! 139-144).

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Turnip`.
pub struct Turnip;

/// The generated id the class registers under (`RelicId::Turnip`).
pub const ID: RelicId = RelicId::Turnip;

// `new Turnip()` (:6-8): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for Turnip {
    /// Its one site, in `ApplyPowerAction`, is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
