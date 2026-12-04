//! Java: com/megacrit/cardcrawl/relics/NeowsLament.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `NeowsLament`.
pub struct NeowsLament;

/// The generated id the class registers under (`RelicId::NeowsBlessing`).
pub const ID: RelicId = RelicId::NeowsBlessing;

// `new NeowsLament()` (:11-14): `Relic::make_copy` builds the object from the jar dump (its
// `counter = 3` is the dump's counter).

/// `setCounter(setCounter)` (:45-50), a private helper here: its one caller in scope is
/// `atBattleStart` below (the other is save loading, J:core/CardCrawlGame.java, M3). At 0 or
/// below, `usedUp()` (J:relics/AbstractRelic.java:140-146: `grayscale`, `usedUp`, then the
/// description and tips, which are text).
fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
    let r = &mut g.player.relics[i];
    r.counter = set_counter;
    if set_counter <= 0 {
        r.grayscale = true;
        r.used_up = true;
    }
}

impl RelicClass for NeowsLament {
    /// Ported in full: `setCounter` is a helper (its other caller is out of combat).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStart()` (:22-42): while charges remain, one is spent (the last one uses the
    /// relic up), every monster of the room's list goes to 1 HP, and a placeholder goes to the
    /// top. `counter--` is a Java int decrement.
    fn at_battle_start(g: &mut Game, i: usize) {
        if g.player.relics[i].counter > 0 {
            let r = &mut g.player.relics[i];
            r.counter = r.counter.wrapping_sub(1);
            if r.counter == 0 {
                set_counter(g, i, -2);
                // description, tips: text
            }
            // flash: cosmetic
            // An enhanced-for over `getCurrRoom().monsters.monsters`; healthBarUpdatedEvent:
            // display.
            for m in g.mons.list.iter_mut() {
                m.c.hp = 1;
            }
            add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:53-55): the constructor (`new`)
}
