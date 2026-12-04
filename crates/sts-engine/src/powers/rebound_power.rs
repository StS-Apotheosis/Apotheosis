//! Java: com/megacrit/cardcrawl/powers/ReboundPower.java

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::{CardType, PowerType};
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `ReboundPower`.
pub struct ReboundPower;

/// The generated id the class registers under (`PowerId::Rebound`).
pub const ID: PowerId = PowerId::Rebound;

crate::java_fields! {
    /// J:powers/ReboundPower.java:16
    pub struct Fields {
        just_evoked: bool = "justEvoked",
    }
}

/// `new ReboundPower(owner)` (:18-27).
pub fn new(owner: Creature) -> Power {
    let mut p = Power::base(ID, owner);
    p.data = PowerData::Rebound(Fields { just_evoked: true });
    p.amount = 1;
    // updateDescription, loadRegion: text and images only
    p.is_turn_based = true;
    p.ty = PowerType::Buff;
    p
}

impl PowerClass for ReboundPower {
    /// Everything it creates (Reduce/RemoveSpecificPowerAction) is ported; UseCardAction's rebound path moves the card (`moveToDeck(c, false)`).
    const PORTED: bool = true;
    type Fields = Fields;

    /// `onAfterUseCard(card, action)` (:39-50).
    fn on_after_use_card(g: &mut Game, p: PowerRef, card: CardRef, action: &mut UseCardAction) {
        if Self::f(g, p).just_evoked {
            Self::f_mut(g, p).just_evoked = false;
        } else {
            if g.cards[card].card_type() != CardType::Power {
                // flash: cosmetic
                action.rebound_card = true;
            }
            let owner = g.powers[p].owner;
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    /// `atEndOfTurn(isPlayer)` (:53-57).
    fn at_end_of_turn(g: &mut Game, p: PowerRef, is_player: bool) {
        if is_player {
            let owner = g.powers[p].owner;
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:30-36): text
}
