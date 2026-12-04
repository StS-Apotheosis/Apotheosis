//! Java: com/megacrit/cardcrawl/powers/TimeWarpPower.java
//!
//! Time Eater's Time Warp (Act 3): counts the cards played; at the twelfth the count resets,
//! the player's turn ends early (`GameActionManager.callEndTurnEarlySequence`, core) and every
//! monster gains 2 Strength. The count is the power's amount (public).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::{add_to_bottom, call_end_turn_early_sequence};
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `TimeWarpPower`.
pub struct TimeWarpPower;

/// The generated id the class registers under (`PowerId::TimeWarp`).
pub const ID: PowerId = PowerId::TimeWarp;

/// `COUNTDOWN_AMT` (:21).
const COUNTDOWN_AMT: i32 = 12;
/// `STR_AMT` (:20).
const STR_AMT: i32 = 2;

/// `new TimeWarpPower(owner)` (:23-31): amount 0, a BUFF.
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = 0;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for TimeWarpPower {
    /// It creates StrengthPower and ApplyPowerAction, and calls the action manager's
    /// `callEndTurnEarlySequence` (UseCardAction, the ExhaustCard effect, the end-turn marker):
    /// all ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onAfterUseCard(card, action)` (:44-61): the count rises; at 12 it resets, the turn ends
    /// early (`callEndTurnEarlySequence()`), and then (an enhanced-for over the group's list
    /// whose body only queues) `ApplyPowerAction(m, m, new StrengthPower(m, 2), 2)` for every
    /// monster, dead or not. The flash, the sound, the border flash and the "turn end" text are
    /// display.
    fn on_after_use_card(g: &mut Game, p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
        g.powers[p].amount += 1;
        if g.powers[p].amount == COUNTDOWN_AMT {
            g.powers[p].amount = 0;
            call_end_turn_early_sequence(g);
            let mut mi = 0;
            while let Some(m) = g.mons.ref_at(mi) {
                let cme_len = g.mons.list.len();
                mi += 1;
                let me = Creature::Monster(m);
                let s = strength_power::new(me, STR_AMT);
                let a = ApplyPowerAction::new(g, Some(me), Some(me), s, STR_AMT);
                add_to_bottom(g, Action::ApplyPower(a));
                crate::cme_guard!(cme_len, g.mons.list.len(), mi);
            }
        }
        // updateDescription: text
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:34-36): sound
    //   updateDescription (:39-41): text
}
