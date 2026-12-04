//! Java: com/megacrit/cardcrawl/relics/NilrysCodex.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::unique::codex_action::CodexAction;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `NilrysCodex`.
pub struct NilrysCodex;

/// The generated id the class registers under (`RelicId::NilrysCodex`).
pub const ID: RelicId = RelicId::NilrysCodex;

// `new NilrysCodex()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for NilrysCodex {
    /// Everything it creates (CodexAction, the card reward screen) is ported. A random generator
    /// (`docs/PORTING.md` step 7): its cards come from the combat pools
    /// (`abstract_dungeon::return_truly_random_card_in_combat`), so it is quarantined
    /// (`presets::QUARANTINE_RELICS`) until every card it can draw is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onPlayerEndTurn()` (:20-23): the `RelicAboveCreatureAction` is a cosmetic placeholder.
    fn on_player_end_turn(g: &mut Game, _i: usize) {
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        add_to_bottom(g, Action::Codex(CodexAction::new()));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:26-28): the constructor (`new`)
}
