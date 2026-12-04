//! Java: com/megacrit/cardcrawl/powers/NoBlockPower.java
//!
//! Panic Button's: no block from cards (`modifyBlockLast` gives 0, so `applyPowersToBlock`
//! zeroes every card's block while the player holds it) for `amount` rounds.

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `NoBlockPower`.
pub struct NoBlockPower;

/// The generated id the class registers under (`PowerId::NoBlockPower`).
pub const ID: PowerId = PowerId::NoBlockPower;

crate::java_fields! {
    /// J:powers/NoBlockPower.java:15
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new NoBlockPower(owner, amount, isSourceMonster)` (:17-30): a turn-based DEBUFF;
/// `justApplied` (initialiser false, :15) is set when a monster applies it after the player's
/// turn ended (`actionManager.turnHasEnded`). Panic Button passes `isSourceMonster = false`.
pub fn new(g: &Game, owner: Creature, amount: i32, is_source_monster: bool) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    let just_applied = g.am.turn_has_ended && is_source_monster;
    p.data = PowerData::NoBlockPower(Fields { just_applied });
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p
}

impl PowerClass for NoBlockPower {
    /// It creates ReducePowerAction and RemoveSpecificPowerAction, both ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atEndOfRound()` (:33-43): `justApplied` is cleared once; otherwise removed (by id) at
    /// amount 0, else reduced by one, at the bottom.
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
        } else {
            let owner = g.powers[p].owner;
            if g.powers[p].amount == 0 {
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            } else {
                let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
                add_to_bottom(g, Action::ReducePower(a));
            }
        }
    }

    /// `modifyBlockLast(blockAmount)` (:51-53): always 0.
    fn modify_block_last(_g: &Game, _p: PowerRef, _block: f32) -> f32 {
        0.0
    }

    // Overrides with no logic to port:
    //   updateDescription (:46-48): text
}
