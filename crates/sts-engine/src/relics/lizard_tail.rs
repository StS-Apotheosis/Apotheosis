//! Java: com/megacrit/cardcrawl/relics/LizardTail.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `LizardTail`.
pub struct LizardTail;

/// The generated id the class registers under (`RelicId::LizardTail`).
pub const ID: RelicId = RelicId::LizardTail;

// `new LizardTail()` (:9-11): `Relic::make_copy` builds the object from the jar dump.

/// `setCounter(setCounter)` (:19-24), a private helper here: its one caller in scope is
/// `onTrigger` below (the only other caller is save loading, J:core/CardCrawlGame.java:974,
/// M3). Only `-2` does anything: `usedUp()` (J:relics/AbstractRelic.java:140-146: `grayscale`,
/// `usedUp`, then the description and tips, which are text) and the counter.
fn set_counter(g: &mut Game, i: usize, set_counter: i32) {
    if set_counter == -2 {
        let r = &mut g.player.relics[i];
        r.grayscale = true;
        r.used_up = true;
        r.counter = -2;
    }
}

impl RelicClass for LizardTail {
    /// Its one hook, `onTrigger`, is wired (`AbstractPlayer.damage`, where the player would die
    /// with the relic's counter at -1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onTrigger()` (:27-37): heals half the max HP (at least 1), then uses itself up.
    /// `player.heal(healAmt, true)` is `AbstractCreature.heal(int, boolean)` (the player
    /// overrides only `heal(int)`).
    fn on_trigger(g: &mut Game, i: usize) {
        // flash: cosmetic
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        let mut heal_amt = g.player.c.max_hp / 2;
        if heal_amt < 1 {
            heal_amt = 1;
        }
        creature::heal(g, Creature::Player, heal_amt, true);
        set_counter(g, i, -2);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:40-42): the constructor (`new`)
}
