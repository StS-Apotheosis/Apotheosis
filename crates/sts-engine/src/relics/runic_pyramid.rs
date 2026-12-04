//! Java: com/megacrit/cardcrawl/relics/RunicPyramid.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `RunicPyramid`.
pub struct RunicPyramid;

/// The generated id the class registers under (`RelicId::RunicPyramid`).
pub const ID: RelicId = RelicId::RunicPyramid;

// `new RunicPyramid()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for RunicPyramid {
    /// Ported (M2 R1b): no logic of its own. Its effect is `DiscardAtEndOfTurnAction`'s
    /// `hasRelic("Runic Pyramid")` test, which skips the end-of-turn discards
    /// (J:actions/common/DiscardAtEndOfTurnAction.java:33, `discard_at_end_of_turn_action.rs`);
    /// RetainCardPower's site is a Silent power's.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
