//! Java: com/megacrit/cardcrawl/relics/MembershipCard.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `MembershipCard`.
pub struct MembershipCard;

/// The generated id the class registers under (`RelicId::MembershipCard`).
pub const ID: RelicId = RelicId::MembershipCard;

// `new MembershipCard()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for MembershipCard {
    /// Its override is the glow; its discount is `hasRelic("Membership Card")` in the shop
    /// (track S).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   onEnterRoom (:20-27): `pulse` in a ShopRoom, else off (the glow; the flash)
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:30-32): the constructor (`new`)
}
