//! Java: com/megacrit/cardcrawl/relics/TungstenRod.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `TungstenRod`.
pub struct TungstenRod;

/// The generated id the class registers under (`RelicId::TungstenRod`).
pub const ID: RelicId = RelicId::TungstenRod;

// `new TungstenRod()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for TungstenRod {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onLoseHpLast(damageAmount)` (:16-23): one less for any positive amount (every damage
    /// type; `flash` is cosmetic and queues nothing).
    fn on_lose_hp_last(_g: &mut Game, _i: usize, d: i32) -> i32 {
        if d > 0 { d - 1 } else { d }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:26-28): the constructor (`new`)
}
