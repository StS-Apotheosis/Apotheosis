//! Java: com/megacrit/cardcrawl/relics/BlackBlood.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::characters::abstract_player::has_relic;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BlackBlood`.
pub struct BlackBlood;

/// The generated id the class registers under (`RelicId::BlackBlood`).
pub const ID: RelicId = RelicId::BlackBlood;

// `new BlackBlood()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for BlackBlood {
    /// Ported in full, `canSpawn` too.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onVictory()` (:20-27): Burning Blood's, with 12. The placeholder is queued (and dropped
    /// by `endBattle`'s `am.clear()` right after), then `p.heal(12)` if alive.
    fn on_victory(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        if g.player.c.hp > 0 {
            abstract_player::heal(g, 12);
        }
    }

    /// `canSpawn()` (:30-32): `hasRelic("Burning Blood")` (the starter relic it replaces; lost
    /// to Neow's boss swap, it keeps Black Blood out of the boss chest).
    fn can_spawn(g: &Game) -> bool {
        has_relic(g, RelicId::BurningBlood)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:35-37): the constructor (`new`)
}
