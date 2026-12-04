//! Java: com/megacrit/cardcrawl/powers/BlurPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BlurPower`.
pub struct BlurPower;

/// The generated id the class registers under (`PowerId::Blur`).
pub const ID: PowerId = PowerId::Blur;

/// `new BlurPower(owner, amount)` (:15-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // description, loadRegion: text and images only
    p.is_turn_based = true;
    p
}

impl PowerClass for BlurPower {
    /// Its effect is the start-of-turn block test (`actions/game_action_manager.rs`, by id).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfRound()` (:35-41).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        if g.powers[p].amount == 0 {
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:26-32): text
}
