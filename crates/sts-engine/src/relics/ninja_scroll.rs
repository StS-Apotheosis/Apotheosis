//! Java: com/megacrit/cardcrawl/relics/NinjaScroll.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::ids::{CardId, RelicId};
use crate::relics::RelicClass;

/// `NinjaScroll`.
pub struct NinjaScroll;

/// The generated id the class registers under (`RelicId::NinjaScroll`).
pub const ID: RelicId = RelicId::NinjaScroll;

// `new NinjaScroll()` (:12-14): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for NinjaScroll {
    /// Everything it creates (RelicAboveCreatureAction, MakeTempCardInHandAction, Shiv) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStartPreDraw()` (:22-25).
    fn at_battle_start_pre_draw(g: &mut Game, _i: usize) {
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // :24 `new MakeTempCardInHandAction(new Shiv(), 3, false)`: the (card, amount) form,
        // then `isOtherCardInCenter = false` (J:actions/common/MakeTempCardInHandAction.java:45-48);
        // display only, but a canonical field. `new Shiv()`: the constructor reads the game
        // (Accuracy).
        let shiv = abstract_card::new_card(g, CardId::Shiv);
        let shiv = g.cards.push(shiv);
        let mut a = MakeTempCardInHandAction::new(g, shiv, 3);
        a.is_other_card_in_center = false;
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:17-19): text
    //   makeCopy (:28-30): the constructor (`new`)
}
