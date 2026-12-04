//! Java: com/megacrit/cardcrawl/relics/PrismaticShard.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `PrismaticShard`.
pub struct PrismaticShard;

/// The generated id the class registers under (`RelicId::PrismaticShard`).
pub const ID: RelicId = RelicId::PrismaticShard;

// `new PrismaticShard()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PrismaticShard {
    /// Not ported yet: a stub the scaffold wrote.
    const PORTED: bool = false;
    type Fields = NoFields;

    /// `onEquip()` (:24-28).
    fn on_equip(_g: &mut Game, _i: usize) {
        todo!("M2 PrismaticShard.onEquip")
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:19-21): the constructor (`new`)
}
