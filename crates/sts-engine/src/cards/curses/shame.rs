//! Java: com/megacrit/cardcrawl/cards/curses/Shame.java — unplayable (cost -2); at the end of
//! the player's turn it queues itself as an end-turn autoplay card, whose `use` then gives the
//! player 1 Frail.

use crate::actions::Action;
use crate::actions::common::apply_power_action::ApplyPowerAction;
use crate::actions::game_action_manager::add_to_top;
use crate::cards::abstract_card::CardClass;
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;
use crate::powers::frail_power;

/// `Shame`.
pub struct Shame;

/// The generated id the class registers under (`CardId::Shame`).
pub const ID: CardId = CardId::Shame;

// `new Shame()` (:17-29): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Shame {
    /// Everything it creates (ApplyPowerAction, FrailPower, the end-turn CardQueueItem) is
    /// ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:32-36): only as the end-turn autoplay (`dontTriggerOnUseCard`), 1 Frail on
    /// the player (`isSourceMonster` true), at the top of the queue.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if g.cards[c].dont_trigger_on_use {
            let p = Some(Creature::Player);
            let f = frail_power::new(Creature::Player, 1, true);
            let a = ApplyPowerAction::new(g, p, p, f, 1);
            add_to_top(g, Action::ApplyPower(a));
        }
    }

    /// `triggerOnEndOfTurnForPlayingCard()` (:39-42): as Burn's (`new CardQueueItem(this, true)`
    /// at the end of the card queue).
    fn trigger_on_end_of_turn_for_playing_card(g: &mut Game, c: CardRef) {
        g.cards[c].dont_trigger_on_use = true;
        let mut item = CardQueueItem::new(c, None, g.player.energy, false, false);
        item.is_end_turn_auto_play = true;
        g.am.card_queue.push_back(item);
    }

    /// `upgrade()` (:45-46): empty.
    fn upgrade(_card: &mut Card) {}

    // Overrides with no logic to port:
    //   makeCopy (:49-51): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/curses/Shame.java:32-42): the end-turn trigger (:39-42) and `use`'s queue
    //! placement (`addToTop`, :33-35). Lockstep sees the card queue item, but not the top placement: the card queue
    //! is served only once the action queue is empty, and `useCard` queues its `UseCardAction`
    //! after `use` either way.

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::cards::abstract_card;
    use crate::generated::ids::{EncounterId, PowerId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn end_turn_autoplay_queues_itself_and_applies_frail_at_the_top() {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let card = abstract_card::make_copy(ID, &mut g.ids);
        let c = g.cards.push(card);
        g.player.hand.push(c);
        assert!(g.am.actions.is_empty());

        // Played any other way (dontTriggerOnUseCard false), `use` queues nothing.
        abstract_card::use_(&mut g, c, None);
        assert!(g.am.actions.is_empty());

        // `new CardQueueItem(this, true)` at the end of the card queue.
        let queued = g.am.card_queue.len();
        abstract_card::trigger_on_end_of_turn_for_playing_card(&mut g, c);
        assert!(g.cards[c].dont_trigger_on_use);
        assert_eq!(g.am.card_queue.len(), queued + 1);
        let q = *g.am.card_queue.back().unwrap();
        assert_eq!(
            (q.card, q.monster, q.energy_on_use),
            (Some(c), None, g.player.energy)
        );
        assert!(!q.ignore_energy_total && !q.autoplay_card && !q.random_target);
        assert!(q.is_end_turn_auto_play);

        // With an action already queued, the new one goes in front of it.
        g.am.actions
            .push_back(Action::cosmetic(CosmeticClass::Wait));
        abstract_card::use_(&mut g, c, None);
        assert_eq!(g.am.actions.len(), 2);
        let a = &g.am.actions[0];
        let Action::ApplyPower(ap) = a else {
            panic!("{a:?}")
        };
        let p = Some(Creature::Player);
        assert_eq!((ap.base.target, ap.base.source, ap.base.amount), (p, p, 1));
        let f = &g.powers[ap.power_to_apply];
        assert_eq!(
            (f.id, f.owner, f.amount),
            (PowerId::Frail, Creature::Player, 1)
        );
        assert!(matches!(&f.data, crate::powers::PowerData::Frail(x) if x.just_applied));
    }
}
