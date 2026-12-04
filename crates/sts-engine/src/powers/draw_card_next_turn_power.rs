//! Java: com/megacrit/cardcrawl/powers/DrawCardNextTurnPower.java

use crate::actions::Action;
use crate::actions::common::draw_card_action::DrawCardAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `DrawCardNextTurnPower`.
pub struct DrawCardNextTurnPower;

/// The generated id the class registers under (`PowerId::DrawCard`).
pub const ID: PowerId = PowerId::DrawCard;

/// `new DrawCardNextTurnPower(owner, drawAmount)` (:15-23).
pub fn new(owner: Creature, draw_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = draw_amount;
    // updateDescription, loadRegion: text and images only
    p.priority = 20;
    p
}

impl PowerClass for DrawCardNextTurnPower {
    /// Everything it creates (DrawCardAction, RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurnPostDraw()` (:35-39).
    fn at_start_of_turn_post_draw(g: &mut Game, p: PowerRef) {
        // :36 flash(): cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        // :37
        let a = DrawCardAction::new(g, Some(owner), amount, false);
        add_to_bottom(g, Action::DrawCard(a));
        // :38
        let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-32): text
}
