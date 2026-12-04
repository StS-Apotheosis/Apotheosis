//! Java: com/megacrit/cardcrawl/powers/EnergizedBluePower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::characters::abstract_player;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, abstract_power};

/// `EnergizedBluePower`.
pub struct EnergizedBluePower;

/// The generated id the class registers under (`PowerId::EnergizedBlue`).
pub const ID: PowerId = PowerId::EnergizedBlue;

/// `new EnergizedBluePower(owner, energyAmt)` (:15-26).
pub fn new(owner: Creature, energy_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = energy_amt;
    // :20-22
    if p.amount >= 999 {
        p.amount = 999;
    }
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for EnergizedBluePower {
    /// Everything it creates (RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:29-34).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // :30
        abstract_power::stack_power(g, p, stack_amount);
        // :31-33
        if g.powers[p].amount >= 999 {
            g.powers[p].amount = 999;
        }
    }

    /// `onEnergyRecharge()` (:46-50).
    fn on_energy_recharge(g: &mut Game, p: PowerRef) {
        // :47 flash(): cosmetic
        // :48
        let amount = g.powers[p].amount;
        abstract_player::gain_energy(g, amount);
        // :49
        let owner = g.powers[p].owner;
        let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:37-43): text
}
