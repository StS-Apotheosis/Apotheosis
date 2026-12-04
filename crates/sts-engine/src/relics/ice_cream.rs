//! Java: com/megacrit/cardcrawl/relics/IceCream.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `IceCream`.
pub struct IceCream;

/// The generated id the class registers under (`RelicId::IceCream`).
pub const ID: RelicId = RelicId::IceCream;

// `new IceCream()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for IceCream {
    /// Ported (M2 R1b): no logic of its own. Its effect is `EnergyManager.recharge()`'s
    /// `hasRelic("Ice Cream")` branch, which adds the recharge instead of setting it and puts a
    /// RelicAbove placeholder on top when energy is left (J:core/EnergyManager.java:22-28,
    /// `abstract_player::energy_recharge`).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
