//! Java: com/megacrit/cardcrawl/relics/NuclearBattery.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::{OrbId, RelicId};
use crate::orbs;
use crate::relics::RelicClass;

/// `NuclearBattery`.
pub struct NuclearBattery;

/// The generated id the class registers under (`RelicId::NuclearBattery`).
pub const ID: RelicId = RelicId::NuclearBattery;

// `new NuclearBattery()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for NuclearBattery {
    /// Everything it creates (Plasma) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atPreBattle()` (:19-21).
    fn at_pre_battle(g: &mut Game, _i: usize) {
        // `player.channelOrb(new Plasma())`: at once, not through the queue.
        let orb = orbs::new(g, OrbId::Plasma);
        abstract_player::channel_orb(g, orb);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:24-26): the constructor (`new`)
}
