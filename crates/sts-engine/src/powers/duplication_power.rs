//! Java: com/megacrit/cardcrawl/powers/DuplicationPower.java
//!
//! The Duplication Potion's power: the next card played (any type) is played again, the way
//! Double Tap replays an attack: a `makeSameInstanceOf` copy goes to the bottom of limbo and into
//! the card queue right behind the item being played (autoplayed, no energy); the copy is
//! `purgeOnUse`, so its `UseCardAction` poofs it. It lasts until the end of the round.

use crate::actions::Action;
use crate::actions::common::reduce_power_action::ReducePowerAction;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::{add_card_queue_item, add_to_bottom};
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::abstract_card::CardAt;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `DuplicationPower`.
pub struct DuplicationPower;

/// The generated id the class registers under (`PowerId::DuplicationPower`).
pub const ID: PowerId = PowerId::DuplicationPower;

/// `new DuplicationPower(owner, amount)` (:19-26).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for DuplicationPower {
    /// Everything it creates (the queued copy, RemoveSpecificPowerAction, ReducePowerAction) is
    /// ported.
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:38-63).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, action: &mut UseCardAction) {
        if !g.cards[card].purge_on_use && g.powers[p].amount > 0 {
            // flash: cosmetic
            // `(AbstractMonster)action.target`: the UseCardAction's own `target`, which
            // `useCard` fills with the monster argument (never the player).
            let m = action.target.map(|t| {
                t.monster()
                    .expect("UseCardAction.target is an AbstractMonster")
            });
            let tmp = abstract_card::make_same_instance_of_in(g, CardAt::Arena(card));
            let tmp = g.cards.push(tmp);
            // limbo.addToBottom(tmp) (J:cards/CardGroup.java:508-510)
            g.player.limbo.insert(0, tmp);
            // current_x/y, target_x/y: layout
            if let Some(m) = m {
                abstract_card::calculate_card_damage(g, tmp, Some(m));
            }
            g.cards[tmp].purge_on_use = true;
            let energy_on_use = g.cards[card].energy_on_use;
            let item = CardQueueItem::new(tmp, m, energy_on_use, true, true);
            add_card_queue_item(g, item, true);
            g.powers[p].amount -= 1;
            if g.powers[p].amount == 0 {
                let owner = g.powers[p].owner;
                let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
                add_to_bottom(g, Action::RemoveSpecificPower(a));
            }
        }
    }

    /// `atEndOfRound()` (:66-72).
    fn at_end_of_round(g: &mut Game, p: PowerRef) {
        let owner = g.powers[p].owner;
        if g.powers[p].amount == 0 {
            let a = RemoveSpecificPowerAction::by_id(Some(owner), Some(owner), ID);
            add_to_bottom(g, Action::RemoveSpecificPower(a));
        } else {
            let a = ReducePowerAction::by_id(Some(owner), Some(owner), ID, 1);
            add_to_bottom(g, Action::ReducePower(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:29-35): text
}
