//! Java: com/megacrit/cardcrawl/relics/BurningBlood.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BurningBlood`.
pub struct BurningBlood;

/// The generated id the class registers under (`RelicId::BurningBlood`).
pub const ID: RelicId = RelicId::BurningBlood;

impl RelicClass for BurningBlood {
    /// Ported in full (M0).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onVictory()` (:18-26): the placeholder is queued (and dropped by `endBattle`'s
    /// `am.clear()` right after), then `p.heal(6)` if alive.
    fn on_victory(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        if g.player.c.hp > 0 {
            abstract_player::heal(g, 6);
        }
    }
}
