//! Java: com/megacrit/cardcrawl/relics/FrozenEye.java

use crate::canonical::fields::NoFields;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `FrozenEye`.
pub struct FrozenEye;

/// The generated id the class registers under (`RelicId::FrozenEye`).
pub const ID: RelicId = RelicId::FrozenEye;

// `new FrozenEye()` (:6-8): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for FrozenEye {
    /// No override with logic; its effect is the draw pile shown in order, which is public
    /// knowledge for the RL env while it is held (`sts_env`'s draw-pile view; `determinize`
    /// leaves the pile alone), not game state.
    const PORTED: bool = true;
    type Fields = NoFields;

    // Overrides with no logic to port:
    //   getUpdatedDescription (:11-13): text
    //   makeCopy (:16-18): the constructor (`new`)
}
