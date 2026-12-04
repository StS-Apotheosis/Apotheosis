//! Java: com/megacrit/cardcrawl/actions/unique/AddCardToDeckAction.java   [CALLS(single)]
//!
//! Writhing Mass's Parasite (Act 3): no Act-1 content queues it, so no campaign reaches it;
//! ported with track X (M3) and pinned by `tests/it/m3_colorless.rs`. A
//! `ShowCardAndObtainEffect` of the card (the master deck at its completion, DEFERRED), done on
//! the first call.

use crate::actions::{ActionBase, ActionClass, Calls};
use crate::canonical::dump::DumpCx;
use crate::canonical::fields::{FieldDecl, FieldType};
use crate::canonical::json::Value;
use crate::cards::CardRef;
use crate::game::Game;
use crate::vfx::card_manip::show_card_and_obtain_effect;
use crate::vfx::{self};

#[derive(Clone, Debug, PartialEq)]
pub struct AddCardToDeckAction {
    pub base: ActionBase,
    /// `cardToObtain` (package-private, :10): an arena card object only this action holds.
    pub card_to_obtain: CardRef,
}

impl AddCardToDeckAction {
    /// `new AddCardToDeckAction(card)` (:12-15): duration 0.5; `actionType` stays null.
    pub fn new(card: CardRef) -> Self {
        AddCardToDeckAction {
            base: ActionBase {
                duration: 0.5,
                ..ActionBase::default()
            },
            card_to_obtain: card,
        }
    }
}

impl ActionClass for AddCardToDeckAction {
    const CLASS: &'static str = "actions.unique.AddCardToDeckAction";
    const CALLS: Calls = Calls::Single;
    const FIELDS: &'static [FieldDecl] = &[FieldDecl::new("cardToObtain", FieldType::Card)];

    fn base(&self) -> &ActionBase {
        &self.base
    }
    fn base_mut(&mut self) -> &mut ActionBase {
        &mut self.base
    }

    /// `update()` (:17-21): the effect (at the screen centre: display) into `effectList`, done
    /// when Omamori negated the curse in its constructor.
    fn update(&mut self, g: &mut Game) {
        let e = show_card_and_obtain_effect::new(g, self.card_to_obtain);
        vfx::add_to_effect_list(g, e);
        self.base.is_done = true;
    }

    fn f(&self, cx: &DumpCx<'_>) -> Vec<Value> {
        vec![cx.card(self.card_to_obtain)]
    }

    fn visit_cards(&self, _g: &Game, v: &mut dyn FnMut(CardRef)) {
        v(self.card_to_obtain);
    }
}
