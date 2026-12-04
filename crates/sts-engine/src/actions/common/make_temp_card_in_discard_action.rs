//! Java: com/megacrit/cardcrawl/actions/common/MakeTempCardInDiscardAction.java   [CALLS(first)]

use crate::actions::{ActionBase, ActionClass, ActionType, Calls, TICK};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card};
use crate::cov;
use crate::coverage::Cov;
use crate::game::Game;
use crate::generated::enums::CardType;
use crate::generated::ids::CardId;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::vfx::card_manip::has_master_reality_power;
use crate::vfx::{self, card_manip::show_card_and_add_to_discard_effect};

#[derive(Clone, Debug, PartialEq)]
pub struct MakeTempCardInDiscardAction {
    pub base: ActionBase,
    /// The template: an arena card object only this action holds (its caller made it, e.g.
    /// `new Slimed()`); each created card is a copy of it.
    pub c: CardRef,
    pub num_cards: i32,
    pub same_uuid: bool,
}

impl MakeTempCardInDiscardAction {
    /// `new MakeTempCardInDiscardAction(card, amount)` (:16-24). `setValues` is never called:
    /// `amount` stays 0 and `target`/`source` null (M1 plan Decision 6).
    /// `UnlockTracker.markCardAsSeen` is profile bookkeeping.
    pub fn new(card: CardRef, amount: i32) -> Self {
        // FAST_MODE: Settings.ACTION_DUR_FAST
        let base = ActionBase {
            action_type: Some(ActionType::CardManipulation),
            start_duration: ACTION_DUR_FAST,
            duration: ACTION_DUR_FAST,
            ..ActionBase::default()
        };
        MakeTempCardInDiscardAction {
            base,
            c: card,
            num_cards: amount,
            same_uuid: false,
        }
    }

    /// `new MakeTempCardInDiscardAction(card, sameUUID)` (:26-35): `this(card, 1)`, then
    /// `sameUUID`, and without it the card upgraded under MasterRealityPower when it is neither a
    /// Curse nor a Status (through the upgrade's content gate, `upgrade_in`).
    pub fn new_same_uuid(g: &mut Game, card: CardRef, same_uuid: bool) -> Self {
        let mut a = Self::new(card, 1);
        a.same_uuid = same_uuid;
        let ty = g.cards[card].card_type();
        if !same_uuid
            && ty != CardType::Curse
            && ty != CardType::Status
            && has_master_reality_power(g)
        {
            abstract_card::upgrade_in(g, CardAt::Arena(card));
        }
        a
    }

    /// `makeNewCard()` (:52-54): a new arena card object.
    fn make_new_card(&self, g: &mut Game) -> CardRef {
        let card = if self.same_uuid {
            abstract_card::make_same_instance_of_in(g, CardAt::Arena(self.c))
        } else {
            abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(self.c))
        };
        g.cards.push(card)
    }
}

impl ActionClass for MakeTempCardInDiscardAction {
    const CLASS: &'static str = "actions.common.MakeTempCardInDiscardAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[
        FieldDecl::new("c", FieldType::Card),
        FieldDecl::new("numCards", FieldType::Int),
        FieldDecl::new("sameUUID", FieldType::Bool),
    ];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:37-50): on the first call up to five `ShowCardAndAddToDiscardEffect`s (none
    /// at all from six cards on), each with a new copy, then the extra `duration -= delta`
    /// before `tickDuration`.
    fn update(&mut self, g: &mut Game) {
        // Not Java (docs/PORTING.md step 7): a card of an unported class is not made; the
        // episode stops naming it (`content_gate`). For a ported class a pure test.
        if !abstract_card::content_gate(g, g.cards[self.c].id) {
            self.base.is_done = true;
            return;
        }
        if self.base.duration == self.base.start_duration {
            if self.num_cards < 6 {
                for _ in 0..self.num_cards {
                    let card = self.make_new_card(g);
                    if g.cards[card].id == CardId::Slimed {
                        cov!(g, Cov::SlimedCreated);
                    }
                    let e = show_card_and_add_to_discard_effect::new(g, card);
                    vfx::add_to_effect_list(g, e);
                }
            } else {
                cov!(g, Cov::MakeTempNumCardsGe6);
            }
            self.base.duration -= TICK;
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![
            cx.card(self.c),
            Value::Int(self.num_cards as i64),
            Value::Bool(self.same_uuid),
        ]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.c);
    }
}

#[cfg(test)]
mod tests {
    //! Java-cited (J:actions/common/MakeTempCardInDiscardAction.java): the constructor's base
    //! fields, and the two-call duration at `TICK` with no card from six on (:40). The effect's
    //! own logic is `vfx::card_manip::show_card_and_add_to_discard_effect`.

