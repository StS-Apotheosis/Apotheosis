//! Java: com/megacrit/cardcrawl/powers/watcher/StudyPower.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_draw_pile_action::MakeTempCardInDrawPileAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::generated::ids::PowerId;
use crate::helpers::card_library;
use crate::powers::{Power, PowerClass, PowerRef};

/// `StudyPower`.
pub struct StudyPower;

/// The generated id the class registers under (`PowerId::Study`).
pub const ID: PowerId = PowerId::Study;

/// `new StudyPower(owner, amount)` (:14-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    // :21-22 type BUFF, isTurnBased false: the base values
    p
}

impl PowerClass for StudyPower {
    /// Everything it creates (MakeTempCardInDrawPileAction, Insight) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(playerTurn)` (:26-28).
    ///
    /// `amount` Insights shuffled into the draw pile (`randomSpot`, `autoPosition`), at the
    /// bottom of the queue. The new `Insight()` is built now, as the constructor argument.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        let amount = g.powers[p].amount;
        let insight = card_library::get_card_make_copy_in(g, CardId::Insight);
        let insight = g.cards.push(insight);
        let a = MakeTempCardInDrawPileAction::new4(insight, amount, true, true);
        add_to_bottom(g, Action::MakeTempCardInDrawPile(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:31-37): text
}
