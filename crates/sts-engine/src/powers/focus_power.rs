//! Java: com/megacrit/cardcrawl/powers/FocusPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `FocusPower`.
pub struct FocusPower;

/// The generated id the class registers under (`PowerId::Focus`).
pub const ID: PowerId = PowerId::Focus;

/// `new FocusPower(owner, amount)` (:15-23).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    update_description_of(&mut p);
    // loadRegion: image
    p.can_go_negative = true;
    p
}

/// `updateDescription()` (:69-78) on a power object: the text is not modelled; `type` follows
/// the sign of `amount`.
fn update_description_of(p: &mut Power) {
    if p.amount > 0 {
        p.ty = PowerType::Buff;
    } else {
        p.ty = PowerType::Debuff;
    }
}

impl PowerClass for FocusPower {
    /// Ported in full (the multi-character port's S10 orb unit). The orbs read the power by id
    /// (`applyFocus`); core refreshes them where a power changes (`onModifyPower`,
    /// RemoveSpecificPowerAction). Spire Shield's Bash builds one for a player with orb slots.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:31-49).
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale: display
        g.powers[p].amount += stack_amount;
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        // FOCUSED achievement (:37-39): not game state
        let pw = &mut g.powers[p];
        if pw.amount >= 999 {
            pw.amount = 999;
        }
        if pw.amount <= -999 {
            pw.amount = -999;
        }
    }

    /// `reducePower(reduceAmount)` (:52-66). It queues the removal by `NAME`, the localized
    /// name, which is "Focus" in English, the same string as the id.
    fn reduce_power(g: &mut Game, p: PowerRef, reduce_amount: i32) {
        // fontScale: display
        g.powers[p].amount -= reduce_amount;
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        let pw = &mut g.powers[p];
        if pw.amount >= 999 {
            pw.amount = 999;
        }
        if pw.amount <= -999 {
            pw.amount = -999;
        }
    }

    /// `updateDescription()` (:69-78).
    fn update_description(g: &mut Game, p: PowerRef) {
        update_description_of(&mut g.powers[p]);
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:26-28): sound
}
