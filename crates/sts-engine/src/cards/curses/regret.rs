//! Java: com/megacrit/cardcrawl/cards/curses/Regret.java — unplayable (cost -2); at the end of
//! the player's turn it queues itself as an end-turn autoplay card, whose `use` then costs the
//! player 1 HP per card in hand.

use crate::actions::Action;
use crate::actions::common::lose_hp_action::LoseHPAction;
use crate::actions::game_action_manager::add_to_top;
use crate::cards::abstract_card::CardClass;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Regret`.
pub struct Regret;

/// The generated id the class registers under (`CardId::Regret`).
pub const ID: CardId = CardId::Regret;

// `new Regret()` (:17-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Regret {
    /// Everything it creates (LoseHPAction, the end-turn CardQueueItem) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-36): only as the end-turn autoplay (`dontTriggerOnUseCard`),
    /// `LoseHPAction(player, player, magicNumber, FIRE)` at the **top** of the queue (the effect
    /// is cosmetic).
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if g.cards[c].dont_trigger_on_use {
            let p = Some(Creature::Player);
            let magic = g.cards[c].magic;
            add_to_top(g, Action::LoseHP(LoseHPAction::new(p, p, magic)));
        }
    }

    /// `triggerOnEndOfTurnForPlayingCard()` (:39-43): `magicNumber = baseMagicNumber =` the hand
    /// size now, then `new CardQueueItem(this, true)` at the end of the card queue (as Burn's).
    fn trigger_on_end_of_turn_for_playing_card(g: &mut Game, c: CardRef) {
        g.cards[c].dont_trigger_on_use = true;
        let n = g.player.hand.len() as i32;
        g.cards[c].base_magic = n;
        g.cards[c].magic = n;
        let mut item = CardQueueItem::new(c, None, g.player.energy, false, false);
        item.is_end_turn_auto_play = true;
        g.am.card_queue.push_back(item);
    }

    /// `upgrade()` (:46-47): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:50-52): the constructor (`new`)
}