    use super::*;
    use crate::actions::Action;
    use crate::cards::abstract_card::make_copy;
    use crate::generated::ids::EncounterId;
    use crate::spec::{CombatSpec, start_combat};
    use crate::trace::TraceOpts;

    #[test]
    fn constructor_sets_only_type_and_durations() {
        let a = MakeTempCardInDiscardAction::new(CardRef(0), 1);
        assert_eq!(a.base.action_type, Some(ActionType::CardManipulation));
        assert_eq!(a.base.duration.to_bits(), ACTION_DUR_FAST.to_bits());
        assert_eq!(a.base.start_duration.to_bits(), ACTION_DUR_FAST.to_bits());
        assert_eq!(
            (a.base.amount, a.base.target, a.base.source),
            (0, None, None)
        );
        assert_eq!((a.num_cards, a.same_uuid), (1, false));
    }

    /// `numCards = 6`: no effect and no card object, and the action ends on its second call
    /// (0.25 - 2 TICK >= 0 after the first, negative after the second).
    #[test]
    fn six_cards_make_nothing_and_two_calls_finish() {
        let mut g = start_combat(
            &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
            TraceOpts::NONE,
        )
        .unwrap();
        let tmpl = make_copy(CardId::Slimed, &mut g.ids);
        let c = g.cards.push(tmpl);
        let cards_before = g.cards.len();
        let fx_before = g.fx.clone();
        let mut a = Action::MakeTempCardInDiscard(MakeTempCardInDiscardAction::new(c, 6));
        a.update(&mut g);
        assert!(!a.is_done());
        assert_eq!(g.fx, fx_before);
        assert_eq!(g.cards.len(), cards_before);
        #[cfg(feature = "coverage")]
        assert_eq!(
            g.coverage.count(crate::coverage::Key::Cov(
                crate::coverage::Cov::MakeTempNumCardsGe6
            )),
            1
        );
        a.update(&mut g);
        assert!(a.is_done());
        let mut held = Vec::new();
        a.visit_cards(&g, &mut |x| held.push(x));
        assert_eq!(held, [c]);
    }

    /// Below six cards (:39-44), one `ShowCardAndAddToDiscardEffect` per card, each holding a
    /// new card object made by `makeNewCard` (:52-54): `makeStatEquivalentCopy` (a new uuid)
    /// unless `sameUUID`, then `makeSameInstanceOf` (the template's uuid). The template stays
    /// held by the action only; each copy is in the discard pile (the effect's constructor) and
    /// held by its effect.
    #[test]
    fn below_six_cards_one_effect_per_new_copy() {
        use crate::vfx::Effect;
        for same_uuid in [false, true] {
            let mut g = start_combat(
                &CombatSpec::ironclad_starter(3, EncounterId::Cultist),
                TraceOpts::NONE,
            )
            .unwrap();
            let tmpl = make_copy(CardId::Slimed, &mut g.ids);
            let c = g.cards.push(tmpl);
            let cards_before = g.cards.len();
            let fx_before = g.fx.list.len();
            let mut a = MakeTempCardInDiscardAction::new(c, 2);
            a.same_uuid = same_uuid;
            let mut a = Action::MakeTempCardInDiscard(a);
            a.update(&mut g);
            assert_eq!(g.cards.len(), cards_before + 2);
            let made: Vec<CardRef> = g.fx.list[fx_before..]
                .iter()
                .map(|e| match e {
                    Effect::ShowCardAndAddToDiscard { card } => *card,
                    other => panic!("{other:?}"),
                })
                .collect();
            assert_eq!(made.len(), 2);
            assert_ne!(made[0], made[1]);
            for &m in &made {
                assert!(g.player.discard.contains(&m));
                assert_ne!(m, c);
                assert_eq!(g.cards[m].id, CardId::Slimed);
                assert_ne!(g.cards[m].uid, g.cards[c].uid);
                assert_eq!(g.cards[m].uuid == g.cards[c].uuid, same_uuid, "{same_uuid}");
            }
            #[cfg(feature = "coverage")]
            assert_eq!(
                g.coverage.count(crate::coverage::Key::Cov(
                    crate::coverage::Cov::SlimedCreated
                )),
                2
            );
            assert!(!a.is_done());
            a.update(&mut g);
            assert!(a.is_done());
            assert_eq!(g.fx.list.len(), fx_before + 2);
            let mut held = Vec::new();
            a.visit_cards(&g, &mut |x| held.push(x));
            assert_eq!(held, [c]);
        }
    }
}
