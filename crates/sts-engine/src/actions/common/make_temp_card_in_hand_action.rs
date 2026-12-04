//! Java: com/megacrit/cardcrawl/actions/common/MakeTempCardInHandAction.java   [CALLS(single)]

use crate::actions::cosmetic::CosmeticClass;
use crate::actions::game_action_manager::add_to_top;
use crate::actions::{Action, ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card};
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::vfx::card_manip::{
    has_master_reality_power, show_card_and_add_to_discard_effect, show_card_and_add_to_hand_effect,
};
use crate::vfx::{self};

/// The hand size past which new cards go to the discard pile (`update()`'s literal 10, :63-65).
const HAND_LIMIT: i32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub struct MakeTempCardInHandAction {
    pub base: ActionBase,
    /// The template: an arena card object only this action holds (its caller made it, e.g.
    /// `new Wound()`); each created card is a copy of it.
    pub c: CardRef,
    pub is_other_card_in_center: bool,
    pub same_uuid: bool,
}

impl MakeTempCardInHandAction {
    /// `new MakeTempCardInHandAction(card, amount)` (:35-43), and through it `(card)` (:31-33,
    /// amount 1) and the forms that then set `isOtherCardInCenter` or `sameUUID` (:45-54, the
    /// fields' initialisers are `true` and `false`). `setValues` is never called: `target` and
    /// `source` stay null and the durations 0. `UnlockTracker.markCardAsSeen` is profile
    /// bookkeeping.
    pub fn new(g: &mut Game, card: CardRef, amount: i32) -> Self {
        let base = ActionBase {
            amount,
            action_type: Some(ActionType::CardManipulation),
            ..ActionBase::default()
        };
        upgrade_under_master_reality(g, card);
        MakeTempCardInHandAction {
            base,
            c: card,
            is_other_card_in_center: true,
            same_uuid: false,
        }
    }

    /// `new MakeTempCardInHandAction(card, isOtherCardInCenter)` (:19-29): amount 1.
    pub fn new_centered(g: &mut Game, card: CardRef, is_other_card_in_center: bool) -> Self {
        let mut a = Self::new(g, card, 1);
        a.is_other_card_in_center = is_other_card_in_center;
        a
    }

    /// `makeNewCard()` (:212-214): a new arena card object.
    fn make_new_card(&self, g: &mut Game) -> CardRef {
        let card = if self.same_uuid {
            abstract_card::make_same_instance_of_in(g, CardAt::Arena(self.c))
        } else {
            abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(self.c))
        };
        g.cards.push(card)
    }

    /// How many cards a case of `addToHand` (:79-137) or `addToDiscard` (:139-210) makes for
    /// `n` (`handAmt` or `discardAmt`): both switch on `this.amount`, and their cases differ
    /// only in the effects' screen positions (display), except in which counts they handle.
    fn count(&self, n: i32) -> i32 {
        match self.base.amount {
            0 => 0,
            1 => i32::from(n == 1),
            2 => {
                if n == 1 || n == 2 {
                    n
                } else {
                    0
                }
            }
            // `addToHand`'s `handAmt == 3` loops `this.amount` (3) times.
            3 => {
                if (1..=3).contains(&n) {
                    n
                } else {
                    0
                }
            }
            // `for (int i = 0; i < n; i++)`
            _ => n.max(0),
        }
    }

    /// `addToHand(handAmt)` (:79-137): one `ShowCardAndAddToHandEffect` per card, a CTOR effect
    /// (its logic runs now; the `MathUtils` positions of the default case are display).
    fn add_to_hand(&self, g: &mut Game, hand_amt: i32) {
        for _ in 0..self.count(hand_amt) {
            let card = self.make_new_card(g);
            show_card_and_add_to_hand_effect::new(g, card);
        }
    }

    /// `addToDiscard(discardAmt)` (:139-210): one three-argument `ShowCardAndAddToDiscardEffect`
    /// per card into `effectList` (the new card goes to the discard pile, the effect holds a copy).
    fn add_to_discard(&self, g: &mut Game, discard_amt: i32) {
        for _ in 0..self.count(discard_amt) {
            let card = self.make_new_card(g);
            let e = show_card_and_add_to_discard_effect::new_copy(g, card);
            vfx::add_to_effect_list(g, e);
        }
    }
}

/// The constructors' `c.upgrade()` for a card that is neither a Curse nor a Status under
/// MasterRealityPower (:24-26, :40-42), through the upgrade's content gate (`upgrade_in`).
fn upgrade_under_master_reality(g: &mut Game, card: CardRef) {
    let ty = g.cards[card].card_type();
    if ty != CardType::Curse && ty != CardType::Status && has_master_reality_power(g) {
        abstract_card::upgrade_in(g, CardAt::Arena(card));
    }
}

