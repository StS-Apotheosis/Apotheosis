//! Java: com/megacrit/cardcrawl/relics/FrozenCore.java

use crate::canonical::fields::NoFields;
use crate::characters::abstract_player::{self, has_relic};
use crate::game::Game;
use crate::generated::ids::{OrbId, RelicId};
use crate::orbs;
use crate::relics::RelicClass;

/// `FrozenCore`.
pub struct FrozenCore;

/// The generated id the class registers under (`RelicId::FrozenCore`).
pub const ID: RelicId = RelicId::FrozenCore;

// `new FrozenCore()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for FrozenCore {
    /// Everything it creates (Frost) is ported. A starter swap: the boss relic screen
    /// `instantObtain`s it into slot 0 in place of Cracked Core
    /// (`screens::boss_relic_select_screen::is_starter_swap`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onPlayerEndTurn()` (:19-24).
    fn on_player_end_turn(g: &mut Game, _i: usize) {
        if abstract_player::has_empty_orb(g) {
            // flash: cosmetic
            // `player.channelOrb(new Frost())`: at once, not through the queue.
            let orb = orbs::new(g, OrbId::Frost);
            abstract_player::channel_orb(g, orb);
        }
    }

    /// `canSpawn()` (:27-29).
    fn can_spawn(g: &Game) -> bool {
        has_relic(g, RelicId::CrackedCore)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:32-34): the constructor (`new`)
}
