//! Java: com/megacrit/cardcrawl/relics/BloodyIdol.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::{self, Creature};
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `BloodyIdol`.
pub struct BloodyIdol;

/// The generated id the class registers under (`RelicId::BloodyIdol`).
pub const ID: RelicId = RelicId::BloodyIdol;

// `new BloodyIdol()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for BloodyIdol {
    /// Everything it creates (RelicAboveCreatureAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onGainGold()` (:20-24): a `RelicAboveCreatureAction` at the top (a cosmetic placeholder,
    /// queued in combat only: Hand of Greed's gold),
    /// then `player.heal(5, true)` (`AbstractCreature.heal(int, boolean)`: the relics'
    /// `onPlayerHeal`, no bloodied re-check); the flash is display.
    fn on_gain_gold(g: &mut Game, _i: usize) {
        // flash(): display
        add_to_top(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        creature::heal(g, Creature::Player, 5, true);
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:27-29): the constructor (`new`)
}
