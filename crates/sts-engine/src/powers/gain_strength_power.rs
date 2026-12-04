//! Java: com/megacrit/cardcrawl/powers/GainStrengthPower.java
//!
//! Dark Shackles' "Shackled": the Strength a monster lost this turn comes back at the end of its
//! turn. A DEBUFF (so Artifact would negate it; Dark Shackles applies it only without Artifact),
//! clamped to ±999 like StrengthPower.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::canonical::fields::NoFields;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef, strength_power};

/// `GainStrengthPower`.
pub struct GainStrengthPower;

/// The generated id the class registers under (`PowerId::Shackled`).
pub const ID: PowerId = PowerId::Shackled;

/// The ±999 clamp of the constructor, `stackPower` and `reducePower`.
fn clamp(p: &mut Power) {
    if p.amount >= 999 {
        p.amount = 999;
    }
    if p.amount <= -999 {
        p.amount = -999;
    }
}

/// `new GainStrengthPower(owner, newAmount)` (:15-30): a DEBUFF, clamped to ±999.
pub fn new(owner: Creature, new_amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = new_amount;
    p.ty = PowerType::Debuff;
    // updateDescription, loadRegion: text and images only
    clamp(&mut p);
    p
}

impl PowerClass for GainStrengthPower {
    /// Everything it creates (ApplyPowerAction, StrengthPower, RemoveSpecificPowerAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:38-52): the removal (by id) on top at amount 0, then the
    /// clamp.
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount = g.powers[p].amount.wrapping_add(amount);
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        clamp(&mut g.powers[p]);
    }

    /// `reducePower(reduceAmount)` (:55-69): as `stackPower`, the other way. The removal names
    /// `NAME`, the localized name, which is "Shackled" in English: the id.
    fn reduce_power(g: &mut Game, p: PowerRef, amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount = g.powers[p].amount.wrapping_sub(amount);
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        clamp(&mut g.powers[p]);
    }

    /// `atEndOfTurn(isPlayer)` (:77-81): `ApplyPowerAction(owner, owner, StrengthPower(owner,
    /// amount), amount)`, then the removal (by id), both at the bottom.
    fn at_end_of_turn(g: &mut Game, p: PowerRef, _is_player: bool) {
        // flash: cosmetic
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let s = strength_power::new(owner, amount);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, amount);
        add_to_bottom(g, Action::ApplyPower(a));
        let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:33-35): sound
    //   updateDescription (:72-74): text
}
