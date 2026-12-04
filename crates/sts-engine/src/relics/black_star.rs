//! Java: com/megacrit/cardcrawl/relics/BlackStar.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BlackStar`.
pub struct BlackStar;

/// The generated id the class registers under (`RelicId::BlackStar`).
pub const ID: RelicId = RelicId::BlackStar;

// `new BlackStar()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for BlackStar {
    /// Its effect is `hasRelic("Black Star")` in `MonsterRoomElite.dropReward` (a second, non-
    /// campfire relic; track C); its own overrides only drive the glow.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   onEnterRoom (:20-27): `pulse` in a MonsterRoomElite, else off (the glow, `beginPulse`)
    //   onVictory (:30-35): `pulse = false` in a MonsterRoomElite (the glow; the flash)
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:38-40): the constructor (`new`)
}
