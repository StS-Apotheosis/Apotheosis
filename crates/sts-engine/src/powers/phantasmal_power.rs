//! Java: com/megacrit/cardcrawl/powers/PhantasmalPower.java

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, double_damage_power};

/// `PhantasmalPower`.
pub struct PhantasmalPower;

/// The generated id the class registers under (`PowerId::Phantasmal`).
pub const ID: PowerId = PowerId::Phantasmal;

/// `new PhantasmalPower(owner, amount)` (:15-22).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for PhantasmalPower {
    /// Everything it creates (DoubleDamagePower through ApplyPowerAction, ReducePowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:34-38).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        // :35 flash(): cosmetic
        // :36
        let pw = double_damage_power::new(owner, 1, false);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), pw, amount);
        add_to_bottom(g, Action::ApplyPower(a));
        // :37
        let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
        add_to_bottom(g, Action::ReducePower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:25-31): text
}
