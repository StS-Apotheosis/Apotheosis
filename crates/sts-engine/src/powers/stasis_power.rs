//! Java: com/megacrit/cardcrawl/powers/StasisPower.java (M5, the Bronze Orb's Stasis).
//!
//! The power holds the card ApplyStasisAction took (it is in no pile once ShowCardAction has
//! taken it out of limbo: canonical traversal step 7 reaches it through the power's `card`), and
//! gives a same-uuid copy back when its owner dies with 0 HP (`die(true)` runs `onDeath` only
//! then: the orb killed, or its SuicideAction at the Automaton's death).

use crate::actions::Action;
use crate::actions::common::make_temp_card_in_discard_action::MakeTempCardInDiscardAction;
use crate::actions::common::make_temp_card_in_hand_action::MakeTempCardInHandAction;
use crate::actions::game_action_manager::add_to_bottom;
use crate::cards::CardRef;
use crate::creature::Creature;
use crate::game::Game;
use crate::generated::ids::PowerId;
use crate::powers::{Power, PowerClass, PowerData, PowerRef};

/// `StasisPower`.
pub struct StasisPower;

/// The generated id the class registers under (`PowerId::Stasis`).
pub const ID: PowerId = PowerId::Stasis;

crate::java_fields! {
    /// J:powers/StasisPower.java:15
    pub struct Fields {
        card: Option<CardRef> = "card",
    }
}

/// `new StasisPower(owner, card)` (:17-25): amount -1, the base type (BUFF) and priority; the
/// name, `updateDescription` (the card's name in the text) and `loadRegion` are text and images.
/// ApplyStasisAction calls it through the Bronze Orb's [`crate::powers::PowerCardCtor`].
pub fn new(owner: Creature, card: CardRef) -> Power {
    let mut p = Power::base(ID, owner);
    p.data = PowerData::Stasis(Fields { card: Some(card) });
    p.amount = -1;
    p
}

impl PowerClass for StasisPower {
    /// Ported in full (M5): `onDeath` and the two actions it queues.
    const PORTED: bool = true;
    type Fields = Fields;

    /// `onDeath()` (:33-39): with a hand of any size but 10, `MakeTempCardInHandAction(card,
    /// false, true)` (one card, not centred, the same uuid), else `MakeTempCardInDiscardAction(
    /// card, true)` (one card, the same uuid), at the bottom. The held card is each action's
    /// template: the copy is `makeSameInstanceOf` (a new object with the card's uuid).
    fn on_death(g: &mut Game, p: PowerRef) {
        let card = Self::f(g, p)
            .card
            .expect("StasisPower holds its card from the constructor on");
        if g.player.hand.len() != 10 {
            let mut a = MakeTempCardInHandAction::new_centered(g, card, false);
            a.same_uuid = true;
            add_to_bottom(g, Action::MakeTempCardInHand(a));
        } else {
            let mut a = MakeTempCardInDiscardAction::new(card, 1);
            a.same_uuid = true;
            add_to_bottom(g, Action::MakeTempCardInDiscard(a));
        }
    }

    // Overrides with no logic to port:
    //   updateDescription (:28-30): text
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:powers/StasisPower.java): the constructor, and `onDeath`'s split at a hand
    //! of 10.

    use super::*;
    use crate::cards::abstract_card;
    use crate::generated::enums::PowerType;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    /// :17-25: amount -1, BUFF, the base priority, the card held.
    #[test]
    fn constructor() {
        let p = new(Creature::Player, CardRef(7));
        assert_eq!(
            (p.id, p.amount, p.ty, p.priority, p.is_turn_based),
            (ID, -1, PowerType::Buff, 5, false)
        );
        assert_eq!(
            p.data,
            PowerData::Stasis(Fields {
                card: Some(CardRef(7))
            })
        );
    }

    /// canonical_state.md §5.1: a card the power holds, in no pile (ShowCardAction took it out
    /// of limbo), is reached through the power at step 7, or through the ApplyPowerAction's
    /// power while that waits (step 4): the dump numbers it, and it is no orphan.
    #[test]
    fn the_dump_reaches_the_held_card() {
        use crate::actions::common::apply_power_action::ApplyPowerAction;
        use crate::canonical::dump::dump_fresh;
        let spec = CombatSpec::ironclad_starter(1, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        let r = g.mons.list[0].r;
        let owner = Creature::Monster(r);
        let c = abstract_card::make_copy(CardId::Bludgeon, &mut g.ids);
        let c = g.cards.push(c);
        let card_of = |s: &crate::canonical::json::Value, f: &crate::canonical::json::Value| {
            let ord = f.get("card").and_then(|v| v.as_i64()).expect("an ordinal");
            let cards = s.get("cards").and_then(|v| v.as_array()).unwrap();
            assert!((ord as usize) < cards.len());
            assert_eq!(
                s.get("orphans").and_then(|v| v.as_array()).map(<[_]>::len),
                Some(0)
            );
        };
        // Step 4: the queued ApplyPowerAction's power.
        let a = ApplyPowerAction::new(&mut g, Some(owner), Some(owner), new(owner, c), -1);
        let p = a.power_to_apply;
        g.am.actions.push_back(Action::ApplyPower(a));
        let s = dump_fresh(&g);
        let queued = &s
            .get("am")
            .unwrap()
            .get("actions")
            .unwrap()
            .as_array()
            .unwrap();
        let f = queued
            .last()
            .unwrap()
            .get("f")
            .unwrap()
            .get("powerToApply")
            .unwrap();
        card_of(&s, f.get("f").unwrap());
        // Step 7: the power on its owner.
        g.am.actions.clear();
        g.mons.get_mut(r).c.powers.push(p);
        let s = dump_fresh(&g);
        let mon = &s.get("monsters").unwrap().as_array().unwrap()[0];
        let pw = mon
            .get("powers")
            .unwrap()
            .as_array()
            .unwrap()
            .last()
            .unwrap();
        card_of(&s, pw.get("f").unwrap());
    }

    /// :33-39: a hand of 5 gets a MakeTempCardInHandAction (one card, not centred, same uuid);
    /// a hand of 10 a MakeTempCardInDiscardAction (one card, same uuid). Both at the bottom,
    /// with the held card as the template.
    #[test]
    fn on_death_returns_the_card_to_hand_or_discard() {
        for hand in [5, 10] {
            let spec = CombatSpec::ironclad_starter(1, EncounterId::Cultist);
            let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
            assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
            while g.player.hand.len() < hand {
                let c = abstract_card::make_copy(CardId::Wound, &mut g.ids);
                let c = g.cards.push(c);
                g.player.hand.push(c);
            }
            let c = abstract_card::make_copy(CardId::Bludgeon, &mut g.ids);
            let c = g.cards.push(c);
            let owner = Creature::Monster(g.mons.list[0].r);
            let p = g.powers.alloc(new(owner, c));
            g.am.actions.clear();
            StasisPower::on_death(&mut g, p);
            assert_eq!(g.am.actions.len(), 1);
            match (hand, &g.am.actions[0]) {
                (5, Action::MakeTempCardInHand(a)) => {
                    assert_eq!(a.c, c);
                    assert_eq!(a.base.amount, 1);
                    assert!(a.same_uuid && !a.is_other_card_in_center);
                }
                (10, Action::MakeTempCardInDiscard(a)) => {
                    assert_eq!((a.c, a.num_cards), (c, 1));
                    assert!(a.same_uuid);
                }
                other => panic!("{other:?}"),
            }
        }
    }
}
