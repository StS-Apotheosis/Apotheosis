//! Java: com/megacrit/cardcrawl/relics/PureWater.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::game::Game;
use crate::generated::ids::{CardId, RelicId};
use crate::relics::RelicClass;

/// `PureWater`.
pub struct PureWater;

/// The generated id the class registers under (`RelicId::PureWater`).
pub const ID: RelicId = RelicId::PureWater;

// `new PureWater()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for PureWater {
    /// Everything it creates (RelicAboveCreatureAction, MakeTempCardInHandAction, Miracle) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStartPreDraw()` (:21-24): both at the bottom, before the opening draw;
    /// `new MakeTempCardInHandAction(new Miracle(), 1, false)` is the two-argument form, then
    /// `isOtherCardInCenter = false`.
    fn at_battle_start_pre_draw(g: &mut Game, _i: usize) {
        // :22, RelicAboveCreatureAction: cosmetic, it occupies a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // :23
        let miracle = abstract_card::make_copy(CardId::Miracle, &mut g.ids);
        let miracle = g.cards.push(miracle);
        let mut a = MakeTempCardInHandAction::new(g, miracle, 1);
        a.is_other_card_in_center = false;
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:27-29): the constructor (`new`)
}
