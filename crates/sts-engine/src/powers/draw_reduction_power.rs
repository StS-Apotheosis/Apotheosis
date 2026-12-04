//! Java: com/megacrit/cardcrawl/powers/DrawReductionPower.java
//!
//! Time Eater's Head Slam debuff (Act 3): the player's `gameHandSize` falls by one while it is
//! held (the application and the removal move it), and it reduces by one at the end of every
//! round after the one it was applied in.

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `DrawReductionPower`.
pub struct DrawReductionPower;

/// The generated id the class registers under (`PowerId::DrawReduction`).
pub const ID: PowerId = PowerId::DrawReduction;

crate::java_fields! {
    /// J:powers/DrawReductionPower.java:14
    pub struct Fields {
        just_applied: bool = "justApplied",
    }
}

/// `new DrawReductionPower(owner, amount)` (:16-25): a turn-based DEBUFF, `justApplied` true.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p.is_turn_based = true;
    p.data = PowerData::DrawReduction(Fields { just_applied: true });
    p
}

impl PowerClass for DrawReductionPower {
    /// It creates ReducePowerAction, ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `onInitialApplication()` (:28-30): `AbstractDungeon.player.gameHandSize--` (the player's,
    /// whoever the owner is). A Java `int` decrement: it wraps at `i32::MIN`, which a Draw power
    /// (`draw_power::new`) leaves after its own wrap at a spec's `i32::MAX` hand size.
    fn on_initial_application(g: &mut Game, _p: PowerRef) {
        g.player.game_hand_size = g.player.game_hand_size.wrapping_sub(1);
    }

    /// `atEndOfRound()` (:33-39): the first end of round only clears `justApplied`; later ones
    /// queue `ReducePowerAction(owner, owner, "Draw Reduction", 1)` at the bottom.
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        if Self::f(g, p).just_applied {
            Self::f_mut(g, p).just_applied = false;
        } else {
            let owner = g.powers[p].owner;
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    /// `onRemove()` (:42-44): `AbstractDungeon.player.gameHandSize++`, a Java `int` increment
    /// that wraps at `i32::MAX`.
    fn on_remove(g: &mut Game, _p: PowerRef) {
        g.player.game_hand_size = g.player.game_hand_size.wrapping_add(1);
    }

    // Overrides with no logic to port:
    //   updateDescription (:47-53): text
}
