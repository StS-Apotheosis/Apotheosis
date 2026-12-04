//! Java: com/megacrit/cardcrawl/powers/watcher/WrathNextTurnPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::watcher::change_stance_action::ChangeStanceAction;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{PowerId, StanceId};
use crate::powers::{Power, PowerClass, PowerRef};

/// `WrathNextTurnPower`.
pub struct WrathNextTurnPower;

/// The generated id the class registers under (`PowerId::WrathNextTurnPower`).
pub const ID: PowerId = PowerId::WrathNextTurnPower;

/// `new WrathNextTurnPower(owner)` (:14-20). `amount` keeps AbstractPower's -1.
pub fn new(owner: Creature) -> Power {
    // updateDescription, loadRegion: text and images only
    Power::base(ID, owner)
}

impl PowerClass for WrathNextTurnPower {
    /// Everything it creates (ChangeStanceAction, WrathStance, RemoveSpecificPowerAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:28-31).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        // :29
        let a = ChangeStanceAction::new(StanceId::Wrath);
        add_to_bottom(g, Action::ChangeStance(a));
        // :30 the power-instance form
        let owner = g.powers[p].owner;
        let a = RemoveSpecificPowerAction::by_instance(Some(owner), Some(owner), p);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:23-25): text
}
