//! Java: com/megacrit/cardcrawl/relics/Toolbox.java

use crate::actions::Action;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::choose_one_colorless::ChooseOneColorless;
use crate::canonical::fields::NoFields;
use crate::game::Game;
use crate::generated::ids::RelicId;
use crate::relics::RelicClass;

/// `Toolbox`.
pub struct Toolbox;

/// The generated id the class registers under (`RelicId::Toolbox`).
pub const ID: RelicId = RelicId::Toolbox;

// `new Toolbox()` (:10-12): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Toolbox {
    /// Ported in full (M3, the user's decision of m3.review item 23). Everything it creates is
    /// ported: RelicAboveCreatureAction (cosmetic), ChooseOneColorless and every card of the
    /// colorless pool it draws from (M3 track X).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStartPreDraw()` (:20-23): both at the bottom, behind the turn-1 block's
    /// GainEnergyAndEnableControlsAction and ahead of the opening DrawCardAction
    /// (J:rooms/AbstractRoom.java:257-259), so the choice opens before the first draw and the
    /// pick goes into the hand before it. ChooseOneColorless draws its three distinct cards on
    /// `cardRandomRng` (`returnTrulyRandomColorlessCardInCombat`) on its first call only, not
    /// skippable, and leaves the copy's cost alone.
    fn at_battle_start_pre_draw(g: &mut Game, _i: usize) {
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        add_to_bottom(g, Action::ChooseOneColorless(ChooseOneColorless::new()));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:15-17): text
    //   makeCopy (:26-28): the constructor (`new`)
}
