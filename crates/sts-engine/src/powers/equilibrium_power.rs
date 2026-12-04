//! Java: com/megacrit/cardcrawl/powers/EquilibriumPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `EquilibriumPower`.
pub struct EquilibriumPower;

/// The generated id the class registers under (`PowerId::Equilibrium`).
pub const ID: PowerId = PowerId::Equilibrium;

/// `new EquilibriumPower(owner, amount)` (:17-25).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // description, loadRegion: text and images only
    p.is_turn_based = true;
    p
}

impl PowerClass for EquilibriumPower {
    /// Everything it creates (Reduce/RemoveSpecificPowerAction) is ported; the end-of-turn discard reads its id (`actions/common/discard_at_end_of_turn_action.rs`).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfTurn(isPlayer)` (:37-45).
    fn at_end_of_turn(g: &mut Game, _p: PowerRef, is_player: bool) {
        if is_player {
            for i in 0..g.player.hand.len() {
                let c = g.player.hand[i];
                if !g.cards[c].is_ethereal {
                    g.cards[c].retain = true;
                }
            }
        }
    }

    /// `atEndOfRound()` (:48-54).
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
    //   updateDescription (:28-34): text
}
