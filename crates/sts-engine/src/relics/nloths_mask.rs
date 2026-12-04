//! Java: com/megacrit/cardcrawl/relics/NlothsMask.java

use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::{self, RelicClass};
use crate::rooms::abstract_room;

/// `NlothsMask`.
pub struct NlothsMask;

/// The generated id the class registers under (`RelicId::NlothsMask`).
pub const ID: RelicId = RelicId::NlothsMask;

// `new NlothsMask()` (:8-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for NlothsMask {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onChestOpenAfter(bossChest)` (:14-23): on a non-boss chest with charges left, `counter--`,
    /// `flash()` (display), the room's `removeOneRelicFromRewards()`, and at 0 `setCounter(-2)`.
    fn on_chest_open_after(g: &mut Game, i: usize, boss_chest: bool) {
        if !boss_chest && g.player.relics[i].counter > 0 {
            g.player.relics[i].counter -= 1;
            abstract_room::remove_one_relic_from_rewards(g);
            if g.player.relics[i].counter == 0 {
                relics::set_counter(g, i, -2);
            }
        }
    }

    /// `setCounter(setCounter)` (:26-32): `counter = setCounter`; at -2 `usedUp()` (J:relics/
    /// AbstractRelic.java:140-147: `grayscale`, `usedUp`; the description and tips are text) and
    /// the counter stays -2.
    fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
        let r = &mut g.player.relics[i];
        r.counter = set_counter;
        if set_counter == -2 {
            r.grayscale = true;
            r.used_up = true;
            r.counter = -2;
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:35-37): text
    //   makeCopy (:40-42): the constructor (`new`)
}