impl ActionClass for MakeTempCardInHandAction {
    const CLASS: &'static str = "actions.common.MakeTempCardInHandAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("c", FieldType::Card),
        FieldDecl::new("isOtherCardInCenter", FieldType::Bool),
        FieldDecl::new("sameUUID", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:56-77): the cards that fit go to the hand, the rest to the discard pile,
    /// then a `WaitAction(0.8F)` on top; done on the first call.
    fn update(&mut self, g: &mut Game) {
        // Not Java (docs/PORTING.md step 7): a card of an unported class is not made; the
        // episode stops naming it (`content_gate`). For a ported class a pure test.
        if !abstract_card::content_gate(g, g.cards[self.c].id) {
            self.base.is_done = true;
            return;
        }
        if self.base.amount == 0 {
            self.base.is_done = true;
        } else {
            let mut discard_amount = 0;
            let mut hand_amount = self.base.amount;
            let hand = g.player.hand.len() as i32;
            if self.base.amount + hand > HAND_LIMIT {
                // createHandIsFullDialog(): a ThoughtBubble (display)
                discard_amount = self.base.amount + hand - HAND_LIMIT;
                hand_amount -= discard_amount;
            }
            self.add_to_hand(g, hand_amount);
            self.add_to_discard(g, discard_amount);
            if self.base.amount > 0 {
                add_to_top(g, Action::cosmetic(CosmeticClass::Wait));
            }
            self.base.is_done = true;
        }
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.card(self.c),
            Value::Bool(self.is_other_card_in_center),
            Value::Bool(self.same_uuid),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.c);
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/MakeTempCardInHandAction.java): the constructor's fields,
    //! the split between hand and discard pile at the hand limit (:58-76) and the per-case card
    //! counts of `addToHand`/`addToDiscard` (:79-210), which lockstep reaches only with a hand
    //! near 10.

    use super::*;
    use crate::cards::abstract_card::make_copy;
    use crate::generated::ids::{CardId, EncounterId};
    use crate::settle::{Decision, run_until_decision};
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;
    use crate::vfx::Effect;

    fn game() -> Game {
        let spec = CombatSpec::ironclad_starter(3, EncounterId::Cultist);
        let mut g = start_combat(&spec, TraceOpts::NONE).unwrap();
        assert_eq!(run_until_decision(&mut g), Decision::CombatTurn);
        g
    }

    fn template(g: &mut Game, id: CardId) -> CardRef {
        let t = make_copy(id, &mut g.ids);
        g.cards.push(t)
    }

    #[test]
    fn constructor_sets_amount_and_type_only() {
        let mut g = game();
        let c = template(&mut g, CardId::Wound);
        let a = MakeTempCardInHandAction::new(&mut g, c, 2);
        assert_eq!(a.base.action_type, Some(ActionType::CardManipulation));
        assert_eq!(
            (a.base.amount, a.base.target, a.base.source),
            (2, None, None)
        );
        assert_eq!((a.base.duration, a.base.start_duration), (0.0, 0.0));
        assert_eq!((a.is_other_card_in_center, a.same_uuid), (true, false));
        let b = MakeTempCardInHandAction::new_centered(&mut g, c, false);
        assert_eq!((b.base.amount, b.is_other_card_in_center), (1, false));
    }

    #[test]
    fn counts_follow_the_switch_cases() {
        let counts = |amount: i32, n: i32| {
            let a = MakeTempCardInHandAction {
                base: ActionBase {
                    amount,
                    ..ActionBase::default()
                },
                c: CardRef(0),
                is_other_card_in_center: true,
                same_uuid: false,
            };
            a.count(n)
        };
        // amount 1: only n == 1; 2: n 1 or 2; 3: n 1..=3; default: the loop, never negative.
        assert_eq!([0, 1, 2].map(|n| counts(1, n)), [0, 1, 0]);
        assert_eq!([0, 1, 2, 3].map(|n| counts(2, n)), [0, 1, 2, 0]);
        assert_eq!([0, 1, 2, 3, 4].map(|n| counts(3, n)), [0, 1, 2, 3, 0]);
        assert_eq!([-1, 0, 4, 7].map(|n| counts(5, n)), [0, 0, 4, 7]);
        assert_eq!([1, 2].map(|n| counts(0, n)), [0, 0]);
    }

    /// Two Wounds with 9 cards in hand (:63-67): one to the hand (a CTOR effect, not stored), one
    /// to the discard pile through the three-argument `ShowCardAndAddToDiscardEffect`, which holds
    /// a further copy no pile has; then a `WaitAction` on top, and the action is done.
    #[test]
    fn a_full_hand_sends_the_rest_to_the_discard_pile() {
        let mut g = game();
        while g.player.hand.len() < 9 {
            let x = template(&mut g, CardId::StrikeR);
            g.player.hand.push(x);
        }
        let c = template(&mut g, CardId::Wound);
        let discard_before = g.player.discard.len();
        let fx_before = g.fx.list.len();
        let mut a = Action::MakeTempCardInHand(MakeTempCardInHandAction::new(&mut g, c, 2));
        a.update(&mut g);
        assert!(a.is_done());
        assert_eq!(g.player.hand.len(), 10);
        let in_hand = *g.player.hand.last().unwrap();
        assert_eq!(g.cards[in_hand].id, CardId::Wound);
        assert_ne!(in_hand, c);
        assert_eq!(g.player.discard.len(), discard_before + 1);
        let in_discard = *g.player.discard.last().unwrap();
        assert_eq!(g.cards[in_discard].id, CardId::Wound);
        assert_eq!(g.fx.list.len(), fx_before + 1);
        let Effect::ShowCardAndAddToDiscard { card: held } = g.fx.list[fx_before] else {
            panic!("{:?}", g.fx.list[fx_before])
        };
        assert!(held != in_discard && held != in_hand && held != c);
        assert!(!g.player.discard.contains(&held) && !g.player.hand.contains(&held));
        assert_eq!(g.cards[held].id, CardId::Wound);
        assert!(matches!(
            g.am.actions.front(),
            Some(Action::Cosmetic(w)) if w.class == CosmeticClass::Wait
        ));
    }

    /// `amount == 0` (:58-59): done, nothing made, no `WaitAction`.
    #[test]
    fn amount_zero_does_nothing() {
        let mut g = game();
        let c = template(&mut g, CardId::Wound);
        let cards = g.cards.len();
        let mut a = Action::MakeTempCardInHand(MakeTempCardInHandAction::new(&mut g, c, 0));
        a.update(&mut g);
        assert!(a.is_done());
        assert_eq!(g.cards.len(), cards);
        assert!(g.am.actions.is_empty());
    }
}
