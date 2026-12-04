//! Java: com/megacrit/cardcrawl/powers/ChokePower.java

use crate::actions::Action;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::PowerType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `ChokePower`.
pub struct ChokePower;

/// The generated id the class registers under (`PowerId::Choked`).
pub const ID: PowerId = PowerId::Choked;

/// `new ChokePower(owner, amount)` (:17-25): a DEBUFF, not turn-based.
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // description, loadRegion: text and images only
    p.ty = PowerType::Debuff;
    p
}

impl PowerClass for ChokePower {
    /// Everything it creates (RemoveSpecificPowerAction, LoseHPAction) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:28-30): `RemoveSpecificPowerAction(owner, owner, "Choked")`, at the bottom.
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    /// `onUseCard(card, action)` (:33-36): `LoseHPAction(owner, null, amount)`, at the bottom
    /// (`flash` is cosmetic).
    fn on_use_card(g: &mut Game, p: PowerRef, _card: CardRef, _action: &mut UseCardAction) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let a = LoseHPAction::new(Some(owner), None, amount);
        add_to_bottom(g, Action::LoseHP(a));
    }
}
