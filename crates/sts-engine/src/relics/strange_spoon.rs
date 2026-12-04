//! Java: com/megacrit/cardcrawl/relics/StrangeSpoon.java — no hook: `UseCardAction.update`
//! reads `hasRelic("Strange Spoon")` and, on `cardRandomRng.randomBoolean()`, sends an
//! exhausting card to the discard pile instead (J:actions/utility/UseCardAction.java:123-146).

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `StrangeSpoon`.
pub struct StrangeSpoon;

/// The generated id the class registers under (`RelicId::StrangeSpoon`).
pub const ID: RelicId = RelicId::StrangeSpoon;

// `new StrangeSpoon()` (:7-9): `Relic::make_copy` builds the object from the jar dump.
// `DISCARD_CHANCE` (:5) is a static constant the code never reads.

impl RelicClass for StrangeSpoon {
    /// Its one site, in `UseCardAction`, is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:12-14): text
    //   makeCopy (:17-19): the constructor (`new`)
}
