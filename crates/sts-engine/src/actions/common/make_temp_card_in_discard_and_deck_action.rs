//! Java: com/megacrit/cardcrawl/actions/common/MakeTempCardInDiscardAndDeckAction.java   [CALLS(first)]
//!
//! Orb Walker's Burns (Act 3): no Act-1 content queues it, so no campaign reaches it; ported
//! with track X (M3) and pinned by `tests/it/m3_colorless.rs`. On the first call two
//! stat-equivalent copies of `cardToMake`: one into the draw pile at a random spot (a
//! `ShowCardAndAddToDrawPileEffect`, which inserts its own copy of it), one onto the discard pile
//! (the one-argument `ShowCardAndAddToDiscardEffect`).

use crate::actions::{ActionBase, ActionClass, ActionType, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::abstract_card::CardAt;
use crate::cards::{CardRef, abstract_card};
use crate::game::Game;
use crate::generated::ui_consts::ACTION_DUR_FAST;
use crate::vfx::card_manip::{
    show_card_and_add_to_discard_effect, show_card_and_add_to_draw_pile_effect,
};
use crate::vfx::{self};

#[derive(Clone, Debug, PartialEq)]
pub struct MakeTempCardInDiscardAndDeckAction {
    pub base: ActionBase,
    /// The template: an arena card object only this action holds.
    pub card_to_make: CardRef,
}

impl MakeTempCardInDiscardAndDeckAction {
    /// `new MakeTempCardInDiscardAndDeckAction(card)` (:14-20): CARD_MANIPULATION,
    /// `startDuration = duration = ACTION_DUR_FAST` (FAST_MODE). `UnlockTracker.markCardAsSeen`
    /// is profile bookkeeping.
    pub fn new(card: CardRef) -> Self {
        MakeTempCardInDiscardAndDeckAction {
            base: ActionBase {
                action_type: Some(ActionType::CardManipulation),
                start_duration: ACTION_DUR_FAST,
                duration: ACTION_DUR_FAST,
                ..ActionBase::default()
            },
            card_to_make: card,
        }
    }
}

impl ActionClass for MakeTempCardInDiscardAndDeckAction {
    const CLASS: &'static str = "actions.common.MakeTempCardInDiscardAndDeckAction";
    const CALLS: Calls = Calls::First;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("cardToMake", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:22-39).
    fn update(&mut self, g: &mut Game) {
        // Not Java (docs/PORTING.md step 7): a card of an unported class is not made; the
        // episode stops naming it (`content_gate`). For a ported class a pure test.
        if !abstract_card::content_gate(g, g.cards[self.card_to_make].id) {
            self.base.is_done = true;
            return;
        }
        if self.base.duration == self.base.start_duration {
            // :25-31 `ShowCardAndAddToDrawPileEffect(tmp, x, y, true, false)` → the six-argument
            // form with `toBottom` false (J:vfx/cardManip/ShowCardAndAddToDrawPileEffect.java:
            // 51-53): `tmp` itself is no game object (the effect inserts its own copy).
            let mut tmp =
                abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(self.card_to_make));
            let e = show_card_and_add_to_draw_pile_effect::new(g, &mut tmp, true, false, false);
            vfx::add_to_effect_list(g, e);
            // :32-35 the one-argument `ShowCardAndAddToDiscardEffect(tmp)`; the positions are
            // display.
            let tmp =
                abstract_card::make_stat_equivalent_copy_in(g, CardAt::Arena(self.card_to_make));
            let tmp = g.cards.push(tmp);
            let e = show_card_and_add_to_discard_effect::new(g, tmp);
            vfx::add_to_effect_list(g, e);
        }
        self.base.tick_duration();
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card(self.card_to_make)]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card_to_make);
    }
}
