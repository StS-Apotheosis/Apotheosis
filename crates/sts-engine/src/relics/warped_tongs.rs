//! Java: com/megacrit/cardcrawl/relics/WarpedTongs.java

use crate::actions::Action;
use crate::actions::common::upgrade_random_card_action::UpgradeRandomCardAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `WarpedTongs`.
pub struct WarpedTongs;

/// The generated id the class registers under (`RelicId::WarpedTongs`).
pub const ID: RelicId = RelicId::WarpedTongs;

// `new WarpedTongs()` (:10-12): `Relic::make_copy` builds the object from the jar dump.

impl RelicClass for WarpedTongs {
    /// UpgradeRandomCardAction is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atTurnStartPostDraw()` (:20-24).
    fn at_turn_start_post_draw(g: &mut Game, _i: usize) {
        // flash: cosmetic
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        add_to_bottom(g, Action::UpgradeRandomCard(UpgradeRandomCardAction::new()));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:27-29): the constructor (`new`)
}
