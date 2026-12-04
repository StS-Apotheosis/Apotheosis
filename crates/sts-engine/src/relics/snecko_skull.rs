//! Java: com/megacrit/cardcrawl/relics/SneckoSkull.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `SneckoSkull`.
pub struct SneckoSkull;

/// The generated id the class registers under (`RelicId::SnakeSkull`).
pub const ID: RelicId = RelicId::SnakeSkull;

// `new SneckoSkull()` (:7-9): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SneckoSkull {
    /// No hook: ApplyPowerAction's constructor reads its id (`actions/common/apply_power_action.rs`).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:12-14): text
    //   makeCopy (:17-19): the constructor (`new`)
}
