//! Java: com/megacrit/cardcrawl/cards/status/Burn.java — unplayable (cost -2); at the end of the
//! player's turn it queues itself as an end-turn autoplay card, whose `use` then hits the player.
//! `BurnIncreaseAction` (T2) upgrades Burns directly.

use crate::actions::Action;
use crate::actions::common::damage_action::DamageAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::abstract_card::{self, CardClass};
use crate::cards::card_queue_item::CardQueueItem;
use crate::cards::damage_info::{DamageInfo, DamageInfoRef};
use crate::cards::{Card, CardRef};
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::enums::DamageType;
use crate::generated::ids::CardId;
use crate::monsters::MonRef;

/// `Burn`.
pub struct Burn;

/// The generated id the class registers under (`CardId::Burn`).
pub const ID: CardId = CardId::Burn;

// `new Burn()` (:18-32): the constructor's values come from the jar dump (`CardDef`).

impl CardClass for Burn {
    /// Everything it creates (DamageAction, the end-turn CardQueueItem) is ported.
    const PORTED: bool = true;

    /// `use(p, m)` (:35-45): only as the end-turn autoplay (`dontTriggerOnUseCard`), a THORNS hit
    /// of `magicNumber` on the player, at the bottom of the queue.
    fn use_(g: &mut Game, c: CardRef, _m: Option<MonRef>) {
        if g.cards[c].dont_trigger_on_use {
            let p = Some(Creature::Player);
            let info = DamageInfo::new(p, g.cards[c].magic, DamageType::Thorns);
            let a = DamageAction::new(g, p, DamageInfoRef::Owned(info));
            add_to_bottom(g, Action::Damage(a));
        }
    }

    /// `triggerOnEndOfTurnForPlayingCard()` (:48-51): `cardQueue.add(new CardQueueItem(this,
    /// true))`, i.e. `this(card, null)` (the current energy, no ignore, no autoplay) with
    /// `isEndTurnAutoPlay` set, at the end of the card queue.
    fn trigger_on_end_of_turn_for_playing_card(g: &mut Game, c: CardRef) {
        g.cards[c].dont_trigger_on_use = true;
        let mut item = CardQueueItem::new(c, None, g.player.energy, false, false);
        item.is_end_turn_auto_play = true;
        g.am.card_queue.push_back(item);
    }

    /// `upgrade()` (:59-66). The description lines are text.
    fn upgrade(card: &mut Card) {
        if !card.upgraded {
            abstract_card::upgrade_name(card);
            abstract_card::upgrade_magic_number(card, 2);
        }
    }

    // Overrides with no logic to port:
    //   makeCopy (:54-56): the constructor (`new`)
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:cards/status/Burn.java:35-51): the end-turn trigger (:48-51) and `use`'s queue
    //! placement (`addToBot`, :36-44). Lockstep sees the card queue item, but not the bottom placement: the card queue
    //! is served only once the action queue is empty, and `useCard` queues its `UseCardAction`
    //! after `use` either way.

    use super::*;
    use crate::actions::cosmetic::CosmeticClass;
    use crate::cards::abstract_card;
    use crate::generated::ids::EncounterId;
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn end_turn_autoplay_queues_itself_and_hits_at_the_bottom() {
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

        // With an action already queued, the new one goes behind it.
        g.am.actions
            .push_back(Action::cosmetic(CosmeticClass::Wait));
        abstract_card::use_(&mut g, c, None);
        assert_eq!(g.am.actions.len(), 2);
        let a = &g.am.actions[1];
        let Action::Damage(d) = a else {
            panic!("{a:?}")
        };
        let info = d.info.get(&g);
        let p = Some(Creature::Player);
        assert_eq!(
            (d.base.target, info.owner, info.ty),
            (p, p, DamageType::Thorns)
        );
        assert_eq!(info.base, g.cards[c].magic);
    }
}
