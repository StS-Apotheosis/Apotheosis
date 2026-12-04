//! Java: com/megacrit/cardcrawl/relics/CloakClasp.java

use crate::actions::Action;
use crate::actions::common::gain_block_action::GainBlockAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `CloakClasp`.
pub struct CloakClasp;

/// The generated id the class registers under (`RelicId::CloakClasp`).
pub const ID: RelicId = RelicId::CloakClasp;

// `new CloakClasp()` (:9-11): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for CloakClasp {
    /// Everything it creates (GainBlockAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onPlayerEndTurn()` (:19-24).
    fn on_player_end_turn(g: &mut Game, _i: usize) {
        if !g.player.hand.is_empty() {
            // flash: cosmetic
            // :22 `size() * 1`, source null
            let n = (g.player.hand.len() as i32).wrapping_mul(1);
            let a = GainBlockAction::new(Some(Creature::Player), None, n);
            add_to_bottom(g, Action::GainBlock(a));
        }
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:14-16): text
    //   makeCopy (:27-29): the constructor (`new`)
}
