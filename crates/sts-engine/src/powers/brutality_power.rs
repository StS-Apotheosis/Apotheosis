//! Java: com/megacrit/cardcrawl/powers/BrutalityPower.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BrutalityPower`.
pub struct BrutalityPower;

/// The generated id the class registers under (`PowerId::Brutality`).
pub const ID: PowerId = PowerId::Brutality;

/// `new BrutalityPower(owner, drawAmount)` (:15-22).
pub fn new(owner: Creature, draw_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = draw_amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for BrutalityPower {
    /// Everything it creates (DrawCardAction, LoseHPAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurnPostDraw()` (:34-38): the draw, then the HP loss, both to the bottom.
    fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let a = DrawCardAction::new(g, Some(owner), amount, false);
        add_to_bottom(g, Action::DrawCard(a));
        let a = LoseHPAction::new(Some(owner), Some(owner), amount);
        add_to_bottom(g, Action::LoseHP(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-31): text
}
