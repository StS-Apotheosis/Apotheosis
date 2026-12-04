//! Java: com/megacrit/cardcrawl/relics/Circlet.java — the relic the pools fall back to when the
//! rare pool is empty (`returnRandomRelicKey`); a duplicate increments the held one's counter on
//! every acquisition path (the Circlet short-circuit, DESIGN §4.9).

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Circlet`.
pub struct Circlet;

/// The generated id the class registers under (`RelicId::Circlet`).
pub const ID: RelicId = RelicId::Circlet;

// `new Circlet()` (:6-9): `Relic::make_copy` builds the object from the jar dump (`counter = 1`).

impl RelicClass for Circlet {
    /// Nothing to port: `onEquip()` (:17-19) is `flash()` (display) and `onUnequip()` (:22-23) is
    /// empty; the duplicate's counter increment is the acquisition paths' (`relics::obtain`,
    /// `instant_obtain*`). Ported with M3 track D's integration: the events hand it out (Face
    /// Trader with every face held, Mushrooms with Odd Mushroom held, Bonfire with Spirit Poop).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:12-14): text
    //   onEquip (:17-19): flash(), display
    //   onUnequip (:22-23): empty
    //   makeCopy (:26-28): the constructor (`new`)
}
