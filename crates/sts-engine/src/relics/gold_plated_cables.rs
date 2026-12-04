//! Java: com/megacrit/cardcrawl/relics/GoldPlatedCables.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `GoldPlatedCables`.
pub struct GoldPlatedCables;

/// The generated id the class registers under (`RelicId::Cables`).
pub const ID: RelicId = RelicId::Cables;

// `new GoldPlatedCables()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for GoldPlatedCables {
    /// Ported in full (the multi-character port's S10 orb unit): the class has no logic of its
    /// own. Core and two leaf actions read it by id (`hasRelic("Cables")`:
    /// `AbstractPlayer.applyStartOfTurnOrbs`, TriggerEndOfTurnOrbsAction, ImpulseAction,
    /// DarkImpulseAction).
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
