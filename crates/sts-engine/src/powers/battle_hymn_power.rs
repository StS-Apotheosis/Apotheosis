//! Java: com/megacrit/cardcrawl/powers/watcher/BattleHymnPower.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::{CardId, PowerId};
use crate::monsters::monster_group;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BattleHymnPower`.
pub struct BattleHymnPower;

/// The generated id the class registers under (`PowerId::BattleHymn`).
pub const ID: PowerId = PowerId::BattleHymn;

/// `new BattleHymnPower(owner, amt)` (:15-22).
pub fn new(owner: Creature, amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for BattleHymnPower {
    /// Everything it creates (MakeTempCardInHandAction, Smite) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:25-30): unless every monster is basically dead, `amount` Smites into
    /// the hand (`new Smite()`, `isOtherCardInCenter` false).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        if !monster_group::are_monsters_basically_dead(g) {
            let amount = g.powers[p].amount;
            let smite = abstract_card::make_copy(CardId::Smite, &mut g.ids);
            let card = g.cards.push(smite);
            let mut a = MakeTempCardInHandAction::new(g, card, amount);
            a.is_other_card_in_center = false;
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        }
    }

    /// `stackPower(stackAmount)` (:33-36).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        let pw = &mut g.powers[p];
        pw.amount = pw.amount.wrapping_add(amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:39-45): text
}
