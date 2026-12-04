//! Java: com/megacrit/cardcrawl/relics/Calipers.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Calipers`.
pub struct Calipers;

/// The generated id the class registers under (`RelicId::Calipers`).
pub const ID: RelicId = RelicId::Calipers;

// `new Calipers()` (:7-9): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Calipers {
    /// Ported (M2 R1b): no logic of its own. Its effect is the `hasRelic("Calipers")` site at
    /// the start of the player's turn, `loseBlock(15)` instead of all block
    /// (J:actions/GameActionManager.java:395, ported in `game_action_manager.rs`).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:12-14): text
    //   makeCopy (:17-19): the constructor (`new`)
}
