//! Java: com/megacrit/cardcrawl/cards/curses/Doubt.java — the constructor's values (cost -2,
//! CURSE, NONE) come from the jar dump (`CardDef`).
//!
//! At the end of the turn it queues itself with `dontTriggerOnUseCard` set, so the card queue
//! plays it although `canUse` is false (J:actions/GameActionManager.java:211-212), and its `use`
//! then gives the player 1 Weak; `triggerWhenDrawn` clears the flag again.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::common::set_dont_trigger_action::SetDontTriggerAction;
use crate::actions::game_action_manager::{add_to_bottom, add_to_top};
use crate::cards::abstract_card::CardClass;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::weak_power;

/// `Doubt`.
pub struct Doubt;

/// The generated id the class registers under (`CardId::Doubt`).
pub const ID: CardId = CardId::Doubt;

impl CardClass for Doubt {
    /// Ported in full (M2 T1b): SetDontTriggerAction is ported, WeakPower since M1.
    const PORTED: bool = true;

    /// `use(p, m)` (:33-37): Weak with `isSourceMonster = true`, from the player to the player.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if g.cards[c].dont_trigger_on_use {
            let p = Creature::Player;
            let w = weak_power::new(p, 1, true);
            let a = ApplyPowerAction::new(g, Some(p), Some(p), w, 1);
            add_to_top(g, Action::ApplyPower(a));
        }
    }

    /// `triggerWhenDrawn()` (:40-42).
    fn trigger_when_drawn(g: &mut Game, c: CardRef) {
        add_to_bottom(
            g,
            Action::SetDontTrigger(SetDontTriggerAction::new(c, false)),
        );
    }

    /// `triggerOnEndOfTurnForPlayingCard()` (:45-48): `cardQueue.add`, straight onto the end of
    /// the queue (not `addCardQueueItem`).
    fn trigger_on_end_of_turn_for_playing_card(g: &mut Game, c: CardRef) {
        g.cards[c].dont_trigger_on_use = true;
        let energy = g.player.energy;
        g.am.card_queue
            .push_back(CardQueueItem::end_turn_auto_play(c, energy, true));
    }

    /// `upgrade()` (:51-52): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:55-57): the constructor (`new`)
}
