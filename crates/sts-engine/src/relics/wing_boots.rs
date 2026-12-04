//! Java: com/megacrit/cardcrawl/relics/WingBoots.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `WingBoots`.
pub struct WingBoots;

/// The generated id the class registers under (`RelicId::WingedGreaves`).
pub const ID: RelicId = RelicId::WingedGreaves;

// `new WingBoots()` (:9-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for WingBoots {
    /// Every override is ported (`setCounter`, `canSpawn`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `setCounter(setCounter)` (:20-26): the counter, then at -2 `usedUp()` (`grayscale`,
    /// `usedUp`; the description and tips are text, J:relics/AbstractRelic.java:140-147) and the
    /// counter at -2 again. Its effect, any node of the next row while charged, is
    /// `hasRelic("WingedGreaves")` on the map (track B, which calls `setCounter(-2)` at 0).
    fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
        let r = &mut g.player.relics[i];
        r.counter = set_counter;
        if r.counter == -2 {
            r.grayscale = true;
            r.used_up = true;
            r.counter = -2;
        }
    }

    /// `canSpawn()` (:29-31): `Settings.isEndless || floorNum <= 40`.
    fn can_spawn(g: &Game) -> bool {
        g.floor_num <= 40
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:34-36): the constructor (`new`)
}
