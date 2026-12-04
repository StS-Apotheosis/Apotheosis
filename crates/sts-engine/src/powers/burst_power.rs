//! Java: com/megacrit/cardcrawl/powers/BurstPower.java

use crate::actions::Action;
use crate::actions::common::remove_specific_power_action::RemoveSpecificPowerAction;
use crate::actions::game_action_manager::{add_card_queue_item, add_to_bottom, add_to_top};
use crate::actions::utility::use_card_action::UseCardAction;
use crate::canonical::fields::NoFields;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerRef};

/// `BurstPower`.
pub struct BurstPower;

/// The generated id the class registers under (`PowerId::Burst`).
pub const ID: PowerId = PowerId::Burst;

/// `new BurstPower(owner, amount)` (:20-27).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for BurstPower {
    const PORTED: bool = true;
    type Fields = NoFields;

    /// `onUseCard(card, action)` (:39-64).
    /// DoubleTapPower's body for a skill: a `makeSameInstanceOf` copy to the bottom of limbo
    /// and into the card queue behind the item being played (autoplayed, no energy,
    /// `purgeOnUse`). Unlike Double Tap, the removal at 0 goes to the top (:61).
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, action: &mut UseCardAction) {
        if !g.cards[card].purge_on_use
            && g.cards[card].card_type() == CardType::Skill
            && g.powers[p].amount > 0
        {
            // flash: cosmetic
            // `(AbstractMonster)action.target`: the UseCardAction's own `target`, which
            // `useCard` fills with the monster argument (never the player).
            let m = action.target.map(|t| {
                t.monster()
                    .expect("UseCardAction.target is an AbstractMonster")
            });
            let tmp =
                abstract_card::make_same_instance_of_in(g, abstract_card::CardAt::Arena(card));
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
                add_to_top(g, Action::RemoveSpecificPower(a));
            }
        }
    }

    /// `atEndOfTurn(isPlayer)` (:67-71).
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
