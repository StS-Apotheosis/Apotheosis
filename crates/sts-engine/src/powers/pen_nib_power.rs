//! Java: com/megacrit/cardcrawl/powers/PenNibPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, DamageType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `PenNibPower`.
pub struct PenNibPower;

/// The generated id the class registers under (`PowerId::PenNib`).
pub const ID: PowerId = PowerId::PenNib;

/// `new PenNibPower(owner, amount)` (:17-27): BUFF, turn-based, priority 6.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p.ty = PowerType::Buff;
    p.is_turn_based = true;
    p.priority = 6;
    p
}

impl PowerClass for PenNibPower {
    /// Everything it creates (RemoveSpecificPowerAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:30-34): an Attack queues the removal by id at the bottom.
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, _action: &mut UseCardAction) {
        if g.cards[card].card_type() == CardType::Attack {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        }
    }

    /// `atDamageGive(damage, type)` (:42-44): `damage * 2.0F` for NORMAL (`fconst_2`, `fmul`;
    /// javap).
    fn at_damage_give(_g: &Game, _p: PowerRef, damage: f32, ty: DamageType) -> f32 {
        if ty == DamageType::Normal {
            damage * 2.0
        } else {
            damage
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:37-39): text
}
