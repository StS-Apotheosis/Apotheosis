//! Java: com/megacrit/cardcrawl/relics/CrackedCore.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::{OrbId, RelicId};
use crate::orbs;
use crate::relics::RelicClass;

/// `CrackedCore`.
pub struct CrackedCore;

/// The generated id the class registers under (`RelicId::CrackedCore`).
pub const ID: RelicId = RelicId::CrackedCore;

// `new CrackedCore()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for CrackedCore {
    /// Ported in full (the multi-character port's S10 orb unit), with the Lightning it channels.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atPreBattle()` (:19-21).
    fn at_pre_battle(g: &mut Game, _i: usize) {
        // `player.channelOrb(new Lightning())`: at once, not through the queue.
        let orb = orbs::new(g, OrbId::Lightning);
        abstract_player::channel_orb(g, orb);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:24-26): the constructor (`new`)
}
