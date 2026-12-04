//! Java: com/megacrit/cardcrawl/powers/SlowPower.java
//!
//! Giant Head's Slow (Act 3): every card played stacks it by one through an ApplyPowerAction,
//! NORMAL damage it receives grows by 10% per stack, and the stack resets to 0 at the end of
//! each round (the power stays).

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `SlowPower`.
pub struct SlowPower;

/// The generated id the class registers under (`PowerId::Slow`).
pub const ID: PowerId = PowerId::Slow;

/// `new SlowPower(owner, amount)` (:18-26): a DEBUFF.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for SlowPower {
    /// It creates ApplyPowerAction (with itself), ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atEndOfRound()` (:29-32): the stack goes back to 0 (the power is not removed).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        g.powers[p].amount = 0;
        // updateDescription: text
    }

    /// `onAfterUseCard(card, action)` (:43-45): `addToBot(new ApplyPowerAction(owner, owner, new
    /// SlowPower(owner, 1), 1))`.
    fn on_after_use_card(g: &mut Game, p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
        let owner = g.powers[p].owner;
        let s = new(owner, 1);
        let a = ApplyPowerAction::new(g, Some(owner), Some(owner), s, 1);
        add_to_bottom(g, Action::ApplyPower(a));
    }

    /// `atDamageReceive(damage, type)` (:48-50): `damage * (1.0F + amount * 0.1F)` for NORMAL
    /// damage (javap: `fconst_1; i2f; ldc 0.1f; fmul; fadd; fmul`, all float).
    fn at_damage_receive(g: &Game, p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage * (1.0f32 + g.powers[p].amount as f32 * 0.1f32)
        } else {
            damage
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:35-40): text
}
