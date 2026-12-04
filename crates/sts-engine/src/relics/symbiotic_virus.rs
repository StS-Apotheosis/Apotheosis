//! Java: com/megacrit/cardcrawl/relics/SymbioticVirus.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::{OrbId, RelicId};
use crate::orbs;
use crate::relics::RelicClass;

/// `SymbioticVirus`.
pub struct SymbioticVirus;

/// The generated id the class registers under (`RelicId::SymbioticVirus`).
pub const ID: RelicId = RelicId::SymbioticVirus;

// `new SymbioticVirus()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for SymbioticVirus {
    /// Everything it creates (Dark) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atPreBattle()` (:19-21).
    fn at_pre_battle(g: &mut Game, _i: usize) {
        // `player.channelOrb(new Dark())`: at once, not through the queue.
        let orb = orbs::new(g, OrbId::Dark);
        abstract_player::channel_orb(g, orb);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:24-26): the constructor (`new`)
}
