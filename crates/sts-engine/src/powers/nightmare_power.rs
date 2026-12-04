//! Java: com/megacrit/cardcrawl/powers/NightmarePower.java

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `NightmarePower`.
pub struct NightmarePower;

/// The generated id the class registers under (`PowerId::NightTerror`).
pub const ID: PowerId = PowerId::NightTerror;

crate::java_fields! {
    /// J:powers/NightmarePower.java:16
    pub struct Fields {
        card: Option<CardRef> = "card",
    }
}

/// `new NightmarePower(owner, cardAmt, copyMe)` (:18-27).
/// `card = copyMe.makeStatEquivalentCopy()` then `card.resetAttributes()`: a new card object,
/// held by the power (in the arena, in no pile).
pub fn new(g: &mut Game, owner: Creature, card_amt: i32, copy_me: CardRef) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = card_amt;
    // loadRegion: images only
    // `copyMe.makeStatEquivalentCopy()` (:24): a card of the game, so its `makeCopy()` hook runs.
    let mut copy =
        abstract_card::make_stat_equivalent_copy_in(g, abstract_card::CardAt::Arena(copy_me));
    abstract_card::reset_attributes(&mut copy);
    let card = g.cards.push(copy);
    p.data = PowerData::NightTerror(Fields { card: Some(card) });
    // updateDescription: text
    p
}

impl PowerClass for NightmarePower {
    /// Everything it creates (MakeTempCardInHandAction, RemoveSpecificPowerAction) is ported;
    /// ApplyPowerAction never stacks it (by id, `actions/common/apply_power_action.rs`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atStartOfTurn()` (:35-38).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        let (owner, amount) = (g.powers[p].owner, g.powers[p].amount);
        let card = Self::f(g, p).card.expect("the constructor sets the card");
        let a = MakeTempCardInHandAction::new(g, card, amount);
        add_to_bottom(g, Action::MakeTempCardInHand(a));
        let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
        add_to_bottom(g, Action::RemoveSpecificPower(a));
    }

    // Overrides with no logic to port:
    //   updateDescription (:30-32): text
}
