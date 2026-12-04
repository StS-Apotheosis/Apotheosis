//! Java: com/megacrit/cardcrawl/powers/DexterityPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `DexterityPower`.
pub struct DexterityPower;

/// The generated id the class registers under (`PowerId::Dexterity`).
pub const ID: PowerId = PowerId::Dexterity;

/// `new DexterityPower(owner, amount)` (:14-30): the amount clamped to ±999, `type` from its
/// sign (`updateDescription`), `canGoNegative`.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    if p.amount >= 999 {
        p.amount = 999;
    }
    if p.amount <= -999 {
        p.amount = -999;
    }
    update_description_of(&mut p);
    // loadRegion: images only
    p.can_go_negative = true;
    p
}

/// `updateDescription()` (:72-81): the text is not modelled; `type` follows the sign of amount.
fn update_description_of(p: &mut Power) {
    if p.amount > 0 {
        p.ty = PowerType::Buff;
    } else {
        p.ty = PowerType::Debuff;
    }
}

/// The ±999 clamp that ends `stackPower` and `reducePower`.
fn clamp(g: &mut Game, p: PowerRef) {
    let pw = &mut g.powers[p];
    if pw.amount >= 999 {
        pw.amount = 999;
    }
    if pw.amount <= -999 {
        pw.amount = -999;
    }
}

impl PowerClass for DexterityPower {
    /// Ported in full (M2 R1).
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `stackPower(stackAmount)` (:38-52): the removal by id is queued on top when the amount
    /// reaches exactly 0, before the clamp.
    fn stack_power(g: &mut Game, p: PowerRef, stack_amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount += stack_amount;
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        clamp(g, p);
    }

    /// `reducePower(reduceAmount)` (:55-69): `stackPower`'s shape with a subtraction.
    fn reduce_power(g: &mut Game, p: PowerRef, reduce_amount: i32) {
        // fontScale: cosmetic
        g.powers[p].amount -= reduce_amount;
        if g.powers[p].amount == 0 {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_top(g, Action::RemoveSpecificPower(a));
        }
        clamp(g, p);
    }

    /// `updateDescription()` (:72-81).
    fn update_description(g: &mut Game, p: PowerRef) {
        update_description_of(&mut g.powers[p]);
    }

    /// `modifyBlock(blockAmount)` (:84-87): `blockAmount + (float) amount` (`i2f`, `fadd`;
    /// javap), 0 when negative (a NaN passes through, as `fcmpg` makes it).
    fn modify_block(g: &Game, p: PowerRef, block: f32, _card: CardRef) -> f32 {
        let v = block + g.powers[p].amount as f32;
        if v < 0.0 { 0.0 } else { v }
    }

    // Overrides with no logic to port:
    //   playApplyPowerSfx (:33-35): sound
}
