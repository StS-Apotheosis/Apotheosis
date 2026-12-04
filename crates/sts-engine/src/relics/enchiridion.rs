//! Java: com/megacrit/cardcrawl/relics/Enchiridion.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::dungeons::abstract_dungeon;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::RelicId;
use crate::helpers::card_library;
use crate::relics::RelicClass;

/// `Enchiridion`.
pub struct Enchiridion;

/// The generated id the class registers under (`RelicId::Enchiridion`).
pub const ID: RelicId = RelicId::Enchiridion;

// `new Enchiridion()` (:11-13): `Relic::make_copy` builds the object from the jar dump;
// its field initialisers, if any, are `new_data` below.

impl RelicClass for Enchiridion {
    /// Everything it creates is ported: MakeTempCardInHandAction and its effects, and the
    /// generated power, whose class the pool draw checks (an unported pick ends the episode
    /// there, `abstract_dungeon::return_truly_random_card_in_combat`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atPreBattle()` (:21-30): a random power from the combat pools (`makeCopy()` of the
    /// pool's instance), free this turn unless X-cost, into the hand. `flash()` is display and
    /// `UnlockTracker.markCardAsSeen` profile bookkeeping.
    fn at_pre_battle(g: &mut Game, _i: usize) {
        let Some(id) =
            abstract_dungeon::return_truly_random_card_in_combat(g, Some(CardType::Power))
        else {
            return;
        };
        let mut c = card_library::get_card_make_copy_in(g, id);
        if c.cost != -1 {
            abstract_card::set_cost_for_turn(&mut c, 0);
        }
        let c = g.cards.push(c);
        let a = MakeTempCardInHandAction::new(g, c, 1);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
    }

    // Overrides with no logic to port:
    //   getUpdatedDescription (:16-18): text
    //   makeCopy (:33-35): the constructor (`new`)
}
