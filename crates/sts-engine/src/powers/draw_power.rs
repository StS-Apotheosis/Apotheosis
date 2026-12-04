//! Java: com/megacrit/cardcrawl/powers/DrawPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `DrawPower`.
pub struct DrawPower;

/// The generated id the class registers under (`PowerId::Draw`).
pub const ID: PowerId = PowerId::Draw;

/// `new DrawPower(owner, amount)` (:15-32).
pub fn new(g: &mut Game, owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription (:20), loadRegion: text and images only; `type` is set just below
    // (:22-28) and again by `updateDescription` at every change of the amount.
    if amount < 0 {
        p.ty = PowerType::Debuff;
    } else {
        p.ty = PowerType::Buff;
    }
    p.is_turn_based = false;
    // :31, `AbstractDungeon.player.gameHandSize += amount`: the constructor moves the player's
    // hand size, so a stacked application (a new instance that is then merged) moves it too.
    // A Java `int` sum (JLS §15.18.2): a spec's `master_hand_size` reaches `i32::MAX`, and the
    // sum wraps negative there, which the turn-start draw then reads as `amount <= 0`.
    g.player.game_hand_size = g.player.game_hand_size.wrapping_add(amount);
    p
}

/// `updateDescription()`'s write to `type` (:49-67): the text is not modelled.
fn update_description_of(p: &mut Power) {
    if p.amount > 0 {
        p.ty = PowerType::Buff;
    } else {
        p.ty = PowerType::Debuff;
    }
}

impl PowerClass for DrawPower {
    /// Everything it creates (RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onRemove()` (:35-37): `gameHandSize = gameHandSize - this.amount`, a Java `int`
    /// difference that wraps back (the constructor's sum wraps at `i32::MAX`).
    fn on_remove(g: &mut Game, p: PowerRef) {
        let amount = g.powers[p].amount;
        g.player.game_hand_size = g.player.game_hand_size.wrapping_sub(amount);
    }

    /// `reducePower(reduceAmount)` (:40-46).
    fn reduce_power(g: &mut Game, p: PowerRef, reduce_amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount -= reduce_amount;
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
    }

    /// `updateDescription()` (:49-67).
    fn update_description(g: &mut Game, p: PowerRef) {
        update_description_of(&mut g.powers[p]);
    }
}
