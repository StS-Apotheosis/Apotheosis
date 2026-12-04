//! Java: com/megacrit/cardcrawl/powers/EchoPower.java

use crate::actions::game_action_manager::add_card_queue_item;
use crate::actions::utility::use_card_action::UseCardAction;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{CardRef, abstract_card};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `EchoPower`.
pub struct EchoPower;

/// The generated id the class registers under (`PowerId::EchoForm`).
pub const ID: PowerId = PowerId::EchoForm;

crate::java_fields! {
    /// J:powers/EchoPower.java:18
    pub struct Fields {
        cards_doubled_this_turn: i32 = "cardsDoubledThisTurn",
    }
}

/// `new EchoPower(owner, amount)` (:20-27).
pub fn new(owner: Creature, amount: i32) -> Power {
    let mut p = Power::base(ID, owner);
    p.amount = amount;
    p.data = PowerData::EchoForm(Fields {
        cards_doubled_this_turn: 0,
    });
    // updateDescription, loadRegion: text and images only
    p
}

impl PowerClass for EchoPower {
    /// Everything it creates (the queued copy) is ported.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `atStartOfTurn()` (:39-41).
    fn at_start_of_turn(g: &mut Game, p: PowerRef) {
        Self::f_mut(g, p).cards_doubled_this_turn = 0;
    }

    /// `onUseCard(card, action)` (:44-66).
    /// The first `amount` cards played each turn (not counting the copies) are played again, as
    /// DoubleTapPower does: a `makeSameInstanceOf` copy to the bottom of limbo and into the card
    /// queue right behind the item being played (autoplayed, no energy), `purgeOnUse`. The power
    /// never decreases.
    fn on_use_card(g: &mut Game, p: PowerRef, card: CardRef, action: &mut UseCardAction) {
        // :45
        if !g.cards[card].purge_on_use
            && g.powers[p].amount > 0
            && g.am.cards_played_this_turn.len() as i32 - Self::f(g, p).cards_doubled_this_turn
                <= g.powers[p].amount
        {
            Self::f_mut(g, p).cards_doubled_this_turn += 1;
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
            // :64
            let energy_on_use = g.cards[card].energy_on_use;
            let item = CardQueueItem::new(tmp, m, energy_on_use, true, true);
            add_card_queue_item(g, item, true);
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:30-36): text
}
