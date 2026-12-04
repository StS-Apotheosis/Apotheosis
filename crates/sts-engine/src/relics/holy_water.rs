//! Java: com/megacrit/cardcrawl/relics/HolyWater.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::characters::abstract_player::has_relic;
use crate::game::Game;
use crate::generated::ids::{CardId, RelicId};
use crate::relics::RelicClass;

/// `HolyWater`.
pub struct HolyWater;

/// The generated id the class registers under (`RelicId::HolyWater`).
pub const ID: RelicId = RelicId::HolyWater;

// `new HolyWater()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for HolyWater {
    /// Everything it creates (RelicAboveCreatureAction, MakeTempCardInHandAction, Miracle) is
    /// ported, `canSpawn` too.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atBattleStartPreDraw()` (:21-24).
    fn at_battle_start_pre_draw(g: &mut Game, _i: usize) {
        // :22 RelicAboveCreatureAction: a queue slot
        add_to_bottom(g, Action::cosmetic(CosmeticClass::RelicAboveCreature));
        // :23 `new MakeTempCardInHandAction(new Miracle(), 3, false)`: the (card, amount) form,
        // then `isOtherCardInCenter = false` (J:actions/common/MakeTempCardInHandAction.java:45-48)
        let miracle = abstract_card::new_card(g, CardId::Miracle);
        let miracle = g.cards.push(miracle);
        let mut a = MakeTempCardInHandAction::new(g, miracle, 3);
        a.is_other_card_in_center = false;
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    /// `canSpawn()` (:27-29).
    fn can_spawn(g: &Game) -> bool {
        has_relic(g, RelicId::PureWater)
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:32-34): the constructor (`new`)
}
