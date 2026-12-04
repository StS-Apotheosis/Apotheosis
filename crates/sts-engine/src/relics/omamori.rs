//! Java: com/megacrit/cardcrawl/relics/Omamori.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Omamori`.
pub struct Omamori;

/// The generated id the class registers under (`RelicId::Omamori`).
pub const ID: RelicId = RelicId::Omamori;

// `new Omamori()` (:9-12): `Relic::make_copy` builds the object from the jar dump (`counter = 2`).

impl RelicClass for Omamori {
    /// Every override is ported (`use`, `setCounter`, `canSpawn`). Flipped with track E's
    /// out-of-combat relic batch (`@implemented` grows).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `setCounter(setCounter)` (:20-27): the counter, then `usedUp()` at 0 (`grayscale` and
    /// `usedUp`, J:relics/AbstractRelic.java:140-147; the description and tips are text) or the
    /// one-charge description at 1 (text).
    fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
        g.player.relics[i].counter = set_counter;
        if set_counter == 0 {
            // usedUp() (J:relics/AbstractRelic.java:140-147)
            g.player.relics[i].grayscale = true;
            g.player.relics[i].used_up = true;
        }
        // setCounter == 1: description = DESCRIPTIONS[1], text
    }

    /// `use()` (:29-37): `flash()` (display), `counter--`, then `setCounter(0)` at 0 (the
    /// description otherwise: text).
    fn use_(g: &mut Game, i: usize) {
        g.player.relics[i].counter = g.player.relics[i].counter.wrapping_sub(1);
        if g.player.relics[i].counter == 0 {
            Self::set_counter(g, i, 0);
        }
    }

    /// `canSpawn()` (:40-42): `Settings.isEndless || floorNum <= 48`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 48
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:45-47): the constructor (`new`)
}
