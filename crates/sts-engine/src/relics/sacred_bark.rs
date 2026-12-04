//! Java: com/megacrit/cardcrawl/relics/SacredBark.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `SacredBark`.
pub struct SacredBark;

/// The generated id the class registers under (`RelicId::SacredBark`).
pub const ID: RelicId = RelicId::SacredBark;

// `new SacredBark()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SacredBark {
    /// Its only logic is its presence: `getPotency()` doubles every potion's potency while it is
    /// held (`potions::get_potency`).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:26-28): the constructor (`new`)
}

// `onEquip()` (:19-23): `initializeData()` over the held potions, which recomputes their
// `potency` with the bark held. The engine derives `potency` from the relics at use
// (`potions::get_potency`), which is that value; acquiring a relic is M3 (the SetupOp never
// calls `onEquip`, protocol.md §4.5).
