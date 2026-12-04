//! Java: com/megacrit/cardcrawl/powers/InfiniteBladesPower.java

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

/// `InfiniteBladesPower`.
pub struct InfiniteBladesPower;

/// The generated id the class registers under (`PowerId::InfiniteBlades`).
pub const ID: PowerId = PowerId::InfiniteBlades;

/// `new InfiniteBladesPower(owner, bladeAmt)` (:14-21).
pub fn new(owner: Creature, blade_amt: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = blade_amt;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for InfiniteBladesPower {
    /// Everything it creates (MakeTempCardInHandAction, Shiv) is ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `atStartOfTurn()` (:24-29).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        // :25
        if !monster_group::are_monsters_basically_dead(g) {
            // :26 flash(): cosmetic
            // :27: `new Shiv()` reads the game (Accuracy); `isOtherCardInCenter` false
            let amount = g.powers[p].amount;
            let shiv = abstract_card::new_card(g, CardId::Shiv);
            let shiv = g.cards.push(shiv);
            let mut a = MakeTempCardInHandAction::new(g, shiv, amount);
            a.is_other_card_in_center = false;
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        }
    }

    /// `stackPower(stackAmount)` (:32-35).
    fn stack_power(g: &mut Game, p: PowerRef, amount: i32) {
        // :33 fontScale: cosmetic
        let pw = &mut g.powers[p];
        pw.amount = pw.amount.wrapping_add(amount);
    }

    // Overrides with no logic to port:
    //   updateDescription (:38-44): text
}
